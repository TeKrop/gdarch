//! Resolves references across files into dependencies, and finds tangles.
mod missing;
mod node_paths;
mod reach;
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
    Call, ClassDepth, Confidence, DeclarationKind, Dependency, ExtResource, Facts, FileKind,
    InheritedScene, LineViews, Mechanism, OnDisk, Project, ProjectSettings, SceneFacts, SceneNode,
    SceneProperty, Script, ScriptFacts, ScriptValue, SignalFlow, UidFile, Unresolved, Uses,
    Warning, WrittenName, class_path,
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
/// `on_disk` holds every file and folder on disk, project file or not.
/// The project takes the text of each script and scene from `facts`: after
/// the move, the script facts' `lines`, `calls`, `emits` and `class_names` and the scene facts' `text` and `properties` are empty,
/// so nothing in `build` may read them.
pub(crate) fn build(
    files: Vec<String>,
    OnDisk {
        existing, hidden, ..
    }: &OnDisk,
    Facts {
        mut scripts,
        mut scenes,
        uid_files,
        import_paths,
    }: Facts,
    settings: &ProjectSettings,
    extension_classes: &BTreeSet<String>,
    godot: GodotVersion,
    wiring_scripts: BTreeSet<String>,
) -> Project {
    let (moved_scripts, moved_scenes) = take_moved(&mut scripts, &mut scenes);
    let (scripts, scenes) = (scripts.as_slice(), scenes.as_slice());
    let project_files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut warnings = Vec::new();
    let resolver = Resolver {
        scripts: scripts_by_path(scripts),
        declared: declared(scripts),
        constants: constants(scripts),
        classes: class_paths(scripts, &mut warnings),
        autoloads: autoload_paths(settings),
        uids: uid_paths(scenes, &uid_files, &project_files, &mut warnings),
        asset_uids: asset_uids(&uid_files, &project_files, existing),
        files: project_files,
        existing,
        hidden,
        extension_classes,
        godot,
    };
    let resolved = resolve_all(scripts, scenes, &resolver);
    Project {
        tangles: tangles(&files, &resolved.dependencies),
        dependencies: resolved.dependencies,
        unresolved: resolved.unresolved,
        signal_flows: resolved.signal_flows,
        event_buses: node_paths::event_buses(&resolver),
        wiring_scripts,
        missing_paths: missing::missing_paths(scripts, scenes, settings, &resolver),
        autoloads: settings.autoloads.clone(),
        reach: reach::reach(&files, settings, &import_paths, resolved.uses, &resolver),
        scripts: analyzed_scripts(scripts, moved_scripts, &resolver),
        scenes: node_paths::analyzed_scenes(scenes, moved_scenes, &resolver),
        inherited_scenes: inherited_scenes(scenes, &resolver),
        warnings,
        godot,
        // `analyze` moves the walk's files in, since the graph never reads them.
        disk_files: BTreeSet::new(),
        // Last, since the resolver borrows it.
        files,
    }
}

/// What the analyzed script takes from its facts without a copy.
struct MovedScript {
    lines: LineViews,
    calls: Vec<Call>,
    emits: Vec<Call>,
    class_names: Vec<WrittenName>,
}

/// What the analyzed scene takes from its facts without a copy.
pub(super) struct MovedScene {
    pub(super) text: String,
    pub(super) properties: Vec<SceneProperty>,
}

