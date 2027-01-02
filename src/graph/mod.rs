//! Resolves references across files into dependencies, and finds tangles.
mod loads;
mod missing;
mod node_paths;
mod reach;
mod receivers;
mod resolver;
mod tangles;

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::{iter, mem};

use resolver::constants::constants;
use resolver::{Resolution, Resolver, declared};
pub(crate) use tangles::{strongly_connected, tangles};

use crate::engine::GodotVersion;
use crate::model::{
    ClassDepth, Confidence, DeclarationKind, Dependency, ExtResource, Facts, FileKind,
    InheritedScene, ListedFiles, Mechanism, OnDisk, Project, ProjectSettings, SceneFacts,
    SceneNode, SceneProperty, SceneSection, ScriptFacts, ScriptValue, SignalFlow, UidFile,
    Unresolved, Uses, Warning, class_path,
};

/// Every script's facts, by path.
fn scripts_by_path(scripts: &[ScriptFacts]) -> BTreeMap<&str, &ScriptFacts> {
    scripts
        .iter()
        .map(|script| (script.path.as_str(), script))
        .collect()
}

/// The analyzed project from every project file, the `facts` extracted from
/// them and `project.godot`.
/// `on_disk` holds every file and folder on disk, project file or not. The
/// resolver reads its `existing` and `hidden`, and the project keeps its
/// `files`.
/// The project takes each script's facts whole once the resolver is done
/// with them. It moves the scene facts' `properties` and `sections` out
/// first, so nothing in `build` may read those.
pub(crate) fn build(
    files: Vec<String>,
    on_disk: OnDisk,
    Facts {
        scripts,
        mut scenes,
        uid_files,
        import_paths,
    }: Facts,
    settings: &ProjectSettings,
    extension_classes: &BTreeSet<String>,
    godot: GodotVersion,
    listed: ListedFiles,
) -> Project {
    let moved_scenes = take_moved_scenes(&mut scenes);
    let project_files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut warnings = Vec::new();
    let resolver = Resolver {
        scripts: scripts_by_path(&scripts),
        declared: declared(&scripts),
        constants: constants(&scripts),
        classes: class_paths(&scripts, &mut warnings),
        autoloads: autoload_paths(settings),
        uids: uid_paths(&scenes, &uid_files, &project_files, &mut warnings),
        asset_uids: asset_uids(&uid_files, &project_files, &on_disk.existing),
        files: project_files,
        on_disk: &on_disk,
        extension_classes,
        godot,
    };
    let resolved = resolve_all(&scripts, &scenes, &resolver);
    Project {
        tangles: tangles(&files, &resolved.dependencies),
        dependencies: resolved.dependencies,
        unresolved: resolved.unresolved,
        loads: loads::loads(&scripts, &scenes, &resolver),
        signal_flows: resolved.signal_flows,
        root_scripts: resolved.root_scripts,
        event_buses: node_paths::event_buses(&resolver),
        listed,
        missing_paths: missing::missing_paths(&scripts, &scenes, settings, &resolver),
        autoloads: settings.autoloads.clone(),
        reach: reach::reach(&files, settings, &import_paths, resolved.uses, &resolver),
        class_depths: class_depths(&scripts, &resolver),
        overrides: overrides(&scripts, &resolver),
        chain_origins: receivers::chain_origins(&scripts, &resolver),
        scenes: node_paths::analyzed_scenes(&scenes, moved_scenes, &resolver),
        inherited_scenes: inherited_scenes(&scenes, &resolver),
        warnings,
        godot,
        // Last, since the resolver borrows them.
        disk_files: on_disk.files,
        scripts: into_by_path(scripts),
        files,
    }
}

/// What the analyzed scene takes from its facts without a copy.
pub(super) struct MovedScene {
    pub(super) properties: Vec<SceneProperty>,
    pub(super) sections: Vec<SceneSection>,
}

/// What each scene moves out of its facts, in order, so the analyzed
/// project takes it without a copy.
fn take_moved_scenes(scenes: &mut [SceneFacts]) -> Vec<MovedScene> {
    let moved = scenes.iter_mut().map(|scene| MovedScene {
        properties: mem::take(&mut scene.properties),
        sections: mem::take(&mut scene.sections),
    });
    moved.collect()
}

/// What the references and connections of every script and scene resolve to.
struct Resolved {
    /// Sorted, without self-references, resource-refs to anything but a
    /// scene or resource, and what the scene factory drop removes.
    dependencies: Vec<Dependency>,
    /// What each file uses, for `unused-file`.
    uses: Uses,
    /// Sorted.
    unresolved: Vec<Unresolved>,
    /// Sorted, each once.
    signal_flows: Vec<SignalFlow>,
    /// What [`root_scripts`] gives.
    root_scripts: BTreeMap<String, String>,
}

