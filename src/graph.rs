//! Resolves references across files into dependencies, and finds tangles.
use std::collections::{BTreeMap, BTreeSet};

use crate::model::{
    Confidence, DeclarationKind, Dependency, FileKind, Mechanism, Project, ProjectSettings,
    Reference, SceneFacts, ScriptFacts, ScriptValue, Target, UidFile,
};

/// The analyzed project from every project file, the facts of its scripts,
/// scenes and resources, its `.uid` files and `project.godot`.
pub(crate) fn build(
    files: Vec<String>,
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    uid_files: &[UidFile],
    settings: &ProjectSettings,
) -> Project {
    let project_files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let resolver = Resolver {
        classes: class_paths(scripts),
        autoloads: autoload_paths(settings),
        uids: uid_paths(scenes, uid_files, &project_files),
        files: project_files,
    };
    let mut dependencies = dependencies(scripts, scenes, &resolver);
    // The scene factory drop: a script may use the scene whose root it attaches to.
    let roots = root_scripts(scenes, &resolver);
    dependencies.retain(|d| roots.get(d.to.as_str()) != Some(&d.from));
    dependencies.sort();
    let tangles = tangles(&files, &dependencies);
    Project {
        files,
        dependencies,
        tangles,
    }
}

/// The dependencies the references of every script and scene resolve to, in
/// reference order. Skips unresolved references, self-references, and
/// resource-refs to anything but a scene or resource.
fn dependencies(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let script_references = scripts.iter().map(|s| (&s.path, &s.references));
    let scene_references = scenes.iter().map(|s| (&s.path, &s.references));
    let references = script_references
        .chain(scene_references)
        .flat_map(|(from, references)| references.iter().map(move |reference| (from, reference)));
    let mut dependencies = Vec::new();
    for (from, reference) in references {
        let resolved = resolver
            .resolve(from, reference)
            .filter(|(to, _)| to != from);
        let Some((to, mechanism)) = resolved else {
            continue;
        };
        // A resource-ref to anything but a scene or resource makes no dependency.
        if reference.mechanism == Mechanism::ResourceRef
            && FileKind::of(&to) != Some(FileKind::Scene)
        {
            continue;
        }
        dependencies.push(Dependency {
            from: from.clone(),
            line: reference.line,
            to,
            mechanism,
            confidence: Confidence::Certain,
        });
    }
    dependencies
}

/// The path of the script that declares each `class_name`.
fn class_paths(scripts: &[ScriptFacts]) -> BTreeMap<&str, &str> {
    // Godot rejects a duplicate class_name, so the first in path order wins.
    // shortcut: a duplicate is silent, until #48 warns with both paths.
    let class_names = scripts.iter().flat_map(|script| {
        script
            .declarations
            .iter()
            .filter(|declaration| declaration.kind == DeclarationKind::ClassName)
            .map(|declaration| (declaration.name.as_str(), script.path.as_str()))
    });
    let mut classes: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, path) in class_names {
        classes.entry(name).or_insert(path);
    }
    classes
}

/// The path of the file each `uid://` names: a scene's or resource's header,
/// or a `.uid` file next to a project file. The first in path order wins.
fn uid_paths<'f>(
    scenes: &'f [SceneFacts],
    uid_files: &'f [UidFile],
    files: &BTreeSet<&str>,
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
    // shortcut: a duplicate uid is silent, until #48 warns with both paths.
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
        let entry = scene.ext_resource(id)?;
        let target = resolver.resolve_resource(&scene.path, entry.uid.as_deref(), &entry.path)?;
        if root.script.is_some() {
            return Some(target);
        }
        scene = scenes.get(target.as_str())?;
    }
    None
}

/// The tables a reference resolves through.
struct Resolver<'f> {
    classes: BTreeMap<&'f str, &'f str>,
    autoloads: BTreeMap<&'f str, &'f str>,
    uids: BTreeMap<&'f str, &'f str>,
    files: BTreeSet<&'f str>,
}

