//! Resolves a script's node lookups against the composed tree of each scene
//! it runs in (SPEC.md §4.3).
use std::collections::BTreeMap;

mod composed;
mod signals;

use composed::Composer;
use rayon::prelude::*;
pub(super) use signals::{event_buses, signals};

use super::resolver::Resolver;
use super::{MovedScene, root_script};
use crate::model::{
    Confidence, Dependency, Mechanism, NodeAccess, NodeAccessKind, NodePathValue, Scene,
    SceneFacts, SceneNode, ScriptValue, is_imported,
};

/// What the rules read of each scene, by path, with only the `NodePath`
/// values of properties that the node's script exports. `moved` holds the
/// [`MovedScene`] of each scene, in the order of `scenes`.
pub(super) fn analyzed_scenes(
    scenes: &[SceneFacts],
    moved: Vec<MovedScene>,
    resolver: &Resolver<'_>,
) -> BTreeMap<String, Scene> {
    debug_assert_eq!(scenes.len(), moved.len(), "one moved entry per scene");
    let by_path = scenes_by_path(scenes);
    let analyzed = scenes.iter().zip(moved).map(|(scene, moved)| {
        let analyzed = Scene {
            text: moved.text,
            properties: moved.properties,
            ..analyzed_scene(scene, &by_path, resolver)
        };
        (scene.path.clone(), analyzed)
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

/// One `node-path` dependency per lookup of a script whose target node, in
/// the composed tree of a scene the script runs in, is a project file.
pub(super) fn node_path_dependencies(
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let by_path = scenes_by_path(scenes);
    let composer = Composer::new(&by_path, resolver);
    // Each scene's tree is dropped once read, as in `signals`.
    let found: Vec<_> = scenes
        .par_iter()
        .map(|scene| scene_dependencies(scene, &composer, resolver))
        .collect();
    found.concat()
}

/// The `node-path` dependencies of each project script that runs on a node
/// of `scene`'s composed tree, resolved from the node it runs on.
fn scene_dependencies<'f>(
    scene: &'f SceneFacts,
    composer: &Composer<'f>,
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let tree = composer.tree(scene);
    let mut found = Vec::new();
    for (at, node) in tree
        .nodes()
        .iter()
        .enumerate()
        .filter(|(_, node)| node.runs)
    {
        let Some(script) = &node.script else {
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
            let to = target.and_then(|target| tree.file_seen_from(at, target));
            found.extend(to.filter(|to| *to != script).map(|to| Dependency {
                from: script.clone(),
                span: access.span,
                to: to.to_string(),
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

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet, HashMap};

    use crate::engine::GodotVersion;
    use crate::model::{Facts, FileKind, Mechanism, OnDisk, ProjectSettings};

    /// The facts of the scene `text` at `path`, read as the newest version.
    fn scene(path: &str, text: &str) -> crate::model::SceneFacts {
        crate::scene::extract(path, text.as_bytes(), GodotVersion::default())
    }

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
            scene("level.tscn", LEVEL),
            scene(
                "player.tscn",
                "[gd_scene format=3]\n\n[node name=\"Player\" type=\"Node2D\"]\n",
            ),
        ];
        let project = super::super::build(
            files.to_vec(),
            &OnDisk::default(),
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
        let node_paths = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::NodePath);
        node_paths
            .map(|d| (d.from.clone(), d.span.line, d.to.clone()))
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
        let gun = "[gd_scene format=3]\n\n[node name=\"Gun\" type=\"Node2D\"]\n";
        let files = ["boss.tscn", "enemy.gd", "enemy.tscn", "gun.tscn"].map(String::from);
        let scripts = [crate::script::extract(
            "enemy.gd",
            b"extends Node2D\n\n\nfunc _ready() -> void:\n\t$Gun.show()\n",
        )];
        let scenes = [
            scene("boss.tscn", boss),
            scene("enemy.tscn", enemy),
            scene("gun.tscn", gun),
        ];
        let project = super::super::build(
            files.to_vec(),
            &OnDisk::default(),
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
        let scenes = [scene("enemy.tscn", enemy), scene("level.tscn", level)];
        let project = super::super::build(
            files.to_vec(),
            &OnDisk::default(),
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
        let kept: Vec<(&str, &str)> = project.scenes["level.tscn"]
            .node_paths
            .iter()
            .map(|value| (value.node.as_str(), value.property.as_str()))
            .collect();
        assert_eq!(kept, [(".", "target"), ("Enemy", "target")]);
    }

    /// The project of the scripts and scenes `files` lists by path and text.
    pub(super) fn project(files: &[(&str, &str)]) -> crate::model::Project {
        let paths: Vec<String> = files.iter().map(|(path, _)| path.to_string()).collect();
        let scripts: Vec<_> = files
            .iter()
            .filter(|(path, _)| FileKind::of(path) == Some(FileKind::Script))
            .map(|(path, text)| crate::script::extract(path, text.as_bytes()))
            .collect();
        let scenes: Vec<_> = files
            .iter()
            .filter(|(path, _)| FileKind::of(path) == Some(FileKind::Scene))
            .map(|(path, text)| scene(path, text))
            .collect();
        let mut paths = paths;
        paths.sort();
        super::super::build(
            paths,
            &OnDisk::default(),
            Facts {
                scripts,
                scenes,
                ..Facts::default()
            },
            &ProjectSettings::default(),
            &BTreeSet::new(),
            GodotVersion::default(),
            BTreeSet::new(),
        )
    }

    /// Each `node-path` dependency of `project` as `(from, line, to)`.
    fn node_path_edges(project: &crate::model::Project) -> Vec<(&str, usize, &str)> {
        let node_paths = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::NodePath);
        node_paths
            .map(|d| (d.from.as_str(), d.span.line, d.to.as_str()))
            .collect()
    }

    /// `player.tscn`: `Player` runs `player.gd`, with children `Gun` running
    /// `gun.gd` and `Body` running `body.gd`, and a unique `Sight` below `Body`.
    pub(super) const PLAYER: &str = r#"[gd_scene format=3]

[ext_resource type="Script" path="res://player.gd" id="1"]
[ext_resource type="Script" path="res://gun.gd" id="2"]
[ext_resource type="Script" path="res://body.gd" id="3"]

[node name="Player" type="Node2D"]
script = ExtResource("1")

[node name="Gun" type="Node2D" parent="."]
unique_name_in_owner = true
script = ExtResource("2")

[node name="Body" type="Node2D" parent="."]
script = ExtResource("3")

[node name="Sight" type="Node2D" parent="Body"]
unique_name_in_owner = true
"#;

    /// `level.tscn`: `Level` runs `level.gd`, instances `player.tscn` as the
    /// unique `Player`, and has a unique `Hud` running `hud.gd`.
    pub(super) const COMPOSED_LEVEL: &str = r#"[gd_scene format=3]

[ext_resource type="Script" path="res://level.gd" id="1"]
[ext_resource type="PackedScene" path="res://player.tscn" id="2"]
[ext_resource type="Script" path="res://hud.gd" id="3"]

[node name="Level" type="Node2D"]
script = ExtResource("1")

[node name="Player" parent="." instance=ExtResource("2")]
unique_name_in_owner = true

[node name="Hud" type="Control" parent="."]
unique_name_in_owner = true
script = ExtResource("3")
"#;

    /// `boss.tscn` inherits `player.tscn` and sets `boss.gd` as its root script.
    const BOSS: &str = r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://player.tscn" id="1"]
[ext_resource type="Script" path="res://boss.gd" id="2"]

[node name="Boss" instance=ExtResource("1")]
script = ExtResource("2")
"#;

    /// The level, player and boss scenes, with the scripts given by path and
    /// text, and empty scripts for the rest.
    pub(super) fn composed_project(scripts: &[(&str, &str)]) -> crate::model::Project {
        let empty = "extends Node2D\n";
        let paths = [
            "body.gd",
            "boss.gd",
            "gun.gd",
            "hud.gd",
            "level.gd",
            "player.gd",
        ];
        let mut files: Vec<(&str, &str)> = paths
            .into_iter()
            .map(|path| (path, empty))
            .filter(|(path, _)| !scripts.iter().any(|(given, _)| given == path))
            .collect();
        files.extend_from_slice(scripts);
        files.extend([
            ("boss.tscn", BOSS),
            ("level.tscn", COMPOSED_LEVEL),
            ("player.tscn", PLAYER),
        ]);
        project(&files)
    }

    /// A script's lookup body: `_ready()` running `lines`, from line 5.
    pub(super) fn ready(lines: &[&str]) -> String {
        let body = lines.join("\n\t");
        format!("extends Node2D\n\n\nfunc _ready() -> void:\n\t{body}\n")
    }

    #[test]
    fn build_resolves_a_lookup_into_an_instanced_subscene() {
        let level = ready(&["$Player/Gun.show()"]);
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "gun.gd")]);
    }

    #[test]
    fn build_resolves_a_subscene_script_in_the_scene_that_instances_it() {
        let player = ready(&["get_node(\"../Hud\").show()"]);
        let gun = ready(&["get_node(\"../../Hud\").show()"]);
        let project = composed_project(&[("gun.gd", &gun), ("player.gd", &player)]);
        assert_eq!(
            node_path_edges(&project),
            [("gun.gd", 5, "hud.gd"), ("player.gd", 5, "hud.gd")]
        );
    }

    #[test]
    fn build_resolves_a_root_script_override_against_the_base_nodes() {
        let boss = ready(&["$Body.show()"]);
        let project = composed_project(&[("boss.gd", &boss)]);
        assert_eq!(node_path_edges(&project), [("boss.gd", 5, "body.gd")]);
    }

    /// `..` from `Gun` in `level.tscn` reaches the `Player` instance root, which
    /// reads as `player.tscn` from outside but as `player.gd` from inside.
    #[test]
    fn build_reads_an_instance_root_from_inside_as_its_script() {
        let gun = ready(&["get_node(\"..\").show()"]);
        let level = ready(&["$Player.show()"]);
        let project = composed_project(&[("gun.gd", &gun), ("level.gd", &level)]);
        // In `boss.tscn`, the root that `..` reaches runs `boss.gd`.
        assert_eq!(
            node_path_edges(&project),
            [
                ("gun.gd", 5, "boss.gd"),
                ("gun.gd", 5, "player.gd"),
                ("level.gd", 5, "player.tscn")
            ]
        );
    }

    #[test]
    fn build_scopes_a_unique_name_to_its_owner() {
        let level = ready(&["%Gun.show()"]);
        let player = ready(&["%Gun.show()", "%Hud.show()"]);
        let gun = ready(&["%Hud.show()"]);
        let boss = ready(&["%Gun.show()"]);
        let project = composed_project(&[
            ("boss.gd", &boss),
            ("gun.gd", &gun),
            ("level.gd", &level),
            ("player.gd", &player),
        ]);
        // The `Player` instance root sees its own unique nodes, then its
        // owner's. `Gun` sees only the ones its owner, the instance, owns.
        assert_eq!(
            node_path_edges(&project),
            [
                ("boss.gd", 5, "gun.gd"),
                ("player.gd", 5, "gun.gd"),
                ("player.gd", 6, "hud.gd")
            ]
        );
    }

    #[test]
    fn build_resolves_a_unique_name_the_reached_node_owns() {
        let level = ready(&["$Player/%Gun.show()"]);
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "gun.gd")]);
    }

    /// `Player` owns no `Hud`, so the lookup falls back to its owner, `Level`.
    /// `Hud` owns nothing, and its owner owns no `Gun`.
    #[test]
    fn build_resolves_a_unique_name_the_reached_node_owner_owns() {
        let level = ready(&["$Player/%Hud.show()", "$Hud/%Gun.show()"]);
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "hud.gd")]);
    }

    #[test]
    fn build_resolves_chained_unique_names() {
        let level = ready(&["%Player/%Gun.show()"]);
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "gun.gd")]);
    }

    /// `Sight` sits below `Body`, so `..` climbs to `Body`, not to `Player`.
    #[test]
    fn build_climbs_from_where_a_unique_node_sits() {
        let level = ready(&["get_node(\"Player/%Sight/..\").show()"]);
        let project = composed_project(&[("level.gd", &level)]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "body.gd")]);
    }

    #[test]
    fn build_keeps_an_imported_model_a_leaf() {
        let level = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"Script\" path=\"res://level.gd\" id=\"1\"]\n\
                     [ext_resource type=\"PackedScene\" path=\"res://robot.glb\" id=\"2\"]\n\n\
                     [node name=\"Level\" type=\"Node3D\"]\nscript = ExtResource(\"1\")\n\n\
                     [node name=\"Model\" parent=\".\" instance=ExtResource(\"2\")]\n";
        let script = ready(&["$Model.show()", "$Model/Skeleton.show()"]);
        let project = project(&[
            ("level.gd", &script),
            ("level.tscn", level),
            ("robot.glb", ""),
        ]);
        assert_eq!(node_path_edges(&project), [("level.gd", 5, "robot.glb")]);
    }

    /// `X` and its child `Y` sit under `Missing`, which no scene writes.
    #[test]
    fn build_keeps_a_node_under_a_missing_parent_out_of_reach() {
        let level = "[gd_scene format=3]\n\n\
                     [ext_resource type=\"Script\" path=\"res://level.gd\" id=\"1\"]\n\
                     [ext_resource type=\"Script\" path=\"res://x.gd\" id=\"2\"]\n\
                     [ext_resource type=\"Script\" path=\"res://y.gd\" id=\"3\"]\n\n\
                     [node name=\"Level\" type=\"Node\"]\nscript = ExtResource(\"1\")\n\n\
                     [node name=\"X\" type=\"Node\" parent=\"Missing\"]\nscript = ExtResource(\"2\")\n\n\
                     [node name=\"Y\" type=\"Node\" parent=\"Missing/X\"]\nscript = ExtResource(\"3\")\n";
        let level_gd = ready(&["$Missing/X.show()", "$Missing.show()"]);
        let x = ready(&["$Y.show()", "get_node(\"..\").show()"]);
        let y = ready(&["get_node(\"..\").show()", "get_node(\"../..\").show()"]);
        let project = project(&[
            ("level.gd", &level_gd),
            ("level.tscn", level),
            ("x.gd", &x),
            ("y.gd", &y),
        ]);
        // From inside, `X` reaches its child and `Y` its parent, but nothing
        // climbs to or steps through `Missing`.
        assert_eq!(
            node_path_edges(&project),
            [("x.gd", 5, "y.gd"), ("y.gd", 5, "x.gd")]
        );
    }

    /// `a.tscn` instances itself and `b.tscn`, which instances `a.tscn`.
    #[test]
    fn build_stops_composing_a_scene_that_instances_itself() {
        let a = "[gd_scene format=3]\n\n\
                 [ext_resource type=\"Script\" path=\"res://a.gd\" id=\"1\"]\n\
                 [ext_resource type=\"PackedScene\" path=\"res://a.tscn\" id=\"2\"]\n\
                 [ext_resource type=\"PackedScene\" path=\"res://b.tscn\" id=\"3\"]\n\n\
                 [node name=\"A\" type=\"Node\"]\nscript = ExtResource(\"1\")\n\n\
                 [node name=\"Self\" parent=\".\" instance=ExtResource(\"2\")]\n\n\
                 [node name=\"B\" parent=\".\" instance=ExtResource(\"3\")]\n";
        let b = "[gd_scene format=3]\n\n\
                 [ext_resource type=\"PackedScene\" path=\"res://a.tscn\" id=\"1\"]\n\n\
                 [node name=\"B\" type=\"Node\"]\n\n\
                 [node name=\"A\" parent=\".\" instance=ExtResource(\"1\")]\n";
        let script = ready(&["$B.show()", "$B/A/Self.show()"]);
        let project = project(&[("a.gd", &script), ("a.tscn", a), ("b.tscn", b)]);
        // In `a.tscn`, `B/A` repeats `a.tscn` and stays a leaf without `Self`.
        assert_eq!(node_path_edges(&project), [("a.gd", 5, "b.tscn")]);
    }

    /// The composed tree of each of `scenes`, given by path and text, in
    /// order with one composer, in a project that holds `files`.
    fn compose_in_order(
        files: &[&str],
        scenes: &[(&str, &str)],
    ) -> Vec<super::composed::ComposedTree> {
        let scenes: Vec<_> = scenes
            .iter()
            .map(|(path, text)| scene(path, text))
            .collect();
        let (existing, hidden, extension_classes) =
            (BTreeSet::new(), BTreeSet::new(), BTreeSet::new());
        let resolver = super::Resolver {
            scripts: BTreeMap::new(),
            declared: HashMap::new(),
            constants: HashMap::new(),
            classes: BTreeMap::new(),
            autoloads: BTreeMap::new(),
            uids: BTreeMap::new(),
            asset_uids: BTreeSet::new(),
            files: files.iter().copied().collect(),
            existing: &existing,
            hidden: &hidden,
            extension_classes: &extension_classes,
            godot: GodotVersion::default(),
        };
        let by_path = super::scenes_by_path(&scenes);
        let composer = super::Composer::new(&by_path, &resolver);
        scenes.iter().map(|scene| composer.tree(scene)).collect()
    }

    /// The path of each node of `tree`.
    fn paths(tree: &super::composed::ComposedTree) -> Vec<String> {
        (0..tree.nodes().len()).map(|at| tree.path(at)).collect()
    }

    /// `a.tscn` and `b.tscn` instance each other, and `c.tscn` instances
    /// `b.tscn`. Composing `a.tscn` cuts the cycle at `b.tscn`'s instance of
    /// it, so `c.tscn` must not splice that `b.tscn` tree.
    #[test]
    fn compose_keeps_no_tree_that_cut_a_cycle() {
        let a = "[gd_scene format=3]\n\n\
                 [ext_resource type=\"PackedScene\" path=\"res://b.tscn\" id=\"1\"]\n\n\
                 [node name=\"A\" type=\"Node\"]\n\n\
                 [node name=\"B\" parent=\".\" instance=ExtResource(\"1\")]\n";
        let b = "[gd_scene format=3]\n\n\
                 [ext_resource type=\"PackedScene\" path=\"res://a.tscn\" id=\"1\"]\n\n\
                 [node name=\"B\" type=\"Node\"]\n\n\
                 [node name=\"A\" parent=\".\" instance=ExtResource(\"1\")]\n";
        let c = "[gd_scene format=3]\n\n\
                 [ext_resource type=\"PackedScene\" path=\"res://b.tscn\" id=\"1\"]\n\n\
                 [node name=\"C\" type=\"Node\"]\n\n\
                 [node name=\"B\" parent=\".\" instance=ExtResource(\"1\")]\n";
        let scenes = [("a.tscn", a), ("c.tscn", c), ("b.tscn", b)];
        let trees = compose_in_order(&["a.tscn", "b.tscn", "c.tscn"], &scenes);
        assert_eq!(paths(&trees[0]), ["", "B", "B/A"]);
        assert_eq!(paths(&trees[1]), ["", "B", "B/A", "B/A/B"]);
        assert_eq!(paths(&trees[2]), ["", "A", "A/B"]);
    }

    /// `crowd.tscn` instances `player.tscn` twice under `Left` and once
    /// under `Right`, and overrides the root script of the second copy.
    #[test]
    fn compose_runs_a_subscene_once_per_instancing_parent() {
        let crowd = r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://player.tscn" id="1"]
[ext_resource type="Script" path="res://boss.gd" id="2"]

[node name="Crowd" type="Node2D"]

[node name="Left" type="Node2D" parent="."]

[node name="One" parent="Left" instance=ExtResource("1")]

[node name="Two" parent="Left" instance=ExtResource("1")]
script = ExtResource("2")

[node name="Three" parent="Left" instance=ExtResource("1")]

[node name="Right" type="Node2D" parent="."]

[node name="Four" parent="Right" instance=ExtResource("1")]
"#;
        let files = [
            "body.gd",
            "boss.gd",
            "crowd.tscn",
            "gun.gd",
            "player.gd",
            "player.tscn",
        ];
        let trees = compose_in_order(&files, &[("crowd.tscn", crowd), ("player.tscn", PLAYER)]);
        let tree = &trees[0];
        let running: Vec<String> = (0..tree.nodes().len())
            .filter(|&at| tree.nodes()[at].runs && tree.nodes()[at].script.is_some())
            .map(|at| tree.path(at))
            .collect();
        assert_eq!(
            running,
            [
                "Left/One",
                "Left/One/Gun",
                "Left/One/Body",
                "Left/Two",
                "Right/Four",
                "Right/Four/Gun",
                "Right/Four/Body",
            ]
        );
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
