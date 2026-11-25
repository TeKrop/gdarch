//! Resolves a script's node lookups against the scenes that attach it
//! (SPEC.md §4.3).
use std::collections::BTreeMap;

use super::resolver::Resolver;
use super::root_script;
use crate::model::{
    Confidence, Dependency, Mechanism, NodeAccess, NodeAccessKind, NodePathValue, Scene,
    SceneFacts, SceneNode, ScriptValue, is_imported, walk, without_property,
};

/// What the rules read of each scene, by path, with only the `NodePath`
/// values of properties that the node's script exports.
pub(super) fn analyzed_scenes(
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<String, Scene> {
    let by_path = scenes_by_path(scenes);
    let analyzed = scenes.iter().map(|scene| {
        (
            scene.path.clone(),
            analyzed_scene(scene, &by_path, resolver),
        )
    });
    analyzed.collect()
}

/// What the rules read of `scene`: its facts, with only its exported
/// `NodePath` values, and every imported instance it names.
fn analyzed_scene(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Scene {
    let mut analyzed = Scene::from(scene);
    analyzed.node_paths = exported_node_paths(scene, scenes, resolver);
    let editable = scene.editable.iter().map(|editable| editable.path.as_str());
    let imported = editable.filter(|path| {
        let file = instanced_file(scene, path, scenes, resolver);
        file.is_some_and(|file| is_imported(&file))
    });
    for path in imported {
        if !analyzed.imported.iter().any(|known| known == path) {
            analyzed.imported.push(path.to_string());
        }
    }
    analyzed
}

/// The file, as its `ext_resource` writes it, that the node at `path` of
/// `scene` instances. When `scene` doesn't declare that instance, the walk
/// goes on in the scene that holds the node: the base of an inherited scene,
/// or the subscene of the deepest instance above the node.
fn instanced_file(
    scene: &SceneFacts,
    path: &str,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<String> {
    let (mut scene, mut path) = (scene, path.to_string());
    // More steps than scenes means the walk loops, which Godot rejects.
    for _ in 0..=scenes.len() {
        if let Some(file) = declared_instance(scene, &path) {
            return Some(file);
        }
        (scene, path) = holder(scene, &path, scenes, resolver)?;
    }
    None
}

/// The file that the node at `path`, declared in `scene` with `instance=`, instances.
fn declared_instance(scene: &SceneFacts, path: &str) -> Option<String> {
    let node = scene
        .nodes
        .iter()
        .find(|node| node.instance.is_some() && node.path() == path)?;
    let entry = scene.ext_resource(node.instance.as_ref()?)?;
    Some(entry.path.clone())
}

/// The project scene that holds the node at `path` of `scene`, and the
/// node's path in it: the subscene of the deepest instance above the node,
/// else the base scene that an inherited `scene` instances at its root.
fn holder<'s>(
    scene: &SceneFacts,
    path: &str,
    scenes: &BTreeMap<&str, &'s SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<(&'s SceneFacts, String)> {
    let instances = scene
        .nodes
        .iter()
        .skip(1)
        .filter(|node| node.instance.is_some());
    let above = instances
        .filter_map(|node| below(node, path).map(|rest| (node, rest)))
        .max_by_key(|(_, rest)| std::cmp::Reverse(rest.len()));
    let (node, rest) = match above {
        Some((node, rest)) => (node, rest),
        None => (scene.nodes.first()?, path),
    };
    let base = scenes.get(instanced(scene, node, resolver)?.as_str())?;
    Some((base, rest.to_string()))
}

/// The rest of `path` below `node`, or `None` when `path` doesn't sit
/// strictly below it.
fn below<'p>(node: &SceneNode, path: &'p str) -> Option<&'p str> {
    path.strip_prefix(&node.path())?.strip_prefix('/')
}

/// Each scene by its path.
fn scenes_by_path(scenes: &[SceneFacts]) -> BTreeMap<&str, &SceneFacts> {
    scenes
        .iter()
        .map(|scene| (scene.path.as_str(), scene))
        .collect()
}