impl Resolver<'_> {
    /// The project file that `reference` in the file `from` points to, and
    /// the mechanism of the dependency it makes.
    fn resolve(&self, from: &str, reference: &Reference) -> Option<(String, Mechanism)> {
        // shortcut: names and paths that resolve to no project file are
        // dropped, until #48 counts them as unresolved.
        let with_mechanism = |path| (path, reference.mechanism);
        // Godot resolves a relative preload() against the script's folder,
        // and a relative load() against res://.
        let base = if reference.mechanism == Mechanism::Load {
            ""
        } else {
            from
        };
        match &reference.target {
            Target::Class(name) => self.resolve_class(name, reference.mechanism),
            Target::Path(path) => self.resolve_path(base, path).map(with_mechanism),
            Target::Resource { uid, path } => self
                .resolve_resource(from, uid.as_deref(), path)
                .map(with_mechanism),
        }
    }

    /// A name through the class table, else through the autoload table,
    /// which makes an `autoload` dependency. Godot rejects a `class_name`
    /// that hides an autoload, so the table order changes nothing, and
    /// `extends` can't name an autoload.
    fn resolve_class(&self, name: &str, mechanism: Mechanism) -> Option<(String, Mechanism)> {
        if let Some(path) = self.classes.get(name) {
            return Some(((*path).to_string(), mechanism));
        }
        if mechanism == Mechanism::Extends {
            return None;
        }
        let path = self.autoloads.get(name)?;
        Some((self.resolve_path("", path)?, Mechanism::Autoload))
    }

    /// An `ext_resource`: by `uid` when the table holds it, else by `path`,
    /// relative to the file's folder as `ResourceLoaderText` reads it. A
    /// known uid wins even over a valid path, as it does in Godot.
    fn resolve_resource(&self, from: &str, uid: Option<&str>, path: &str) -> Option<String> {
        match uid.and_then(|uid| self.uids.get(uid)) {
            Some(found) => Some((*found).to_string()),
            None => self.resolve_path(from, path),
        }
    }

    /// A `uid://` path through the uid table, or any other path through
    /// `relative_path`. `None` unless it names a project file.
    fn resolve_path(&self, from: &str, path: &str) -> Option<String> {
        let resolved = if path.starts_with("uid://") {
            self.uids.get(path).map(|path| (*path).to_string())
        } else {
            relative_path(from, path)
        };
        resolved.filter(|path| self.files.contains(path.as_str()))
    }
}

/// A path as a file writes it, as a project-relative path. `None` when a
/// `..` climbs above the project root.
fn relative_path(from: &str, path: &str) -> Option<String> {
    let joined = match path.strip_prefix("res://") {
        Some(rest) => rest.to_string(),
        None => match from.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{path}"),
            None => path.to_string(),
        },
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Tarjan's algorithm over the files: each set of two or more files that all
/// reach each other, sorted.
fn tangles(files: &[String], dependencies: &[Dependency]) -> Vec<Vec<String>> {
    let index: BTreeMap<&str, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.as_str(), i))
        .collect();
    let mut successors = vec![BTreeSet::new(); files.len()];
    for dependency in dependencies {
        if let (Some(&from), Some(&to)) = (
            index.get(dependency.from.as_str()),
            index.get(dependency.to.as_str()),
        ) {
            successors[from].insert(to);
        }
    }
    let successors: Vec<Vec<usize>> = successors
        .into_iter()
        .map(|s| s.into_iter().collect())
        .collect();
    let mut tangles: Vec<Vec<String>> = components(&successors)
        .into_iter()
        .filter(|component| component.len() > 1)
        .map(|component| {
            let mut members: Vec<String> =
                component.into_iter().map(|i| files[i].clone()).collect();
            members.sort();
            members
        })
        .collect();
    tangles.sort();
    tangles
}

/// The strongly connected components of a graph given as successor lists.
/// Iterative, so a long chain of files can't overflow the stack.
fn components(successors: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut tarjan = Tarjan {
        successors,
        order: vec![usize::MAX; successors.len()],
        low: vec![0; successors.len()],
        on_stack: vec![false; successors.len()],
        stack: Vec::new(),
        next: 0,
        found: Vec::new(),
    };
    for start in 0..successors.len() {
        if tarjan.order[start] == usize::MAX {
            tarjan.visit(start);
        }
    }
    tarjan.found
}

/// The state of one run of Tarjan's algorithm. `order` is `usize::MAX` for a
/// vertex not visited yet.
struct Tarjan<'g> {
    successors: &'g [Vec<usize>],
    order: Vec<usize>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    stack: Vec<usize>,
    next: usize,
    found: Vec<Vec<usize>>,
}