/// Resolves the references and signal connections of every script and scene.
fn resolve_all(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Resolved {
    let (mut dependencies, mut unresolved) = resolve_references(scripts, scenes, resolver);
    let signals = node_paths::signals(scripts, scenes, resolver);
    dependencies.extend(signals.dependencies);
    unresolved.extend(signals.unresolved);
    unresolved.sort();
    dependencies.extend(node_paths::node_path_dependencies(scenes, resolver));
    let root_scripts = root_scripts(scenes, resolver);
    let Dropped { kept, dropped } = drop_scene_factories(dependencies, &root_scripts);
    let uses = reach::uses(scripts, scenes, kept.iter().chain(&dropped), resolver);
    Resolved {
        dependencies: kept,
        uses,
        unresolved,
        signal_flows: signals.flows,
        root_scripts,
    }
}

/// The dependencies and unresolved references the references of every
/// script and scene give, in reference order. A dependency of a file on
/// itself and a resource-ref to anything but a scene or resource are dropped.
fn resolve_references(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> (Vec<Dependency>, Vec<Unresolved>) {
    let script_references = scripts.iter().map(|s| (&s.path, &s.references));
    let scene_references = scenes.iter().map(|s| (&s.path, &s.references));
    let references = script_references
        .chain(scene_references)
        .flat_map(|(from, references)| references.iter().map(move |reference| (from, reference)));
    let mut dependencies = Vec::new();
    let mut unresolved = Vec::new();
    for (from, reference) in references {
        let (to, mechanism) = match resolver.resolve(from, reference) {
            Resolution::File(to, mechanism) if to != *from => (to, mechanism),
            Resolution::Unresolved => {
                unresolved.push(Unresolved {
                    from: from.clone(),
                    line: reference.span.line,
                    mechanism: reference.mechanism,
                    target: reference.target.to_written(),
                });
                continue;
            }
            Resolution::File(..) | Resolution::Ignored => continue,
        };
        // A resource-ref to anything but a scene or resource makes no dependency.
        if reference.mechanism == Mechanism::ResourceRef
            && FileKind::of(&to) != Some(FileKind::Scene)
        {
            continue;
        }
        dependencies.push(Dependency {
            from: from.clone(),
            span: reference.span,
            to,
            mechanism,
            confidence: Confidence::Certain,
        });
    }
    (dependencies, unresolved)
}

/// The dependencies the scene factory drop keeps, and the ones it removes.
struct Dropped {
    /// Sorted, each once.
    kept: Vec<Dependency>,
    /// Unsorted, and may repeat: only the uses of `unused-file` read it.
    dropped: Vec<Dependency>,
}

/// `dependencies`, split by the scene factory drop: a script may use the
/// scene whose root it attaches to, which `root_scripts` tells.
fn drop_scene_factories(
    dependencies: Vec<Dependency>,
    root_scripts: &BTreeMap<String, String>,
) -> Dropped {
    let (dropped, mut kept): (Vec<_>, Vec<_>) = dependencies
        .into_iter()
        .partition(|d| root_scripts.get(&d.to) == Some(&d.from));
    kept.sort();
    // A script that runs in several scenes resolves its lookups once per scene.
    kept.dedup();
    Dropped { kept, dropped }
}

/// The path of the script that declares each `class_name`. Godot rejects a
/// duplicate, so the first in path order wins and each later one adds a
/// warning to `warnings`.
fn class_paths<'s>(
    scripts: &'s [ScriptFacts],
    warnings: &mut Vec<Warning>,
) -> BTreeMap<&'s str, &'s str> {
    let class_names = scripts.iter().flat_map(|script| {
        script
            .declarations
            .iter()
            .filter(|declaration| declaration.kind == DeclarationKind::ClassName)
            .map(|declaration| (declaration.name.as_str(), script.path.as_str()))
    });
    let mut classes: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, path) in class_names {
        first_wins(&mut classes, name, path, warnings, "declares class_name");
    }
    classes
}

/// Puts `path` in `table` under `name` unless a path is there already. A
/// different path there wins, and `path` gets a warning that names it.
fn first_wins<'s>(
    table: &mut BTreeMap<&'s str, &'s str>,
    name: &'s str,
    path: &'s str,
    warnings: &mut Vec<Warning>,
    verb: &str,
) {
    match table.entry(name) {
        Entry::Vacant(entry) => {
            entry.insert(path);
        }
        Entry::Occupied(entry) if *entry.get() != path => warnings.push(Warning {
            path: PathBuf::from(path),
            is_project_path: true,
            position: None,
            message: format!(
                "{verb} {name} like {first}, so gdarch resolves {name} to {first}",
                first = entry.get()
            ),
        }),
        Entry::Occupied(_) => {}
    }
}

/// The path of the file each `uid://` names: a scene's or resource's header,
/// or a `.uid` file next to a project file. The first in path order wins,
/// and each later one adds a warning to `warnings`.
fn uid_paths<'f>(
    scenes: &'f [SceneFacts],
    uid_files: &'f [UidFile],
    files: &BTreeSet<&str>,
    warnings: &mut Vec<Warning>,
) -> BTreeMap<&'f str, &'f str> {
    let headers = scenes
        .iter()
        .filter_map(|scene| Some((scene.uid.as_deref()?, scene.path.as_str())));
    // Godot reads `a.gd.uid` only while `a.gd` exists, so a `.uid` file left
    // behind by a move outside the editor names nothing.
    let uid_files = uid_files
        .iter()
        .filter(|file| files.contains(file.path.as_str()))
        .map(|file| (file.uid.as_str(), file.path.as_str()));
    let mut pairs: Vec<(&str, &str)> = headers.chain(uid_files).collect();
    pairs.sort_by_key(|&(_, path)| path);
    let mut uids = BTreeMap::new();
    for (uid, path) in pairs {
        first_wins(&mut uids, uid, path, warnings, "has");
    }
    uids
}