/// What each script and each scene moves out of its facts, in order, so the
/// analyzed project takes it without a copy: a [`MovedScript`] per script and
/// a [`MovedScene`] per scene.
fn take_moved(
    scripts: &mut [ScriptFacts],
    scenes: &mut [SceneFacts],
) -> (Vec<MovedScript>, Vec<MovedScene>) {
    let moved_scripts = scripts.iter_mut().map(|script| MovedScript {
        lines: mem::take(&mut script.lines),
        calls: mem::take(&mut script.calls),
        emits: mem::take(&mut script.emits),
        class_names: mem::take(&mut script.class_names),
    });
    let moved_scenes = scenes.iter_mut().map(|scene| MovedScene {
        text: mem::take(&mut scene.text),
        properties: mem::take(&mut scene.properties),
    });
    (moved_scripts.collect(), moved_scenes.collect())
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
    let Dropped { kept, dropped } = with_node_paths(dependencies, scenes, resolver);
    let uses = reach::uses(scripts, scenes, kept.iter().chain(&dropped), resolver);
    Resolved {
        dependencies: kept,
        uses,
        unresolved,
        signal_flows: signals.flows,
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

/// `dependencies` and the `node-path` dependencies of `scenes`, split by the
/// scene factory drop: a script may use the scene whose root it attaches to.
fn with_node_paths(
    mut dependencies: Vec<Dependency>,
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Dropped {
    dependencies.extend(node_paths::node_path_dependencies(scenes, resolver));
    let roots = root_scripts(scenes, resolver);
    let (dropped, mut kept): (Vec<_>, Vec<_>) = dependencies
        .into_iter()
        .partition(|d| roots.get(d.to.as_str()) == Some(&d.from));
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

/// The uids of the `.uid` and `.import` files in `uid_files` whose file is on
/// disk but is no project file, such as a shader or a texture. Like a
/// `.uid` file, an `.import` file left behind by a move names nothing.
fn asset_uids<'f>(
    uid_files: &'f [UidFile],
    files: &BTreeSet<&str>,
    existing: &BTreeSet<String>,
) -> BTreeSet<&'f str> {
    let assets = uid_files
        .iter()
        .filter(|file| !files.contains(file.path.as_str()) && existing.contains(&file.path));
    assets.map(|file| file.uid.as_str()).collect()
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

/// What the rules read of each script, by path. `moved` holds what
/// [`take_moved`] moved out of each script, in the order of `scripts`.
fn analyzed_scripts(
    scripts: &[ScriptFacts],
    moved: Vec<MovedScript>,
    resolver: &Resolver<'_>,
) -> BTreeMap<String, Script> {
    debug_assert_eq!(scripts.len(), moved.len(), "one move per script");
    let analyzed = scripts.iter().zip(moved).map(|(script, moved)| {
        (
            script.path.clone(),
            analyzed_script(script, moved, resolver),
        )
    });
    analyzed.collect()
}

/// What the rules read of `script`, with what `moved` holds and the depth of each
/// of its classes.
fn analyzed_script(script: &ScriptFacts, moved: MovedScript, resolver: &Resolver<'_>) -> Script {
    let inner = script
        .declarations
        .iter()
        .filter(|d| d.kind == DeclarationKind::Class);
    let inner = inner.map(|d| Some(class_path(d.class.as_deref(), &d.name)));
    let depths = iter::once(None).chain(inner).map(|class| ClassDepth {
        depth: resolver.depth(&script.path, class.as_deref()),
        class,
    });
    Script {
        depths: depths.collect(),
        lines: moved.lines,
        calls: moved.calls,
        emits: moved.emits,
        class_names: moved.class_names,
        ..Script::from(script)
    }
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
fn root_scripts<'s>(
    scenes: &'s [SceneFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<&'s str, String> {
    let by_path: BTreeMap<&str, &SceneFacts> = scenes
        .iter()
        .map(|scene| (scene.path.as_str(), scene))
        .collect();
    scenes
        .iter()
        .filter_map(|scene| Some((scene.path.as_str(), root_script(scene, &by_path, resolver)?)))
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
    use crate::model::{
        Autoload, Declaration, ExtResource, ParseError, Reference, ResourcePath, SceneNode, Span,
        Target,
    };

    /// A scene with one `ext_resource` and one reference per entry. An
    /// `attaches` entry becomes the root node's script.
    #[expect(clippy::too_many_lines, reason = "fixture data")]
    fn scene(path: &str, uid: &str, entries: &[(Mechanism, Option<&str>, &str)]) -> SceneFacts {
        let mut root = SceneNode {
            name: "Root".to_string(),
            parent: None,
            kind: None,
            instance: None,
            groups: Vec::new(),
            unique_name: false,
            script: None,
            span: Span::on_line(1),
        };
        let mut ext_resources = Vec::new();
        let mut references = Vec::new();
        root.script = entries
            .iter()
            .rposition(|&(mechanism, _, _)| mechanism == Mechanism::Attaches)
            .map(|line| ScriptValue::Ext(line.to_string()));
        for (line, &(mechanism, uid, path)) in entries.iter().enumerate() {
            let id = line.to_string();
            let uid = uid.map(str::to_string);
            ext_resources.push(ExtResource {
                id,
                uid: uid.clone(),
                path: path.to_string(),
                kind: None,
                span: Span::on_line(line),
            });
            let target = Target::Resource {
                uid,
                path: path.to_string(),
            };
            references.push(Reference {
                mechanism,
                target,
                span: Span::on_line(line),
                class: None,
            });
        }
        SceneFacts {
            path: path.to_string(),
            uid: Some(uid.to_string()),
            ext_resources,
            nodes: vec![root],
            references,
            ..SceneFacts::default()
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_scene_dependencies_by_uid_then_path() {
        use Mechanism::*;
        let files = [
            "enemy.gd",
            "enemy.tscn",
            "level.tscn",
            "stats.tres",
            "tool.gd",
        ];
        let scenes = [
            scene(
                "enemy.tscn",
                "uid://enemy",
                // A stale path, and the uid from the script's .uid file.
                &[(Attaches, Some("uid://enemy_gd"), "res://old/enemy.gd")],
            ),
            scene(
                "level.tscn",
                "uid://level",
                &[
                    (Instances, Some("uid://enemy"), "res://old/enemy.tscn"),
                    (ResourceRef, Some("uid://icon"), "res://icon.png"),
                    // An unknown uid falls back to the path.
                    (ResourceRef, Some("uid://gone"), "stats.tres"),
                    // So does the uid of a `.uid` file whose script is gone.
                    (Attaches, Some("uid://tool"), "res://tool.gd"),
                    // A script in a property is no resource-ref.
                    (ResourceRef, None, "res://tool.gd"),
                ],
            ),
        ];
        let script = ScriptFacts {
            path: "enemy.gd".to_string(),
            references: [
                // The scene factory idiom: dropped.
                (Preload, "res://enemy.tscn"),
                (Load, "uid://level"),
            ]
            .into_iter()
            .map(|(mechanism, path)| Reference {
                mechanism,
                target: Target::Path(path.to_string()),
                span: Span::on_line(1),
                class: None,
            })
            .collect(),
            ..ScriptFacts::default()
        };
        let uid_files = vec![
            UidFile {
                uid: "uid://enemy_gd".to_string(),
                path: "enemy.gd".to_string(),
            },
            // Left behind by a move outside the editor: Godot ignores it.
            UidFile {
                uid: "uid://tool".to_string(),
                path: "old/tool.gd".to_string(),
            },
        ];
        let project = build(
            files.map(str::to_string).to_vec(),
            &OnDisk::default(),
            Facts {
                scripts: vec![script],
                scenes: scenes.into(),
                uid_files,
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
            [
                ("enemy.gd", "level.tscn", Load),
                ("enemy.tscn", "enemy.gd", Attaches),
                ("level.tscn", "enemy.tscn", Instances),
                ("level.tscn", "stats.tres", ResourceRef),
                ("level.tscn", "tool.gd", Attaches),
            ]
        );
        assert_eq!(
            project.tangles.all,
            [["enemy.gd", "enemy.tscn", "level.tscn"]]
        );
    }

    /// The scene `path`, whose root node instances `base`.
    fn inheriting(path: &str, base: &str) -> SceneFacts {
        let text = format!(
            "[gd_scene format=3]\n\n[ext_resource type=\"PackedScene\" path=\"res://{base}\" id=\"1\"]\n\n[node name=\"Root\" instance=ExtResource(\"1\")]\n"
        );
        crate::scene::extract(path, text.as_bytes(), GodotVersion::default())
    }

    #[test]
    fn build_counts_each_instance_step_of_an_inherited_scene_and_each_looped_scene_once() {
        let scenes = [
            inheriting("a.tscn", "b.tscn"),
            inheriting("b.tscn", "a.tscn"),
            inheriting("boss.tscn", "robot.tscn"),
            inheriting("robot.tscn", "robot.glb"),
        ];
        let files: Vec<String> = ["a.tscn", "b.tscn", "boss.tscn", "robot.tscn"]
            .map(String::from)
            .to_vec();
        let mut existing: BTreeSet<String> = files.iter().cloned().collect();
        existing.insert("robot.glb".to_string());
        let settings = ProjectSettings::default();
        let project = build(
            files,
            &OnDisk::with_existing(existing),
            Facts {
                scenes: scenes.into(),
                ..Facts::default()
            },
            &settings,
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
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

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_drops_the_scene_factory_through_an_inherited_scene() {
        use Mechanism::*;
        let files = [
            "base.tscn",
            "boss.tscn",
            "cleared.tscn",
            "enemy.gd",
            "loop.tscn",
        ];
        let base = scene("base.tscn", "uid://base", &[(Attaches, None, "enemy.gd")]);
        let mut boss = scene("boss.tscn", "uid://boss", &[(Instances, None, "base.tscn")]);
        boss.nodes[0].instance = Some("0".to_string());
        // A scene that inherits from itself ends the walk.
        let mut looped = scene("loop.tscn", "uid://loop", &[(Instances, None, "loop.tscn")]);
        looped.nodes[0].instance = Some("0".to_string());
        // `script = null` clears the base scene's script: no drop.
        let mut cleared = scene(
            "cleared.tscn",
            "uid://cleared",
            &[(Instances, None, "base.tscn")],
        );
        cleared.nodes[0].instance = Some("0".to_string());
        cleared.nodes[0].script = Some(ScriptValue::Null);
        let script = ScriptFacts {
            path: "enemy.gd".to_string(),
            references: ["res://boss.tscn", "res://cleared.tscn", "res://loop.tscn"]
                .into_iter()
                .map(|path| Reference {
                    mechanism: Preload,
                    target: Target::Path(path.to_string()),
                    span: Span::on_line(1),
                    class: None,
                })
                .collect(),
            ..ScriptFacts::default()
        };
        let project = build(
            files.map(str::to_string).to_vec(),
            &OnDisk::default(),
            Facts {
                scripts: vec![script],
                scenes: vec![base, boss, cleared, looped],
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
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

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_singleton_autoload_names_to_their_file() {
        let files = ["events.gd", "hud.gd", "music.tscn", "save.gd"];
        let script = ScriptFacts {
            path: "hud.gd".to_string(),
            references: [
                (Mechanism::ClassRef, "Events"),
                // No `*`: no global name, so `Save` stays unresolved.
                (Mechanism::ClassRef, "Save"),
                // A scene autoload by uid, as Godot 4.4+ may write it.
                (Mechanism::ClassRef, "Music"),
            ]
            .into_iter()
            .map(|(mechanism, name)| Reference {
                mechanism,
                target: Target::Class(name.to_string()),
                span: Span::on_line(1),
                class: None,
            })
            .collect(),
            ..ScriptFacts::default()
        };
        let autoload = |name: &str, path: &str, singleton| Autoload {
            name: name.to_string(),
            path: path.to_string(),
            singleton,
            span: Span::on_line(1),
        };
        let settings = ProjectSettings {
            autoloads: vec![
                autoload("Events", "res://events.gd", true),
                autoload("Save", "res://save.gd", false),
                autoload("Music", "uid://music", true),
            ],
            ..ProjectSettings::default()
        };
        let music = scene("music.tscn", "uid://music", &[]);
        let project = build(
            files.map(str::to_string).to_vec(),
            &OnDisk::default(),
            Facts {
                scripts: vec![script],
                scenes: vec![music],
                ..Facts::default()
            },
            &settings,
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
            [
                ("hud.gd", "events.gd", Mechanism::Autoload),
                ("hud.gd", "music.tscn", Mechanism::Autoload),
            ]
        );
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_an_extends_of_a_singleton_autoload_script() {
        use Mechanism::{ClassRef, Extends};
        let files = [
            "by_path.gd",
            "by_uid.gd",
            "game.gd",
            "game.tscn",
            "of_scene.gd",
        ];
        let mut game = script("game.gd", None, vec![reference(Extends, class("Node"))]);
        game.declarations
            .push(declared(DeclarationKind::Var, "score"));
        let by_path = script(
            "by_path.gd",
            None,
            vec![
                reference(Extends, class("Game")),
                // Inherited from `game.gd`, or from `Node` above it.
                reference(ClassRef, value("score")),
                reference(ClassRef, value("name")),
                reference(ClassRef, value("nope")),
            ],
        );
        let by_uid = script("by_uid.gd", None, vec![reference(Extends, class("Saved"))]);
        // Godot rejects a singleton that isn't a GDScript file.
        let of_scene = script("of_scene.gd", None, vec![reference(Extends, class("Hud"))]);
        let autoload = |name: &str, path: &str| Autoload {
            name: name.to_string(),
            path: path.to_string(),
            singleton: true,
            span: Span::on_line(1),
        };
        let settings = ProjectSettings {
            autoloads: vec![
                autoload("Game", "res://game.gd"),
                autoload("Saved", "uid://game"),
                autoload("Hud", "res://game.tscn"),
            ],
            ..ProjectSettings::default()
        };
        let project = build(
            files.map(str::to_string).to_vec(),
            &OnDisk::with_existing(files.map(str::to_string)),
            Facts {
                scripts: vec![by_path, by_uid, game, of_scene],
                scenes: vec![scene("game.tscn", "uid://scene", &[])],
                uid_files: vec![uid_file("uid://game", "game.gd")],
                ..Facts::default()
            },
            &settings,
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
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
        assert_eq!(project.scripts["by_path.gd"].depths[0].depth, 2);
    }

    /// Builds `base.gd` and a `child.gd` that extends it by uid, for `godot`.
    fn build_with_uid_extends(godot: GodotVersion) -> Project {
        let files = ["base.gd", "child.gd"];
        let mut base = script("base.gd", None, Vec::new());
        base.declarations.push(declared(DeclarationKind::Var, "hp"));
        build(
            files.map(str::to_string).to_vec(),
            &OnDisk::with_existing(files.map(str::to_string)),
            Facts {
                scripts: vec![
                    base,
                    script(
                        "child.gd",
                        None,
                        vec![
                            reference(Mechanism::Extends, Target::Path("uid://base".to_string())),
                            reference(Mechanism::ClassRef, value("hp")),
                            // Where the extends holds, the chain ends at `RefCounted`
                            // and names `nope`. Where it doesn't, the parent is unknown.
                            reference(Mechanism::ClassRef, value("nope")),
                        ],
                    ),
                ],
                scenes: Vec::new(),
                uid_files: vec![uid_file("uid://base", "base.gd")],
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            godot,
            BTreeSet::new(),
        )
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
        assert_eq!(old.scripts["child.gd"].depths[0].depth, 2);
        let new = build_with_uid_extends(GodotVersion::V4_8);
        assert_eq!(new.dependencies.len(), 0);
        assert_eq!(new.unresolved.len(), 0);
        assert_eq!(new.scripts["child.gd"].depths[0].depth, 1);
    }

    /// A script at `path` declaring `class_name`, if any, with `references`.
    fn script(path: &str, class_name: Option<&str>, references: Vec<Reference>) -> ScriptFacts {
        let declarations = class_name.map(|name| Declaration {
            kind: DeclarationKind::ClassName,
            name: name.to_string(),
            span: Span::on_line(1),
            public: true,
            class: None,
            literal: None,
        });
        ScriptFacts {
            path: path.to_string(),
            declarations: declarations.into_iter().collect(),
            references,
            ..ScriptFacts::default()
        }
    }

    /// A reference on line 1.
    fn reference(mechanism: Mechanism, target: Target) -> Reference {
        Reference {
            mechanism,
            target,
            span: Span::on_line(1),
            class: None,
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_counts_what_names_no_engine_name_project_class_or_file_on_disk() {
        use Mechanism::{ClassRef, Extends, Load, Preload};
        let path = |path: &str| Target::Path(path.to_string());
        let a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Node2D")),
                reference(ClassRef, class("Input")),
                reference(ClassRef, class("B")),
                reference(ClassRef, class("Missing")),
                // Node2D's member, then a name nothing declares.
                reference(ClassRef, value("position")),
                reference(ClassRef, value("Ghost")),
                reference(Load, Target::Expression),
                reference(Preload, path("res://icon.png")),
                reference(Preload, path("res://gone.gd")),
                reference(Preload, path("../above.gd")),
                // An imported file keeps its uid in its `.import` file.
                reference(Preload, path("uid://imported")),
                reference(Preload, path("uid://gone")),
            ],
        );
        let b = script("b.gd", Some("B"), Vec::new());
        let mut c = scene(
            "c.tscn",
            "uid://c",
            &[(Mechanism::ResourceRef, None, "gone.tres")],
        );
        c.references.push(reference(
            Mechanism::Attaches,
            Target::Undeclared("9".to_string()),
        ));
        let existing = ["a.gd", "b.gd", "c.tscn", "icon.png"].map(str::to_string);
        let project = build(
            ["a.gd", "b.gd", "c.tscn"].map(str::to_string).to_vec(),
            &OnDisk::with_existing(existing),
            Facts {
                scripts: vec![a, b],
                scenes: vec![c],
                uid_files: vec![uid_file("uid://imported", "icon.png")],
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(found, [("a.gd", "b.gd", ClassRef)]);
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|u| (u.from.as_str(), u.mechanism, u.target.as_deref()))
            .collect();
        assert_eq!(
            unresolved,
            [
                ("a.gd", ClassRef, Some("Ghost")),
                ("a.gd", ClassRef, Some("Missing")),
                ("a.gd", Preload, Some("../above.gd")),
                ("a.gd", Preload, Some("res://gone.gd")),
                ("a.gd", Preload, Some("uid://gone")),
                ("a.gd", Load, None),
                // The helper puts its entries from line 0.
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
        let scripts = vec![
            crate::script::extract("library.gd", library.as_bytes()),
            crate::script::extract("base.gd", base.as_bytes()),
            crate::script::extract("ui/editor.gd", editor.as_bytes()),
        ];
        let files = [
            "library.gd",
            "base.gd",
            "ui/editor.gd",
            "add.tres",
            "own.tres",
            "inherited.tres",
            "icons/rel.tres",
            "ui/icons/rel.tres",
        ]
        .map(str::to_string);
        let existing = files.iter().cloned().chain(["icon.png".to_string()]);
        let project = build(
            files.to_vec(),
            &OnDisk::with_existing(existing),
            Facts {
                scripts,
                uid_files: vec![uid_file("uid://add", "add.tres")],
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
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
        // `Library.PNG` names a file that is no project file, and a constant
        // to `user://` reads like the same literal.
        assert_eq!(
            unresolved,
            [
                (13, Some("Library.SAVE")),
                (14, Some("user://save.tres")),
                (15, Some("Library.BUILT")),
                (16, Some("Library.FIELD")),
                (17, Some("Library.GONE")),
                (18, Some("Node.NOTIFICATION_READY")),
            ]
        );
    }

    #[test]
    #[expect(clippy::too_many_lines, reason = "fixture data")]
    fn build_counts_a_constant_behind_a_broken_script_as_nothing() {
        let library = "class_name Library\nconst ICON = \"res://icon.tres\"\nfunc broken(:\n";
        let mid = "class_name Mid\nextends Base\nfunc broken(:\n";
        let base = "class_name Base\nconst LOGO = \"res://logo.tres\"\n";
        let editor = "func f():\n\tload(Library.ICON)\n\tload(Mid.LOGO)\n\tload(Base.LOGO)\n";
        let scripts = vec![
            crate::script::extract("library.gd", library.as_bytes()),
            crate::script::extract("mid.gd", mid.as_bytes()),
            crate::script::extract("base.gd", base.as_bytes()),
            crate::script::extract("editor.gd", editor.as_bytes()),
        ];
        assert!(scripts[0].parse_error.is_some());
        assert!(scripts[1].parse_error.is_some());
        let files = [
            "library.gd",
            "mid.gd",
            "base.gd",
            "editor.gd",
            "icon.tres",
            "logo.tres",
        ]
        .map(str::to_string);
        let project = build(
            files.to_vec(),
            &OnDisk::with_existing(files.iter().cloned()),
            Facts {
                scripts,
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::Load)
            .map(|d| (d.span.line, d.to.as_str()))
            .collect();
        assert_eq!(found, [(4, "logo.tres")]);
        assert!(project.unresolved.is_empty(), "{:?}", project.unresolved);
    }

    fn uid_file(uid: &str, path: &str) -> UidFile {
        UidFile {
            uid: uid.to_string(),
            path: path.to_string(),
        }
    }

    fn resource_path(path: &str, line: usize) -> ResourcePath {
        ResourcePath {
            path: path.to_string(),
            span: Span::on_line(line),
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_finds_the_resource_paths_that_name_nothing_on_disk() {
        let mut a = script("a.gd", None, Vec::new());
        a.resource_paths = [
            "res://icon.png",
            "res://levels",
            "res://",
            "res://gone.png",
            "uid://icon",
            "uid://shader",
            "uid://b",
            "uid://ghost",
            "uid://deleted",
        ]
        .iter()
        .enumerate()
        .map(|(line, path)| resource_path(path, line))
        .collect();
        let mut c = scene(
            "levels/c.tscn",
            "uid://c",
            &[
                // A known uid wins over a stale path.
                (
                    Mechanism::ResourceRef,
                    Some("uid://icon"),
                    "res://moved.png",
                ),
                // An unknown uid fails even with a valid path.
                (
                    Mechanism::ResourceRef,
                    Some("uid://stale"),
                    "res://icon.png",
                ),
                // A path without a uid is relative to the scene's folder.
                (Mechanism::ResourceRef, None, "c.tscn"),
                (Mechanism::ResourceRef, None, "gone.tres"),
                // A binary resource keeps its uid in a header gdarch can't read.
                (
                    Mechanism::ResourceRef,
                    Some("uid://binary"),
                    "res://theme.res",
                ),
            ],
        );
        c.resource_paths = vec![resource_path("res://gone.tscn", 7)];
        let settings = ProjectSettings {
            main_scene: Some(resource_path("uid://c", 4)),
            autoloads: vec![Autoload {
                name: "Gone".to_string(),
                path: "res://gone.gd".to_string(),
                singleton: true,
                span: Span::on_line(9),
            }],
            ..ProjectSettings::default()
        };
        let existing = [
            "a.gd",
            "b.gd",
            "levels",
            "levels/c.tscn",
            "icon.png",
            "icon.png.import",
            "theme.res",
            "fx.gdshader",
        ]
        .map(str::to_string);
        let project = build(
            ["a.gd", "b.gd", "levels/c.tscn"]
                .map(str::to_string)
                .to_vec(),
            &OnDisk::with_existing(existing),
            Facts {
                scripts: vec![a, script("b.gd", None, Vec::new())],
                scenes: vec![c],
                uid_files: vec![
                    uid_file("uid://icon", "icon.png"),
                    uid_file("uid://shader", "fx.gdshader"),
                    uid_file("uid://b", "b.gd"),
                    // A `.import` or `.uid` file left behind by a deleted file names nothing.
                    uid_file("uid://deleted", "deleted.png"),
                ],
                ..Facts::default()
            },
            &settings,
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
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
                ("a.gd", 3, "res://gone.png"),
                ("a.gd", 7, "uid://ghost"),
                ("a.gd", 8, "uid://deleted"),
                ("levels/c.tscn", 1, "uid://stale"),
                ("levels/c.tscn", 3, "gone.tres"),
                ("levels/c.tscn", 7, "res://gone.tscn"),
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
        // The scene factory: dropped from the dependencies, kept as a use.
        let player = script(
            "player.gd",
            None,
            vec![reference(
                Mechanism::Preload,
                Target::Path("res://player.tscn".to_string()),
            )],
        );
        let mut menu = script("menu.gd", None, Vec::new());
        menu.resource_paths = vec![resource_path("res://menu.tscn", 3)];
        let scenes = vec![
            scene(
                "main.tscn",
                "uid://main",
                // A script in a property makes no dependency, but Godot loads it.
                &[
                    (Mechanism::ResourceRef, None, "res://helper.gd"),
                    (Mechanism::Attaches, None, "res://menu.gd"),
                ],
            ),
            scene(
                "player.tscn",
                "uid://player",
                &[(Mechanism::Attaches, None, "res://player.gd")],
            ),
            scene("menu.tscn", "uid://menu", &[]),
            scene(
                "old.tscn",
                "uid://old",
                &[(Mechanism::Attaches, None, "res://old.gd")],
            ),
            scene("theme.tres", "uid://theme", &[]),
            scene("mat.tres", "uid://mat", &[]),
            scene("default_bus_layout.tres", "uid://bus", &[]),
        ];
        let settings = ProjectSettings {
            main_scene: Some(resource_path("uid://main", 4)),
            resource_paths: [
                "uid://main",
                "res://theme.tres",
                "res://icon.png",
                "res://default_bus_layout.tres",
            ]
            .map(str::to_string)
            .to_vec(),
            autoloads: vec![Autoload {
                name: "Auto".to_string(),
                path: "res://auto.gd".to_string(),
                singleton: true,
                span: Span::on_line(9),
            }],
            ..ProjectSettings::default()
        };
        let files = [
            "addons/x/plugin.gd",
            "auto.gd",
            "default_bus_layout.tres",
            "helper.gd",
            "main.tscn",
            "mat.tres",
            "menu.gd",
            "menu.tscn",
            "old.gd",
            "old.tscn",
            "player.gd",
            "player.tscn",
            "theme.tres",
        ]
        .map(str::to_string);
        let project = build(
            files.to_vec(),
            &OnDisk::with_existing(files),
            Facts {
                scripts: vec![player, menu],
                scenes,
                import_paths: vec!["res://mat.tres".to_string()],
                ..Facts::default()
            },
            &settings,
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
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

    /// A file-level declaration.
    fn declared(kind: DeclarationKind, name: &str) -> Declaration {
        Declaration {
            kind,
            name: name.to_string(),
            span: Span::on_line(1),
            public: true,
            class: None,
            literal: None,
        }
    }

    /// `reference` inside the inner class `class`.
    fn inside(class: &str, mechanism: Mechanism, target: Target) -> Reference {
        Reference {
            class: Some(class.to_string()),
            ..reference(mechanism, target)
        }
    }

    fn class(name: &str) -> Target {
        Target::Class(name.to_string())
    }

    fn value(name: &str) -> Target {
        Target::Value(name.to_string())
    }

    /// The targets `scripts` leave unresolved, in order.
    fn unresolved(scripts: Vec<ScriptFacts>) -> Vec<String> {
        unresolved_with(scripts, &BTreeSet::new())
    }

    /// The targets `scripts` leave unresolved with `extension-classes` listed.
    fn unresolved_with(
        scripts: Vec<ScriptFacts>,
        extension_classes: &BTreeSet<String>,
    ) -> Vec<String> {
        let files: Vec<String> = scripts.iter().map(|s| s.path.clone()).collect();
        let existing = OnDisk::with_existing(files.clone());
        let project = build(
            files,
            &existing,
            Facts {
                scripts,
                ..Facts::default()
            },
            &ProjectSettings::default(),
            extension_classes,
            GodotVersion::default(),
            BTreeSet::new(),
        );
        project
            .unresolved
            .iter()
            .map(|u| format!("{} {}", u.from, u.target.as_deref().unwrap_or("")))
            .collect()
    }

    #[test]
    fn build_resolves_a_type_that_a_project_ancestor_declares_at_any_depth() {
        use DeclarationKind::{Class, Const, Enum};
        use Mechanism::{ClassRef, Extends};
        let mut grand = script(
            "grand.gd",
            Some("Grand"),
            vec![reference(Extends, class("Node"))],
        );
        grand.declarations.extend([
            declared(Enum, "Mode"),
            declared(Class, "Part"),
            declared(Const, "Bullet"),
        ]);
        let parent = script(
            "parent.gd",
            Some("Parent"),
            vec![reference(Extends, class("Grand"))],
        );
        let refs = ["Mode", "Part", "Bullet", "ProcessMode", "Missing"]
            .map(|name| reference(ClassRef, class(name)));
        let mut child = script("child.gd", None, vec![reference(Extends, class("Parent"))]);
        child.references.extend(refs);
        assert_eq!(unresolved(vec![child, grand, parent]), ["child.gd Missing"]);
    }

    #[test]
    fn build_resolves_a_name_in_an_inner_class_through_its_own_extends() {
        use Mechanism::{ClassRef, Extends};
        let mut other = script("other.gd", Some("Other"), Vec::new());
        other
            .declarations
            .push(declared(DeclarationKind::Var, "hp"));
        let a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Node")),
                inside("In", Extends, class("Other")),
                inside("In", ClassRef, value("hp")),
                // RefCounted's, through Other.
                inside("In", ClassRef, value("reference")),
                reference(ClassRef, value("hp")),
            ],
        );
        assert_eq!(unresolved(vec![a, other]), ["a.gd hp"]);
    }

    #[test]
    fn build_resolves_values_through_engine_members_and_global_names() {
        use Mechanism::{ClassRef, Extends};
        let names = [
            "position",
            "queue_free",
            "NOTIFICATION_READY",
            "KEY_ESCAPE",
            "OK",
            "PI",
            "Input",
            "ghost",
        ];
        let mut node = script("node.gd", None, vec![reference(Extends, class("Node2D"))]);
        node.references
            .extend(names.map(|name| reference(ClassRef, value(name))));
        // No extends is RefCounted, which has no `position`.
        let names = ["reference", "position"];
        let bare = script(
            "bare.gd",
            None,
            names.map(|name| reference(ClassRef, value(name))).into(),
        );
        assert_eq!(
            unresolved(vec![bare, node]),
            ["bare.gd position", "node.gd ghost"]
        );
    }

    #[test]
    fn build_resolves_listed_extension_classes_and_stops_at_one_as_a_base() {
        use Mechanism::{ClassRef, Extends};
        let a = script(
            "a.gd",
            None,
            vec![
                reference(ClassRef, class("Video")),
                reference(ClassRef, value("Video")),
                reference(ClassRef, value("Videos")),
            ],
        );
        let x = script(
            "x.gd",
            Some("X"),
            vec![
                reference(Extends, class("Video")),
                reference(ClassRef, value("frame_count")),
            ],
        );
        let listed = BTreeSet::from(["Video".to_string()]);
        assert_eq!(unresolved_with(vec![a, x], &listed), ["a.gd Videos"]);
    }

    #[test]
    fn build_counts_nothing_that_a_broken_file_may_declare() {
        use Mechanism::{ClassRef, Extends};
        let broken = ParseError {
            line: 1,
            column: 1,
            message: "broken".to_string(),
        };
        let mut parent = script("parent.gd", Some("Parent"), Vec::new());
        parent.parse_error = Some(broken);
        let child = script(
            "child.gd",
            None,
            vec![
                reference(Extends, class("Parent")),
                reference(ClassRef, class("Mode")),
                reference(ClassRef, value("speed")),
            ],
        );
        let outside = script(
            "outside.gd",
            None,
            vec![
                reference(Extends, class("res://addons/base.gd")),
                reference(ClassRef, value("speed")),
            ],
        );
        assert_eq!(
            unresolved(vec![child, outside, parent]),
            ["outside.gd res://addons/base.gd"]
        );
    }

    #[test]
    fn build_follows_a_dotted_extends_into_the_inner_class_and_a_sibling() {
        use Mechanism::{ClassRef, Extends};
        let mut lib = script("lib.gd", Some("Lib"), Vec::new());
        lib.declarations
            .push(declared(DeclarationKind::Class, "Inner"));
        lib.declarations.push(declared(DeclarationKind::Var, "top"));
        lib.declarations.push(Declaration {
            class: Some("Inner".to_string()),
            ..declared(DeclarationKind::Var, "deep")
        });
        let mut a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Lib.Inner")),
                reference(ClassRef, value("deep")),
                reference(ClassRef, value("top")),
                // A sibling inner class, declared by the file.
                inside("B", Extends, class("Sib")),
                inside(
                    "C",
                    Extends,
                    Target::PathClass {
                        path: "lib.gd".to_string(),
                        class: "Inner".to_string(),
                    },
                ),
                inside("C", ClassRef, value("deep")),
                inside("C", ClassRef, value("missing")),
            ],
        );
        a.declarations.push(declared(DeclarationKind::Class, "Sib"));
        assert_eq!(unresolved(vec![a, lib]), ["a.gd missing", "a.gd top"]);
    }

    #[test]
    fn build_warns_on_a_class_name_or_uid_that_an_earlier_file_declares() {
        let user = script(
            "c.gd",
            None,
            vec![reference(
                Mechanism::ClassRef,
                Target::Class("Board".to_string()),
            )],
        );
        let scripts = [
            script("a.gd", Some("Board"), Vec::new()),
            script("b.gd", Some("Board"), Vec::new()),
            user,
        ];
        let scenes = [
            scene("x.tscn", "uid://x", &[]),
            scene("y.tscn", "uid://x", &[]),
        ];
        let files = ["a.gd", "b.gd", "c.gd", "x.tscn", "y.tscn"].map(str::to_string);
        let project = build(
            files.to_vec(),
            &OnDisk::with_existing(files),
            Facts {
                scripts: scripts.into(),
                scenes: scenes.into(),
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        );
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