/// The `NodePath` values of `scene` whose property the script on their node
/// declares with `@export`. Engine properties such as `skeleton` are left out.
fn exported_node_paths(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Vec<NodePathValue> {
    let exported = |value: &&NodePathValue| {
        let script = script_on(scene, &value.node, scenes, resolver);
        script.is_some_and(|script| resolver.exports(&script, &value.property))
    };
    scene.node_paths.iter().filter(exported).cloned().collect()
}

/// The project script that runs on the node at the path `node` of `scene`:
/// the root's, inherited or not, the one the node attaches, or the root
/// script of the scene the node instances.
fn script_on(
    scene: &SceneFacts,
    node: &str,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<String> {
    if node == "." {
        return root_script(scene, scenes, resolver);
    }
    let node = scene
        .nodes
        .iter()
        .find(|candidate| candidate.path() == node)?;
    attached(scene, node, resolver).or_else(|| instanced_root(scene, node, scenes, resolver))
}

/// The root script of the project scene that `node` of `scene` instances.
fn instanced_root(
    scene: &SceneFacts,
    node: &SceneNode,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<String> {
    let base = scenes.get(instanced(scene, node, resolver)?.as_str())?;
    root_script(base, scenes, resolver)
}

/// One `node-path` dependency per lookup of an attached script whose target
/// node, in a scene that attaches it, is a project file.
pub(super) fn node_path_dependencies(
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let by_path = scenes_by_path(scenes);
    let found = scenes
        .iter()
        .map(|scene| scene_dependencies(scene, &by_path, resolver));
    found.flatten().collect()
}

/// The `node-path` dependencies of each project script that runs on a node
/// of `scene`: the root's, inherited from a base scene or not, and each
/// script another node attaches.
// shortcut: the tree holds only the nodes `scene` writes, so a lookup of a
// node that an inherited scene gets from its base resolves to nothing. Merge
// the base's nodes into the tree if those lookups matter.
fn scene_dependencies(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let tree = Tree::new(scene);
    let root = root_script(scene, scenes, resolver);
    let attached = scene
        .nodes
        .iter()
        .skip(1)
        .map(|node| attached(scene, node, resolver));
    let mut found = Vec::new();
    for (at, script) in tree.paths.iter().zip(std::iter::once(root).chain(attached)) {
        let Some(script) = script else {
            continue;
        };
        let Some(facts) = resolver.scripts.get(script.as_str()) else {
            continue;
        };
        for access in facts
            .node_accesses
            .iter()
            .filter(|access| is_own_lookup(access))
        {
            let target = access.path.as_deref().and_then(|path| tree.find(at, path));
            let to = target.and_then(|index| file_at(scene, &scene.nodes[index], resolver));
            found.extend(to.filter(|to| *to != script).map(|to| Dependency {
                from: script.clone(),
                line: access.line,
                to,
                mechanism: Mechanism::NodePath,
                confidence: Confidence::Inferred,
            }));
        }
    }
    found
}

/// Whether `access` is a `$`, `%`, `get_node()` or `get_node_or_null()` on
/// the script's own node. `has_node()` only tests, and uses nothing.
fn is_own_lookup(access: &NodeAccess) -> bool {
    let kinds = [
        NodeAccessKind::Dollar,
        NodeAccessKind::Unique,
        NodeAccessKind::GetNode,
        NodeAccessKind::GetNodeOrNull,
    ];
    kinds.contains(&access.kind)
        && access
            .receiver
            .as_deref()
            .is_none_or(|receiver| receiver == "self")
}

/// The project script `node` attaches with `script = ExtResource(...)`.
fn attached(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    let Some(ScriptValue::Ext(id)) = &node.script else {
        return None;
    };
    resolver.resolve_ext(scene, id)
}

/// The project scene `node` instances with `instance=ExtResource(...)`.
fn instanced(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    resolver.resolve_ext(scene, node.instance.as_ref()?)
}

/// The project file at `node`: the script it attaches, else the scene it instances.
fn file_at(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    attached(scene, node, resolver).or_else(|| instanced(scene, node, resolver))
}

/// The nodes of one scene as paths from its root, in node order.
struct Tree<'s> {
    /// Each node's names below the root: empty for the root itself.
    paths: Vec<Vec<&'s str>>,
    nodes: &'s [SceneNode],
}

impl<'s> Tree<'s> {
    fn new(scene: &'s SceneFacts) -> Self {
        let paths = scene.nodes.iter().map(node_names).collect();
        Self {
            paths,
            nodes: &scene.nodes,
        }
    }

    /// The index of the node that the node path `path` names from the node
    /// at `from`. `None` for an absolute path, a path that climbs above the
    /// root, or a node this scene doesn't declare.
    // shortcut: a node inside an instanced subscene resolves to nothing, since
    // the walk reads one scene. Follow `instance=` if those lookups matter.
    fn find(&self, from: &[&'s str], path: &'s str) -> Option<usize> {
        let path = without_property(path);
        if path.starts_with('/') {
            return None;
        }
        let (mut at, rest) = self.start(from, path)?;
        walk(&mut at, rest)?;
        self.paths.iter().position(|path| *path == at)
    }

    /// Where the walk of `path` starts, and the rest of `path` to walk from
    /// there: the `%Name` node for a path that starts with one, else `from`.
    fn start(&self, from: &[&'s str], path: &'s str) -> Option<(Vec<&'s str>, &'s str)> {
        let Some(unique) = path.strip_prefix('%') else {
            return Some((from.to_vec(), path));
        };
        let (name, rest) = unique.split_once('/').unwrap_or((unique, ""));
        Some((self.paths[self.unique(name)?].clone(), rest))
    }

    /// The index of the node marked `unique_name_in_owner` with `name`.
    fn unique(&self, name: &str) -> Option<usize> {
        let mut nodes = self.nodes.iter();
        nodes.position(|node| node.unique_name && node.name == name)
    }
}

/// The names from the scene root down to `node`, as its `parent` and `name` give them.
fn node_names(node: &SceneNode) -> Vec<&str> {
    let Some(parent) = node.parent.as_deref() else {
        return Vec::new();
    };
    // A `..` in a broken file stays a name, which matches no node.
    let parents = parent
        .split('/')
        .filter(|name| !name.is_empty() && *name != ".");
    parents.chain([node.name.as_str()]).collect()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use crate::model::{FileKind, Mechanism, ProjectSettings};

    const LEVEL: &str = r#"[gd_scene format=3]

[ext_resource type="Script" path="res://level.gd" id="1"]
[ext_resource type="PackedScene" path="res://player.tscn" id="2"]
[ext_resource type="Script" path="res://hud.gd" id="3"]

[node name="Level" type="Node2D"]
script = ExtResource("1")

[node name="Player" parent="." instance=ExtResource("2")]

[node name="UI" type="CanvasLayer" parent="."]

[node name="Hud" type="Control" parent="UI"]
unique_name_in_owner = true
script = ExtResource("3")

[node name="Label" type="Label" parent="UI/Hud"]
"#;

    /// `level.gd` and `hud.gd`, the scripts `LEVEL` attaches, and `player.tscn`.
    fn node_path_targets(level_gd: &str, hud_gd: &str) -> Vec<(String, usize, String)> {
        let files = ["hud.gd", "level.gd", "level.tscn", "player.tscn"].map(String::from);
        let scripts = [
            crate::script::extract("level.gd", level_gd.as_bytes()),
            crate::script::extract("hud.gd", hud_gd.as_bytes()),
        ];
        let scenes = [
            crate::scene::extract("level.tscn", LEVEL.as_bytes()),
            crate::scene::extract(
                "player.tscn",
                b"[gd_scene format=3]\n\n[node name=\"Player\" type=\"Node2D\"]\n",
            ),
        ];
        let project = super::super::build(
            files.to_vec(),
            &BTreeSet::new(),
            &scripts,
            &scenes,
            &[],
            &ProjectSettings::default(),
            &BTreeSet::new(),
        );
        let node_paths = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::NodePath);
        node_paths
            .map(|d| (d.from.clone(), d.line, d.to.clone()))
            .collect()
    }

    #[test]
    fn build_resolves_lookups_from_the_node_the_script_is_attached_to() {
        let level = "extends Node2D\n\n\nfunc _ready() -> void:\n\
                     \t$Player.show()\n\
                     \tget_node(\"UI/Hud\").show()\n\
                     \t%Hud.show()\n\
                     \t$UI.show()\n\
                     \t$Missing.show()\n\
                     \t$Player/Sprite.show()\n\
                     \t$Hud.get_node(\"Player\").show()\n\
                     \thas_node(\"Player\")\n";
        let hud = "extends Control\n\n\nfunc _ready() -> void:\n\
                   \tget_node(\"../../Player\").show()\n\
                   \tget_node(\"../..\").show()\n\
                   \t$Label.show()\n\
                   \tget_node(\"../../..\").show()\n\
                   \tget_node(\"/root/Level/Player\").show()\n\
                   \tget_node(\"../../Player:position\").show()\n";
        let found = node_path_targets(level, hud);
        let found: Vec<(&str, usize, &str)> = found
            .iter()
            .map(|(from, line, to)| (from.as_str(), *line, to.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("hud.gd", 5, "player.tscn"),
                // Two levels up from `UI/Hud` is `Level`, whose script is `level.gd`.
                ("hud.gd", 6, "level.gd"),
                ("hud.gd", 10, "player.tscn"),
                // `$UI` has no file, `$Missing` no node, and `$Player/Sprite` sits
                // inside the subscene. A receiver and `has_node()` count for nothing.
                ("level.gd", 5, "player.tscn"),
                ("level.gd", 6, "hud.gd"),
                ("level.gd", 7, "hud.gd"),
            ]
        );
    }

    #[test]
    fn build_resolves_the_lookups_of_a_root_script_an_inherited_scene_runs() {
        let enemy = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"Script\" path=\"res://enemy.gd\" id=\"1\"]\n\n\
                     [node name=\"Enemy\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n";
        let boss = "[gd_scene format=3]\n\n\
                    [ext_resource type=\"PackedScene\" path=\"res://enemy.tscn\" id=\"1\"]\n\
                    [ext_resource type=\"PackedScene\" path=\"res://gun.tscn\" id=\"2\"]\n\n\
                    [node name=\"Boss\" instance=ExtResource(\"1\")]\n\n\
                    [node name=\"Gun\" parent=\".\" instance=ExtResource(\"2\")]\n";
        let files = ["boss.tscn", "enemy.gd", "enemy.tscn", "gun.tscn"].map(String::from);
        let scripts = [crate::script::extract(
            "enemy.gd",
            b"extends Node2D\n\n\nfunc _ready() -> void:\n\t$Gun.show()\n",
        )];
        let scenes = [
            crate::scene::extract("boss.tscn", boss.as_bytes()),
            crate::scene::extract("enemy.tscn", enemy.as_bytes()),
            crate::scene::extract(
                "gun.tscn",
                b"[gd_scene format=3]\n\n[node name=\"Gun\" type=\"Node2D\"]\n",
            ),
        ];
        let project = super::super::build(
            files.to_vec(),
            &BTreeSet::new(),
            &scripts,
            &scenes,
            &[],
            &ProjectSettings::default(),
            &BTreeSet::new(),
        );
        let found: Vec<(&str, &str)> = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::NodePath)
            .map(|d| (d.from.as_str(), d.to.as_str()))
            .collect();
        assert_eq!(found, [("enemy.gd", "gun.tscn")]);
    }

    #[test]
    fn build_keeps_the_node_paths_of_exported_properties_only() {
        let level = r#"[gd_scene format=3]

[ext_resource type="Script" path="res://boss.gd" id="1"]
[ext_resource type="PackedScene" path="res://enemy.tscn" id="2"]

[node name="Level" type="Node2D"]
script = ExtResource("1")
target = NodePath("Enemy")
skeleton = NodePath("..")

[node name="Enemy" parent="." instance=ExtResource("2")]
target = NodePath("..")
"#;
        let enemy = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"Script\" path=\"res://enemy.gd\" id=\"1\"]\n\n\
                     [node name=\"Enemy\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n";
        let files = ["boss.gd", "enemy.gd", "enemy.tscn", "level.tscn"].map(String::from);
        let scripts = [
            // `boss.gd` gets `target` from the script it extends.
            crate::script::extract("boss.gd", b"extends \"res://enemy.gd\"\n"),
            crate::script::extract("enemy.gd", b"extends Node2D\n\n@export var target: Node\n"),
        ];
        let scenes = [
            crate::scene::extract("enemy.tscn", enemy.as_bytes()),
            crate::scene::extract("level.tscn", level.as_bytes()),
        ];
        let project = super::super::build(
            files.to_vec(),
            &BTreeSet::new(),
            &scripts,
            &scenes,
            &[],
            &ProjectSettings::default(),
            &BTreeSet::new(),
        );
        let kept: Vec<(&str, &str)> = project.scenes["level.tscn"]
            .node_paths
            .iter()
            .map(|value| (value.node.as_str(), value.property.as_str()))
            .collect();
        assert_eq!(kept, [(".", "target"), ("Enemy", "target")]);
    }

    /// The project of the scripts and scenes `files` lists by path and text.
    fn project(files: &[(&str, &str)]) -> crate::model::Project {
        let paths: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
        let scripts: Vec<_> = files
            .iter()
            .filter(|(path, _)| FileKind::of(path) == Some(FileKind::Script))
            .map(|(path, text)| crate::script::extract(path, text.as_bytes()))
            .collect();
        let scenes: Vec<_> = files
            .iter()
            .filter(|(path, _)| FileKind::of(path) == Some(FileKind::Scene))
            .map(|(path, text)| crate::scene::extract(path, text.as_bytes()))
            .collect();
        let mut paths = paths;
        paths.sort();
        super::super::build(
            paths,
            &BTreeSet::new(),
            &scripts,
            &scenes,
            &[],
            &ProjectSettings::default(),
            &BTreeSet::new(),
        )
    }

    #[test]
    fn build_counts_an_export_of_the_inner_class_a_script_extends() {
        let level = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"Script\" path=\"res://boss.gd\" id=\"1\"]\n\n\
                     [node name=\"Level\" type=\"Node2D\"]\nscript = ExtResource(\"1\")\n\
                     target = NodePath(\"..\")\n";
        let project = project(&[
            (
                "base.gd",
                "extends Node\n\n\nclass Inner extends Node2D:\n\t@export var target: Node\n",
            ),
            ("boss.gd", "extends \"res://base.gd\".Inner\n"),
            ("level.tscn", level),
        ]);
        let kept = &project.scenes["level.tscn"].node_paths;
        assert_eq!(kept.len(), 1, "{kept:?}");
    }

    /// `model.tscn` instances `robot.glb` at `Model`, and two scenes reach it
    /// with `[editable]` alone: by inheriting `model.tscn`, and through an
    /// instance of it.
    #[test]
    fn build_finds_an_imported_instance_through_a_base_or_a_subscene() {
        let model = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"PackedScene\" path=\"res://robot.glb\" id=\"1\"]\n\n\
                     [node name=\"Enemy\" type=\"Node3D\"]\n\n\
                     [node name=\"Model\" parent=\".\" instance=ExtResource(\"1\")]\n";
        let boss = "[gd_scene format=3]\n\n\
                    [ext_resource type=\"PackedScene\" path=\"res://model.tscn\" id=\"1\"]\n\n\
                    [node name=\"Boss\" instance=ExtResource(\"1\")]\n\n\
                    [editable path=\"Model\"]\n";
        let level = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"PackedScene\" path=\"res://model.tscn\" id=\"1\"]\n\n\
                     [node name=\"Level\" type=\"Node3D\"]\n\n\
                     [node name=\"Enemy\" parent=\".\" instance=ExtResource(\"1\")]\n\n\
                     [editable path=\"Enemy\"]\n[editable path=\"Enemy/Model\"]\n";
        let project = project(&[
            ("boss.tscn", boss),
            ("level.tscn", level),
            ("model.tscn", model),
        ]);
        assert_eq!(project.scenes["boss.tscn"].imported, ["Model"]);
        assert_eq!(project.scenes["level.tscn"].imported, ["Enemy/Model"]);
        assert_eq!(project.scenes["model.tscn"].imported, ["Model"]);
    }
}