/// The path of the file each uid in `uid_files` names, from the `.uid` and
/// `.import` files. It keeps only a file that is on disk and is no project
/// file, such as a shader or a texture. Like a `.uid` file, an `.import` file left behind
/// by a move names nothing. The first in path order wins.
fn asset_uids<'f>(
    uid_files: &'f [UidFile],
    files: &BTreeSet<&str>,
    existing: &BTreeSet<String>,
) -> BTreeMap<&'f str, &'f str> {
    let assets = uid_files
        .iter()
        .filter(|file| !files.contains(file.path.as_str()) && existing.contains(&file.path));
    let mut pairs: Vec<(&str, &str)> = assets
        .map(|file| (file.uid.as_str(), file.path.as_str()))
        .collect();
    pairs.sort_by_key(|&(_, path)| path);
    let mut uids = BTreeMap::new();
    for (uid, path) in pairs {
        uids.entry(uid).or_insert(path);
    }
    uids
}

/// The path of each singleton autoload, as `project.godot` writes it, by
/// name. An autoload without the `*` has no global name to reach it by.
fn autoload_paths(settings: &ProjectSettings) -> BTreeMap<&str, &str> {
    settings
        .autoloads
        .iter()
        .filter(|autoload| autoload.singleton)
        .map(|autoload| (autoload.name.as_str(), autoload.path.as_str()))
        .collect()
}

/// Each script's facts by path, moved and not copied.
fn into_by_path(scripts: Vec<ScriptFacts>) -> BTreeMap<String, ScriptFacts> {
    let pairs = scripts
        .into_iter()
        .map(|script| (script.path.clone(), script));
    pairs.collect()
}