impl Tarjan<'_> {
    /// Every vertex `start` reaches that no earlier call visited.
    fn visit(&mut self, start: usize) {
        // Each frame is a vertex and how many of its successors it has visited.
        let mut frames = vec![(start, 0)];
        self.enter(start);
        while self.step(&mut frames) {}
    }

    /// Moves the vertex on top of `frames` on to its next successor: enters
    /// it if it is new, or leaves the vertex once none is left. `false` once
    /// `frames` is empty.
    fn step(&mut self, frames: &mut Vec<(usize, usize)>) -> bool {
        let Some((vertex, visited)) = frames.last_mut() else {
            return false;
        };
        let vertex = *vertex;
        let Some(&successor) = self.successors[vertex].get(*visited) else {
            frames.pop();
            self.leave(vertex, frames.last().map(|&(parent, _)| parent));
            return true;
        };
        *visited += 1;
        if self.order[successor] == usize::MAX {
            self.enter(successor);
            frames.push((successor, 0));
        } else if self.on_stack[successor] {
            self.low[vertex] = self.low[vertex].min(self.order[successor]);
        }
        true
    }

    fn enter(&mut self, vertex: usize) {
        self.order[vertex] = self.next;
        self.low[vertex] = self.next;
        self.next += 1;
        self.stack.push(vertex);
        self.on_stack[vertex] = true;
    }

    /// Finishes `vertex` once all its successors are visited: hands its low
    /// link to `parent`, and pops its component if `vertex` is the root.
    fn leave(&mut self, vertex: usize, parent: Option<usize>) {
        if let Some(parent) = parent {
            self.low[parent] = self.low[parent].min(self.low[vertex]);
        }
        if self.low[vertex] == self.order[vertex] {
            self.pop_component(vertex);
        }
    }

    /// Pops the component whose first visited vertex is `root`.
    fn pop_component(&mut self, root: usize) {
        let at = self.stack.iter().rposition(|&member| member == root);
        debug_assert!(at.is_some(), "component root {root} is not on the stack");
        let component = self.stack.split_off(at.unwrap_or(0));
        for &member in &component {
            self.on_stack[member] = false;
        }
        self.found.push(component);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Autoload, ExtResource, SceneNode};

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
            line: 1,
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
                line,
            });
            let target = Target::Resource {
                uid,
                path: path.to_string(),
            };
            references.push(Reference {
                mechanism,
                target,
                line,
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
            declarations: Vec::new(),
            references: [
                // The scene factory idiom: dropped.
                (Preload, "res://enemy.tscn"),
                (Load, "uid://level"),
            ]
            .into_iter()
            .map(|(mechanism, path)| Reference {
                mechanism,
                target: Target::Path(path.to_string()),
                line: 1,
            })
            .collect(),
        };
        let uid_files = [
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
            &[script],
            &scenes,
            &uid_files,
            &ProjectSettings::default(),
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
        assert_eq!(project.tangles, [["enemy.gd", "enemy.tscn", "level.tscn"]]);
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
            declarations: Vec::new(),
            references: ["res://boss.tscn", "res://cleared.tscn", "res://loop.tscn"]
                .into_iter()
                .map(|path| Reference {
                    mechanism: Preload,
                    target: Target::Path(path.to_string()),
                    line: 1,
                })
                .collect(),
        };
        let project = build(
            files.map(str::to_string).to_vec(),
            &[script],
            &[base, boss, cleared, looped],
            &[],
            &ProjectSettings::default(),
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
        assert_eq!(project.tangles, [["base.tscn", "cleared.tscn", "enemy.gd"]]);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_singleton_autoload_names_to_their_file() {
        let files = ["events.gd", "hud.gd", "music.tscn", "save.gd"];
        let script = ScriptFacts {
            path: "hud.gd".to_string(),
            declarations: Vec::new(),
            references: [
                (Mechanism::ClassRef, "Events"),
                // No `*`: no global name, so `Save` stays unresolved.
                (Mechanism::ClassRef, "Save"),
                // A scene autoload by uid, as Godot 4.4+ may write it.
                (Mechanism::ClassRef, "Music"),
                // Godot can't extend an autoload by name.
                (Mechanism::Extends, "Events"),
            ]
            .into_iter()
            .map(|(mechanism, name)| Reference {
                mechanism,
                target: Target::Class(name.to_string()),
                line: 1,
            })
            .collect(),
        };
        let autoload = |name: &str, path: &str, singleton| Autoload {
            name: name.to_string(),
            path: path.to_string(),
            singleton,
            line: 1,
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
            &[script],
            &[music],
            &[],
            &settings,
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

    #[test]
    fn components_finds_each_cycle_and_leaves_the_rest_alone() {
        // 0 <-> 1, 2 -> 3 -> 4 -> 2, 4 -> 5, and 5 alone.
        let successors = vec![vec![1], vec![0], vec![3], vec![4], vec![2, 5], vec![]];
        let mut found: Vec<Vec<usize>> = components(&successors)
            .into_iter()
            .map(|mut c| {
                c.sort_unstable();
                c
            })
            .collect();
        found.sort();
        assert_eq!(found, vec![vec![0, 1], vec![2, 3, 4], vec![5]]);
    }

    #[test]
    fn relative_path_reads_res_and_relative_paths() {
        assert_eq!(
            relative_path("a/b.gd", "res://c/d.gd").as_deref(),
            Some("c/d.gd")
        );
        assert_eq!(relative_path("a/b.gd", "d.gd").as_deref(), Some("a/d.gd"));
        assert_eq!(relative_path("a/b.gd", "../d.gd").as_deref(), Some("d.gd"));
        assert_eq!(relative_path("b.gd", "../d.gd"), None);
    }
}