/// The depth of each class of each script, by script path.
fn class_depths(
    scripts: &[ScriptFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<String, Vec<ClassDepth>> {
    let depths = scripts
        .iter()
        .map(|script| (script.path.clone(), script_depths(script, resolver)));
    depths.collect()
}

/// The depth of each class of `script`, the file's class first.
fn script_depths(script: &ScriptFacts, resolver: &Resolver<'_>) -> Vec<ClassDepth> {
    let inner = script
        .declarations
        .iter()
        .filter(|d| d.kind == DeclarationKind::Class);
    let inner = inner.map(|d| Some(class_path(d.class.as_deref(), &d.name)));
    let depths = iter::once(None).chain(inner).map(|class| ClassDepth {
        depth: resolver.depth(&script.path, class.as_deref()),
        class,
    });
    depths.collect()
}

/// The overrides each script declares, for [`Project::overrides`].
fn overrides(
    scripts: &[ScriptFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<String, BTreeSet<usize>> {
    let found = scripts
        .iter()
        .map(|script| (script.path.clone(), script_overrides(script, resolver)));
    found.filter(|(_, indexes)| !indexes.is_empty()).collect()
}

/// The index of each declaration of `script` that is a method a project
/// class above its own class also declares.
fn script_overrides(script: &ScriptFacts, resolver: &Resolver<'_>) -> BTreeSet<usize> {
    let mut bases_by_class = BTreeMap::new();
    let mut found = BTreeSet::new();
    for (index, declaration) in script.declarations.iter().enumerate() {
        if !declaration.kind.is_method() {
            continue;
        }
        let class = declaration.class.as_deref();
        let bases = bases_by_class
            .entry(class)
            .or_insert_with(|| resolver.bases(&script.path, class));
        if bases
            .iter()
            .any(|base| resolver.declares_method(base, &declaration.name))
        {
            found.insert(index);
        }
    }
    found
}

/// Every scene whose root node instances another file, with its depth.
fn inherited_scenes(scenes: &[SceneFacts], resolver: &Resolver<'_>) -> Vec<InheritedScene> {
    let by_path: BTreeMap<&str, &SceneFacts> = scenes
        .iter()
        .map(|scene| (scene.path.as_str(), scene))
        .collect();
    let inherited = scenes
        .iter()
        .filter_map(|scene| Some((scene, base(scene)?.0)));
    let mut found: Vec<InheritedScene> = inherited
        .map(|(scene, root)| InheritedScene {
            path: scene.path.clone(),
            span: root.span,
            depth: scene_depth(scene, &by_path, resolver),
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// `scene`'s root node and the `ext_resource` it instances, if it instances one.
fn base(scene: &SceneFacts) -> Option<(&SceneNode, &ExtResource)> {
    let root = scene.nodes.first()?;
    let id = root.instance.as_ref()?;
    Some((root, scene.ext_resource(id)?))
}

/// How many `instance=` steps `scene`'s root takes: one per base, down to a
/// base that is no project scene, such as an imported `.glb`, or that
/// instances nothing. A chain that loops, which Godot rejects, counts each
/// scene on it once.
fn scene_depth(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> usize {
    let chain = iter::successors(Some(scene), |scene| base_scene(scene, scenes, resolver));
    let inheriting = chain
        .take(scenes.len() + 1)
        .take_while(|scene| base(scene).is_some());
    let paths: BTreeSet<&str> = inheriting.map(|scene| scene.path.as_str()).collect();
    paths.len()
}

/// The project scene that `scene`'s root node instances, if any.
fn base_scene<'s>(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &'s SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<&'s SceneFacts> {
    let (_, entry) = base(scene)?;
    let path = resolver.resolve_resource(&scene.path, entry.uid.as_deref(), &entry.path)?;
    scenes.get(path.as_str()).copied()
}

/// Each scene whose root node runs a project script, to that script.
fn root_scripts(scenes: &[SceneFacts], resolver: &Resolver<'_>) -> BTreeMap<String, String> {
    let by_path: BTreeMap<&str, &SceneFacts> = scenes
        .iter()
        .map(|scene| (scene.path.as_str(), scene))
        .collect();
    scenes
        .iter()
        .filter_map(|scene| Some((scene.path.clone(), root_script(scene, &by_path, resolver)?)))
        .collect()
}

/// The script that runs on `scene`'s root: its own `script`, or for an
/// inherited scene with none, the base scene's, up the chain. `script = null`
/// clears it.
fn root_script(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<String> {
    let mut scene = scene;
    // More steps than scenes means the chain loops, which Godot rejects.
    for _ in 0..=scenes.len() {
        let root = scene.nodes.first()?;
        let id = match &root.script {
            Some(ScriptValue::Ext(id)) => id,
            Some(ScriptValue::Sub(_) | ScriptValue::Null) => return None,
            None => root.instance.as_ref()?,
        };
        let target = resolver.resolve_ext(scene, id)?;
        if root.script.is_some() {
            return Some(target);
        }
        scene = scenes.get(target.as_str())?;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::in_memory::project_of;
    use crate::model::PROJECT_GODOT;

    /// An empty text resource.
    const RESOURCE: &str = "[gd_resource type=\"Resource\" format=3]\n";

    /// Each dependency of `project` as `(from, to, mechanism)`.
    fn edges(project: &Project) -> Vec<(&str, &str, Mechanism)> {
        let dependencies = project.dependencies.iter();
        dependencies
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect()
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_scene_dependencies_by_uid_then_path() {
        use Mechanism::*;
        // A stale path, and the uid from the script's .uid file.
        let enemy = r#"[gd_scene format=3 uid="uid://enemy"]

[ext_resource type="Script" uid="uid://enemy_gd" path="res://old/enemy.gd" id="1"]

[node name="Enemy" type="Node"]
script = ExtResource("1")
"#;
        // An unknown uid falls back to the path, and so does the uid of a
        // `.uid` file whose script is gone. A script in a property is no
        // resource-ref.
        let level = r#"[gd_scene format=3 uid="uid://level"]

[ext_resource type="PackedScene" uid="uid://enemy" path="res://old/enemy.tscn" id="1"]
[ext_resource type="Texture2D" uid="uid://icon" path="res://icon.png" id="2"]
[ext_resource type="Resource" uid="uid://gone" path="stats.tres" id="3"]
[ext_resource type="Script" uid="uid://tool" path="res://tool.gd" id="4"]
[ext_resource type="Script" path="res://tool.gd" id="5"]

[node name="Level" type="Node"]
script = ExtResource("4")
icon = ExtResource("2")
stats = ExtResource("3")
helper = ExtResource("5")

[node name="Enemy" parent="." instance=ExtResource("1")]
"#;
        let project = project_of(&[
            // The scene factory idiom: dropped.
            (
                "enemy.gd",
                "extends Node\n\nconst ENEMY = preload(\"res://enemy.tscn\")\n\n\nfunc f():\n\tload(\"uid://level\")\n",
            ),
            ("enemy.gd.uid", "uid://enemy_gd\n"),
            ("enemy.tscn", enemy),
            ("level.tscn", level),
            // Left behind by a move outside the editor: Godot ignores it.
            ("old/tool.gd.uid", "uid://tool\n"),
            ("stats.tres", RESOURCE),
            ("tool.gd", "extends Node\n"),
        ]);
        assert_eq!(
            edges(&project),
            [
                ("enemy.gd", "level.tscn", Load),
                ("enemy.tscn", "enemy.gd", Attaches),
                ("level.tscn", "tool.gd", Attaches),
                ("level.tscn", "stats.tres", ResourceRef),
                ("level.tscn", "enemy.tscn", Instances),
            ]
        );
        assert_eq!(
            project.tangles.all,
            [["enemy.gd", "enemy.tscn", "level.tscn"]]
        );
    }

    #[test]
    fn asset_uids_keeps_the_first_path_of_a_shared_uid() {
        let uid_files = ["b.png", "a.png"].map(|path| UidFile {
            uid: "uid://icon".to_string(),
            path: path.to_string(),
        });
        let existing = BTreeSet::from(["a.png", "b.png"].map(String::from));
        let uids = asset_uids(&uid_files, &BTreeSet::new(), &existing);
        assert_eq!(uids, BTreeMap::from([("uid://icon", "a.png")]));
    }

    /// A scene whose root node instances `base`.
    fn inheriting(base: &str) -> String {
        format!(
            "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://{base}\" id=\"1\"]\n\n[node name=\"Root\" instance=ExtResource(\"1\")]\n"
        )
    }

    /// A scene whose root node attaches `script`.
    fn attaching(script: &str) -> String {
        format!(
            "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://{script}\" id=\"1\"]\n\n[node name=\"Root\" type=\"Node\"]\nscript = ExtResource(\"1\")\n"
        )
    }

    #[test]
    fn build_counts_each_instance_step_of_an_inherited_scene_and_each_looped_scene_once() {
        let project = project_of(&[
            ("a.tscn", &inheriting("b.tscn")),
            ("b.tscn", &inheriting("a.tscn")),
            ("boss.tscn", &inheriting("robot.tscn")),
            ("robot.glb", ""),
            ("robot.tscn", &inheriting("robot.glb")),
        ]);
        let depths: Vec<(&str, usize, usize)> = project
            .inherited_scenes
            .iter()
            .map(|scene| (scene.path.as_str(), scene.span.line, scene.depth))
            .collect();
        assert_eq!(
            depths,
            [
                ("a.tscn", 5, 2),
                ("b.tscn", 5, 2),
                ("boss.tscn", 5, 2),
                ("robot.tscn", 5, 1),
            ]
        );
    }

    #[test]
    fn build_drops_the_scene_factory_through_an_inherited_scene() {
        use Mechanism::*;
        let base = "[gd_scene format=3]\n\n[ext_resource type=\"Script\" path=\"res://enemy.gd\" id=\"1\"]\n\n[node name=\"Base\" type=\"Node\"]\nscript = ExtResource(\"1\")\n";
        // `script = null` clears the base scene's script: no drop.
        let cleared = "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://base.tscn\" id=\"1\"]\n\n[node name=\"Cleared\" instance=ExtResource(\"1\")]\nscript = null\n";
        let enemy = "extends Node\n\nconst BOSS = preload(\"res://boss.tscn\")\nconst CLEARED = preload(\"res://cleared.tscn\")\nconst LOOP = preload(\"res://loop.tscn\")\n";
        let project = project_of(&[
            ("base.tscn", base),
            ("boss.tscn", &inheriting("base.tscn")),
            ("cleared.tscn", cleared),
            ("enemy.gd", enemy),
            // A scene that inherits from itself ends the walk.
            ("loop.tscn", &inheriting("loop.tscn")),
        ]);
        assert_eq!(
            edges(&project),
            [
                ("base.tscn", "enemy.gd", Attaches),
                ("boss.tscn", "base.tscn", Instances),
                ("cleared.tscn", "base.tscn", Instances),
                ("enemy.gd", "cleared.tscn", Preload),
                ("enemy.gd", "loop.tscn", Preload),
            ]
        );
        // Only the kept preload of `cleared.tscn` closes a loop.
        assert_eq!(
            project.tangles.all,
            [["base.tscn", "cleared.tscn", "enemy.gd"]]
        );
    }

    #[test]
    fn build_resolves_singleton_autoload_names_to_their_file() {
        // No `*`: no global name, so `Save` stays unresolved. `Music` is a
        // scene autoload by uid, as Godot 4.4+ may write it.
        let settings = "[autoload]\n\nEvents=\"*res://events.gd\"\nSave=\"res://save.gd\"\nMusic=\"*uid://music\"\n";
        let project = project_of(&[
            ("events.gd", "extends Node\n"),
            (
                "hud.gd",
                "extends Node\n\n\nfunc f():\n\tEvents.x()\n\tSave.x()\n\tMusic.x()\n",
            ),
            (
                "music.tscn",
                "[gd_scene format=3 uid=\"uid://music\"]\n\n[node name=\"Music\" type=\"Node\"]\n",
            ),
            (PROJECT_GODOT, settings),
            ("save.gd", "extends Node\n"),
        ]);
        assert_eq!(
            edges(&project),
            [
                ("hud.gd", "events.gd", Mechanism::Autoload),
                ("hud.gd", "music.tscn", Mechanism::Autoload),
            ]
        );
    }

    #[test]
    fn build_ignores_a_user_path_autoload() {
        // `user://` names the user data folder, outside the project.
        let settings = "[autoload]\n\nSave=\"*user://save.gd\"\n";
        let project = project_of(&[
            ("hud.gd", "extends Node\n\n\nfunc f():\n\tSave.x()\n"),
            (PROJECT_GODOT, settings),
        ]);
        assert_eq!(edges(&project), []);
        assert!(project.unresolved.is_empty(), "{:?}", project.unresolved);
        assert!(
            project.missing_paths.is_empty(),
            "{:?}",
            project.missing_paths
        );
    }

    #[test]
    fn build_resolves_an_extends_of_a_singleton_autoload_script() {
        use Mechanism::Extends;
        // Godot rejects a singleton that isn't a GDScript file.
        let settings = "[autoload]\n\nGame=\"*res://game.gd\"\nSaved=\"*uid://game\"\nHud=\"*res://game.tscn\"\n";
        // `score` is inherited from `game.gd`, `name` from `Node` above it.
        let by_path = "extends Game\n\n\nfunc f():\n\tprint(score, name, nope)\n";
        let project = project_of(&[
            ("by_path.gd", by_path),
            ("by_uid.gd", "extends Saved\n"),
            ("game.gd", "extends Node\n\nvar score\n"),
            ("game.gd.uid", "uid://game\n"),
            (
                "game.tscn",
                "[gd_scene format=3 uid=\"uid://scene\"]\n\n[node name=\"Game\" type=\"Node\"]\n",
            ),
            ("of_scene.gd", "extends Hud\n"),
            (PROJECT_GODOT, settings),
        ]);
        assert_eq!(
            edges(&project),
            [
                ("by_path.gd", "game.gd", Extends),
                ("by_uid.gd", "game.gd", Extends),
            ]
        );
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|u| (u.from.as_str(), u.target.as_deref()))
            .collect();
        assert_eq!(
            unresolved,
            [("by_path.gd", Some("nope")), ("of_scene.gd", Some("Hud"))]
        );
        assert_eq!(project.class_depths["by_path.gd"][0].depth, 2);
    }

    /// Builds `base.gd` and a `child.gd` that extends it by uid, for `godot`.
    fn build_with_uid_extends(godot: GodotVersion) -> Project {
        // Where the extends holds, the chain ends at `RefCounted` and names
        // `nope`. Where it doesn't, the parent is unknown.
        let child = "extends \"uid://base\"\n\n\nfunc f():\n\tprint(hp, nope)\n";
        let files = [
            ("base.gd", "var hp\n"),
            ("base.gd.uid", "uid://base\n"),
            ("child.gd", child),
        ];
        crate::in_memory::project_with(godot, &files, "")
    }

    #[test]
    fn build_follows_an_extends_uid_only_where_godot_takes_it() {
        let old = build_with_uid_extends(GodotVersion::V4_7);
        assert_eq!(old.dependencies.len(), 1);
        let missing = |project: &Project| -> Vec<Option<String>> {
            project
                .unresolved
                .iter()
                .map(|u| u.target.clone())
                .collect()
        };
        assert_eq!(missing(&old), [Some("nope".to_string())]);
        assert_eq!(old.class_depths["child.gd"][0].depth, 2);
        let new = build_with_uid_extends(GodotVersion::V4_8);
        assert_eq!(new.dependencies.len(), 0);
        assert_eq!(new.unresolved.len(), 0);
        assert_eq!(new.class_depths["child.gd"][0].depth, 1);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_counts_what_names_no_engine_name_project_class_or_file_on_disk() {
        use Mechanism::{ClassRef, Load, Preload};
        // `position` is Node2D's member, `Ghost` a name nothing declares.
        // An imported file keeps its uid in its `.import` file.
        let a = r#"extends Node2D

var input: Input
var b: B
var missing: Missing


func f():
	print(position, Ghost)
	load(str(1))
	preload("res://icon.png")
	preload("res://gone.gd")
	preload("../above.gd")
	preload("uid://imported")
	preload("uid://gone")
"#;
        let c = r#"[gd_scene format=3 uid="uid://c"]

[ext_resource type="Resource" path="gone.tres" id="1"]

[node name="C" type="Node"]
data = ExtResource("1")
script = ExtResource("9")
"#;
        let project = project_of(&[
            ("a.gd", a),
            ("b.gd", "class_name B\n"),
            ("c.tscn", c),
            ("icon.png", ""),
            ("icon.png.import", "[remap]\nuid=\"uid://imported\"\n"),
        ]);
        assert_eq!(edges(&project), [("a.gd", "b.gd", ClassRef)]);
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|u| (u.from.as_str(), u.mechanism, u.target.as_deref()))
            .collect();
        assert_eq!(
            unresolved,
            [
                ("a.gd", ClassRef, Some("Missing")),
                ("a.gd", ClassRef, Some("Ghost")),
                ("a.gd", Load, None),
                ("a.gd", Preload, Some("res://gone.gd")),
                ("a.gd", Preload, Some("../above.gd")),
                ("a.gd", Preload, Some("uid://gone")),
                ("c.tscn", Mechanism::ResourceRef, Some("gone.tres")),
                ("c.tscn", Mechanism::Attaches, Some(r#"ExtResource("9")"#)),
            ]
        );
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_follows_a_load_or_preload_of_a_constant_to_its_string() {
        use Mechanism::{Load, Preload};
        let library = "class_name Library\nconst ADD = \"uid://add\"\nconst REL = \"icons/rel.tres\"\nconst SAVE = \"user://save.tres\"\nconst PNG = \"res://icon.png\"\nconst BUILT = \"res://\" + \"x\"\nvar FIELD = \"res://own.tres\"\n";
        let base = "class_name Base\nconst INHERITED = \"res://inherited.tres\"\n";
        let editor = "extends Base\nconst OWN = \"res://own.tres\"\nclass In:\n\tfunc g():\n\t\tload(OWN)\nfunc f():\n\tload(Library.ADD)\n\tload(OWN)\n\tload(INHERITED)\n\tload(Library.REL)\n\tpreload(Library.REL)\n\tload(Library.PNG)\n\tload(Library.SAVE)\n\tload(\"user://save.tres\")\n\tload(Library.BUILT)\n\tload(Library.FIELD)\n\tload(Library.GONE)\n\tload(Node.NOTIFICATION_READY)\n";
        let project = project_of(&[
            ("add.tres", RESOURCE),
            ("add.tres.uid", "uid://add\n"),
            ("base.gd", base),
            ("icon.png", ""),
            ("icons/rel.tres", RESOURCE),
            ("inherited.tres", RESOURCE),
            ("library.gd", library),
            ("own.tres", RESOURCE),
            ("ui/editor.gd", editor),
            ("ui/icons/rel.tres", RESOURCE),
        ]);
        let found: Vec<_> = project
            .dependencies
            .iter()
            .filter(|d| matches!(d.mechanism, Load | Preload))
            .map(|d| (d.span.line, d.to.as_str(), d.mechanism))
            .collect();
        // A relative preload() resolves against the preloading script's folder.
        assert_eq!(
            found,
            [
                (5, "own.tres", Load),
                (7, "add.tres", Load),
                (8, "own.tres", Load),
                (9, "inherited.tres", Load),
                (10, "icons/rel.tres", Load),
                (11, "ui/icons/rel.tres", Preload),
            ]
        );
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|u| (u.line, u.target.as_deref()))
            .collect();
        // `Library.PNG` names a file that is no project file, and a
        // `user://` path, literal or constant, names the user data folder.
        assert_eq!(
            unresolved,
            [
                (15, Some("Library.BUILT")),
                (16, Some("Library.FIELD")),
                (17, Some("Library.GONE")),
                (18, Some("Node.NOTIFICATION_READY")),
            ]
        );
    }

    #[test]
    fn build_counts_a_constant_behind_a_broken_script_as_nothing() {
        let library = "class_name Library\nconst ICON = \"res://icon.tres\"\nfunc broken(:\n";
        let mid = "class_name Mid\nextends Base\nfunc broken(:\n";
        let base = "class_name Base\nconst LOGO = \"res://logo.tres\"\n";
        let editor = "func f():\n\tload(Library.ICON)\n\tload(Mid.LOGO)\n\tload(Base.LOGO)\n";
        let project = project_of(&[
            ("base.gd", base),
            ("editor.gd", editor),
            ("icon.tres", RESOURCE),
            ("library.gd", library),
            ("logo.tres", RESOURCE),
            ("mid.gd", mid),
        ]);
        let broken =
            ["library.gd", "mid.gd"].map(|path| project.scripts[path].parse_error.is_some());
        assert_eq!(broken, [true, true]);
        let found: Vec<_> = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::Load)
            .map(|d| (d.span.line, d.to.as_str()))
            .collect();
        assert_eq!(found, [(4, "logo.tres")]);
        assert!(project.unresolved.is_empty(), "{:?}", project.unresolved);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_finds_the_resource_paths_that_name_nothing_on_disk() {
        let a = r#"const ICON = "res://icon.png"
const LEVELS = "res://levels"
const ROOT = "res://"
const GONE = "res://gone.png"
const ICON_UID = "uid://icon"
const SHADER = "uid://shader"
const B = "uid://b"
const GHOST = "uid://ghost"
const DELETED = "uid://deleted"
"#;
        // A known uid wins over a stale path. An unknown uid fails even with
        // a valid path. A path without a uid is relative to the scene's
        // folder. A binary resource keeps its uid in a header gdarch can't read.
        let c = r#"[gd_scene format=3 uid="uid://c"]

[ext_resource type="Texture2D" uid="uid://icon" path="res://moved.png" id="1"]
[ext_resource type="Texture2D" uid="uid://stale" path="res://icon.png" id="2"]
[ext_resource type="PackedScene" path="c.tscn" id="3"]
[ext_resource type="Resource" path="gone.tres" id="4"]
[ext_resource type="Theme" uid="uid://binary" path="res://theme.res" id="5"]

[node name="C" type="Node"]
a = ExtResource("1")
b = ExtResource("2")
c = ExtResource("3")
d = ExtResource("4")
e = ExtResource("5")
next = "res://gone.tscn"
"#;
        let settings = "config_version=5\n\n[application]\nrun/main_scene=\"uid://c\"\n\n[autoload]\n\n\nGone=\"*res://gone.gd\"\n";
        let project = project_of(&[
            ("a.gd", a),
            ("b.gd", ""),
            ("b.gd.uid", "uid://b\n"),
            // A `.import` file left behind by a deleted file names nothing.
            ("deleted.png.import", "[remap]\nuid=\"uid://deleted\"\n"),
            ("fx.gdshader", ""),
            ("fx.gdshader.uid", "uid://shader\n"),
            ("icon.png", ""),
            ("icon.png.import", "[remap]\nuid=\"uid://icon\"\n"),
            ("levels/c.tscn", c),
            (PROJECT_GODOT, settings),
            ("theme.res", ""),
        ]);
        let missing: Vec<_> = project
            .missing_paths
            .iter()
            .map(|missing| {
                (
                    missing.from.as_str(),
                    missing.span.line,
                    missing.path.as_str(),
                )
            })
            .collect();
        assert_eq!(
            missing,
            [
                ("a.gd", 4, "res://gone.png"),
                ("a.gd", 8, "uid://ghost"),
                ("a.gd", 9, "uid://deleted"),
                ("levels/c.tscn", 4, "uid://stale"),
                ("levels/c.tscn", 6, "gone.tres"),
                ("levels/c.tscn", 15, "res://gone.tscn"),
                ("project.godot", 9, "res://gone.gd"),
            ]
        );
        // Godot loads a texture by its known uid whatever the path says.
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|unresolved| (unresolved.from.as_str(), unresolved.target.as_deref()))
            .collect();
        assert_eq!(unresolved, [("levels/c.tscn", Some("gone.tres"))]);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_finds_the_roots_and_what_each_file_uses() {
        // A script in a property makes no dependency, but Godot loads it.
        let main = r#"[gd_scene format=3 uid="uid://main"]

[ext_resource type="Script" path="res://helper.gd" id="1"]
[ext_resource type="Script" path="res://menu.gd" id="2"]

[node name="Main" type="Node"]
helper = ExtResource("1")
script = ExtResource("2")
"#;
        let settings = r#"[application]

run/main_scene="uid://main"
config/icon="res://icon.png"

[audio]

buses/default_bus_layout="res://default_bus_layout.tres"

[autoload]

Auto="*res://auto.gd"

[gui]

theme/custom="res://theme.tres"
"#;
        let empty = "extends Node\n";
        let project = project_of(&[
            ("addons/x/plugin.gd", empty),
            ("auto.gd", empty),
            ("default_bus_layout.tres", RESOURCE),
            ("door.glb.import", "[params]\nmaterial=\"res://mat.tres\"\n"),
            ("helper.gd", empty),
            ("main.tscn", main),
            ("mat.tres", RESOURCE),
            (
                "menu.gd",
                "extends Node\n\nvar next = \"res://menu.tscn\"\n",
            ),
            (
                "menu.tscn",
                "[gd_scene format=3]\n\n[node name=\"Menu\" type=\"Node\"]\n",
            ),
            ("old.gd", empty),
            ("old.tscn", &attaching("old.gd")),
            // The scene factory: dropped from the dependencies, kept as a use.
            (
                "player.gd",
                "extends Node\n\nconst PLAYER = preload(\"res://player.tscn\")\n",
            ),
            ("player.tscn", &attaching("player.gd")),
            (PROJECT_GODOT, settings),
            ("theme.tres", RESOURCE),
        ]);
        let reach = &project.reach;
        assert_eq!(reach.main_scene.as_deref(), Some("main.tscn"));
        let roots: Vec<&str> = reach.roots.iter().map(String::as_str).collect();
        assert_eq!(
            roots,
            [
                "addons/x/plugin.gd",
                "auto.gd",
                "default_bus_layout.tres",
                "main.tscn",
                "mat.tres",
                "theme.tres",
            ]
        );
        let uses: Vec<(&str, Vec<&str>)> = reach
            .uses
            .iter()
            .map(|(from, to)| (from.as_str(), to.iter().map(String::as_str).collect()))
            .collect();
        assert_eq!(
            uses,
            [
                ("main.tscn", vec!["helper.gd", "menu.gd"]),
                ("menu.gd", vec!["menu.tscn"]),
                ("old.tscn", vec!["old.gd"]),
                ("player.gd", vec!["player.tscn"]),
                ("player.tscn", vec!["player.gd"]),
            ]
        );
    }

    /// The targets `files` leave unresolved under the `gdarch.toml` text
    /// `config`, in order.
    fn unresolved_with(files: &[(&str, &str)], config: &str) -> Vec<String> {
        let project = crate::in_memory::project_with(GodotVersion::V4_7, files, config);
        project
            .unresolved
            .iter()
            .map(|u| format!("{} {}", u.from, u.target.as_deref().unwrap_or("")))
            .collect()
    }

    /// The targets `files` leave unresolved, in order.
    fn unresolved(files: &[(&str, &str)]) -> Vec<String> {
        unresolved_with(files, "")
    }

    #[test]
    fn build_resolves_a_type_that_a_project_ancestor_declares_at_any_depth() {
        let grand = "class_name Grand\nextends Node\nenum Mode { A }\nclass Part:\n\tpass\nconst Bullet = 1\n";
        let child = "extends Parent\nvar a: Mode\nvar b: Part\nvar c: Bullet\nvar d: ProcessMode\nvar e: Missing\n";
        let files = [
            ("child.gd", child),
            ("grand.gd", grand),
            ("parent.gd", "class_name Parent\nextends Grand\n"),
        ];
        assert_eq!(unresolved(&files), ["child.gd Missing"]);
    }

    #[test]
    fn build_resolves_a_name_in_an_inner_class_through_its_own_extends() {
        // `reference` is RefCounted's, through Other.
        let a = "extends Node\nclass In extends Other:\n\tfunc f():\n\t\tprint(hp, reference)\nfunc g():\n\tprint(hp)\n";
        let files = [("a.gd", a), ("other.gd", "class_name Other\nvar hp\n")];
        assert_eq!(unresolved(&files), ["a.gd hp"]);
    }

    #[test]
    fn build_resolves_values_through_engine_members_and_global_names() {
        let node = "extends Node2D\nfunc f():\n\tprint(position, queue_free, NOTIFICATION_READY, KEY_ESCAPE, OK, PI, Input, ghost)\n";
        // No extends is RefCounted, which has no `position`.
        let bare = "func f():\n\tprint(reference, position)\n";
        let files = [("bare.gd", bare), ("node.gd", node)];
        assert_eq!(unresolved(&files), ["bare.gd position", "node.gd ghost"]);
    }

    #[test]
    fn build_resolves_listed_extension_classes_and_stops_at_one_as_a_base() {
        let a = "var video: Video\nfunc f():\n\tprint(Video, Videos)\n";
        let x = "class_name X\nextends Video\nfunc f():\n\tprint(frame_count)\n";
        let files = [("a.gd", a), ("x.gd", x)];
        let config = "extension-classes = [\"Video\"]\n";
        assert_eq!(unresolved_with(&files, config), ["a.gd Videos"]);
    }

    #[test]
    fn build_counts_nothing_that_a_broken_file_may_declare() {
        let child = "extends Parent\nvar mode: Mode\nfunc f():\n\tprint(speed)\n";
        let outside = "extends \"res://addons/base.gd\"\nfunc f():\n\tprint(speed)\n";
        let files = [
            ("child.gd", child),
            ("outside.gd", outside),
            ("parent.gd", "class_name Parent\nfunc broken(:\n"),
        ];
        assert_eq!(unresolved(&files), ["outside.gd res://addons/base.gd"]);
    }

    #[test]
    fn build_follows_a_dotted_extends_into_the_inner_class_and_a_sibling() {
        let lib = "class_name Lib\nvar top\nclass Inner:\n\tvar deep\n";
        // `B` extends a sibling inner class, declared by the file.
        let a = "extends Lib.Inner\nclass Sib:\n\tpass\nclass B extends Sib:\n\tpass\nclass C extends \"res://lib.gd\".Inner:\n\tfunc f():\n\t\tprint(deep, missing)\nfunc g():\n\tprint(deep, top)\n";
        let files = [("a.gd", a), ("lib.gd", lib)];
        assert_eq!(unresolved(&files), ["a.gd missing", "a.gd top"]);
    }

    #[test]
    fn build_warns_on_a_class_name_or_uid_that_an_earlier_file_declares() {
        let uid_x = "[gd_scene format=3 uid=\"uid://x\"]\n\n[node name=\"X\" type=\"Node\"]\n";
        let project = project_of(&[
            ("a.gd", "class_name Board\n"),
            ("b.gd", "class_name Board\n"),
            ("c.gd", "var board: Board\n"),
            ("x.tscn", uid_x),
            ("y.tscn", uid_x),
        ]);
        assert_eq!(project.dependencies[0].to, "a.gd");
        let warnings: Vec<_> = project.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(
            warnings,
            [
                "b.gd declares class_name Board like a.gd, so gdarch resolves Board to a.gd",
                "y.tscn has uid://x like x.tscn, so gdarch resolves uid://x to x.tscn",
            ]
        );
    }
}
