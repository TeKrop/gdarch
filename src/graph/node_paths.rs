//! Resolves a script's node lookups against the composed tree of each scene
//! it runs in (SPEC.md §4.3).
use std::collections::{BTreeMap, BTreeSet, HashMap};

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

/// One `node-path` dependency per lookup of a script whose target node, in
/// the composed tree of a scene the script runs in, is a project file.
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
/// of `scene`'s composed tree, resolved from the node it runs on.
fn scene_dependencies(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Vec<Dependency> {
    let tree = compose(scene, scenes, resolver, &mut Vec::new());
    let mut found = Vec::new();
    for (at, node) in tree.nodes.iter().enumerate().filter(|(_, node)| node.runs) {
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
                line: access.line,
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

/// The project file at `node`: the script it attaches, else the scene it instances.
fn file_at(scene: &SceneFacts, node: &SceneNode, resolver: &Resolver<'_>) -> Option<String> {
    attached(scene, node, resolver).or_else(|| instanced(scene, node, resolver))
}

/// One node of a composed tree.
#[derive(Debug)]
struct ComposedNode {
    /// The names from the composed root down to the node, empty for the root.
    names: Vec<String>,
    /// The file a lookup from outside the node reaches. It is the script that
    /// the outermost scene writing the node attaches, else the scene it
    /// instances.
    file: Option<String>,
    /// The project script that runs on the node.
    script: Option<String>,
    /// Whether the node is marked `unique_name_in_owner`.
    unique: bool,
    /// The index of the scene or instance root that owns the node. The root
    /// of the tree owns itself.
    owner: usize,
    /// Whether gdarch resolves the node's script here. False in a second
    /// instance of a subscene under the same parent, where it would find the
    /// same files.
    runs: bool,
}

impl ComposedNode {
    /// Applies what `scene` writes in `written` for this node, which the
    /// tree already holds from a base or subscene.
    fn merge(&mut self, scene: &SceneFacts, written: &SceneNode, resolver: &Resolver<'_>) {
        // `script = null` clears the script, and the file with it.
        let kept = self.file.take().filter(|_| written.script.is_none());
        self.file = file_at(scene, written, resolver).or(kept);
        if written.script.is_some() {
            self.script = attached(scene, written, resolver);
            self.runs = true;
        }
        self.unique |= written.unique_name;
    }

    /// Whether the node is the unique node `name` that `owner` owns.
    fn is_unique(&self, owner: usize, name: &str) -> bool {
        self.unique && self.owner == owner && self.names.last().is_some_and(|last| last == name)
    }
}

/// A scene's composed tree, as Godot builds it at run time: the nodes the
/// scene writes, its base's nodes under its root, and each instanced project
/// scene's composed tree at the instance.
#[derive(Debug)]
struct ComposedTree {
    /// Root first.
    nodes: Vec<ComposedNode>,
    /// Each node's index by its [`key`].
    index: HashMap<String, usize>,
}

impl ComposedTree {
    /// A tree with only an empty root.
    fn root() -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            index: HashMap::new(),
        };
        tree.push(ComposedNode {
            names: Vec::new(),
            file: None,
            script: None,
            unique: false,
            owner: 0,
            runs: true,
        });
        tree
    }

    /// Adds `node` and returns its index.
    fn push(&mut self, node: ComposedNode) -> usize {
        let at = self.nodes.len();
        self.index.insert(key(&node.names), at);
        self.nodes.push(node);
        at
    }

    /// Applies `written`, a node `scene` writes, to the tree. Merges it into
    /// the node a base or subscene put at its path and returns `None`, else
    /// adds it, owned by the root, and returns its index.
    fn add_or_merge(
        &mut self,
        scene: &SceneFacts,
        written: &SceneNode,
        resolver: &Resolver<'_>,
    ) -> Option<usize> {
        let names: Vec<String> = node_names(written).into_iter().map(String::from).collect();
        if let Some(&at) = self.index.get(&key(&names)) {
            self.nodes[at].merge(scene, written, resolver);
            return None;
        }
        Some(self.push(ComposedNode {
            names,
            file: file_at(scene, written, resolver),
            script: attached(scene, written, resolver),
            unique: written.unique_name,
            owner: 0,
            runs: true,
        }))
    }

    /// The [`key`] of the parent of the node at `at`.
    fn parent(&self, at: usize) -> String {
        let names = &self.nodes[at].names;
        key(&names[..names.len().saturating_sub(1)])
    }

    /// Puts the nodes of `inner` below the instance root at `at`, owned by
    /// it. The root runs `inner`'s root script unless `written`, the node
    /// that instances `inner`, sets its own.
    fn splice(&mut self, at: usize, inner: Self, written: &SceneNode) {
        let mut inner = inner.nodes.into_iter();
        let Some(root) = inner.next() else {
            return;
        };
        if written.script.is_none() {
            self.nodes[at].script = root.script;
        }
        // `owner` below shifts by `at`, so the subscene goes right after its root.
        debug_assert_eq!(at + 1, self.nodes.len(), "splice right after the instance");
        let prefix = self.nodes[at].names.clone();
        for node in inner {
            let names = prefix.iter().cloned().chain(node.names).collect();
            self.push(ComposedNode {
                names,
                owner: at + node.owner,
                ..node
            });
        }
    }

    /// Keeps the instance at `at` and the nodes spliced below it as targets,
    /// but stops their scripts from running, since an instance of the same
    /// subscene came before under the same parent. A script that `written`
    /// sets on the instance root still runs.
    fn silence_copy(&mut self, at: usize, written: &SceneNode) {
        for node in &mut self.nodes[at..] {
            node.runs = false;
        }
        self.nodes[at].runs = written.script.is_some();
    }

    /// The index of the node that the node path `path` names from the node
    /// at `from`. `None` for an absolute path, a path that climbs above the
    /// root, or a node the tree doesn't hold.
    fn find(&self, from: usize, path: &str) -> Option<usize> {
        let path = without_property(path);
        if path.starts_with('/') {
            return None;
        }
        let (start, rest) = self.start(from, path)?;
        let mut at: Vec<&str> = self.nodes[start].names.iter().map(String::as_str).collect();
        walk(&mut at, rest)?;
        self.index.get(&key(&at)).copied()
    }

    /// Where the walk of `path` from the node at `from` starts, and the rest
    /// of `path` to walk from there. It starts at the `%Name` node for a path
    /// that starts with one, else at `from`.
    fn start<'p>(&self, from: usize, path: &'p str) -> Option<(usize, &'p str)> {
        let Some(unique) = path.strip_prefix('%') else {
            return Some((from, path));
        };
        let (name, rest) = unique.split_once('/').unwrap_or((unique, ""));
        Some((self.unique(from, name)?, rest))
    }

    /// The index of the node marked `unique_name_in_owner` with `name` that
    /// a lookup from `from` sees, as Godot finds it: one that `from` owns,
    /// which only a scene or instance root does, else one its owner owns.
    fn unique(&self, from: usize, name: &str) -> Option<usize> {
        let owners = [from, self.nodes[from].owner];
        owners
            .into_iter()
            .find_map(|owner| self.owned_unique(owner, name))
    }

    /// The index of the unique node `name` that `owner` owns.
    fn owned_unique(&self, owner: usize, name: &str) -> Option<usize> {
        let mut nodes = self.nodes.iter();
        nodes.position(|node| node.is_unique(owner, name))
    }

    /// The project file at `target` for a lookup from `from`. From inside
    /// `target`, the node itself or one below it, that is the script running
    /// there, so an instance root reads as its subscene's root.
    fn file_seen_from(&self, from: usize, target: usize) -> Option<&str> {
        let (from, target) = (&self.nodes[from], &self.nodes[target]);
        if from.names.starts_with(&target.names) {
            target.script.as_deref()
        } else {
            target.file.as_deref()
        }
    }
}

/// The composed tree of `scene`. `chain` holds the scenes being composed
/// around it: a scene that instances itself, which Godot rejects, stays a
/// leaf where it repeats.
fn compose<'f>(
    scene: &'f SceneFacts,
    scenes: &BTreeMap<&str, &'f SceneFacts>,
    resolver: &Resolver<'_>,
    chain: &mut Vec<&'f str>,
) -> ComposedTree {
    chain.push(&scene.path);
    let base = scene
        .nodes
        .first()
        .and_then(|root| subscene(scene, root, scenes, resolver, chain));
    let mut tree = base.map_or_else(ComposedTree::root, |base| {
        compose(base, scenes, resolver, chain)
    });
    // Each instancing parent and the subscene it instances.
    let mut spliced = BTreeSet::new();
    for written in &scene.nodes {
        let Some(at) = tree.add_or_merge(scene, written, resolver) else {
            continue;
        };
        let Some(subscene) = subscene(scene, written, scenes, resolver, chain) else {
            continue;
        };
        let first = spliced.insert((tree.parent(at), subscene.path.as_str()));
        tree.splice(at, compose(subscene, scenes, resolver, chain), written);
        if !first {
            tree.silence_copy(at, written);
        }
    }
    chain.pop();
    tree
}

/// The project scene that `node` of `scene` instances, unless it is on `chain`.
fn subscene<'f>(
    scene: &SceneFacts,
    node: &SceneNode,
    scenes: &BTreeMap<&str, &'f SceneFacts>,
    resolver: &Resolver<'_>,
    chain: &[&str],
) -> Option<&'f SceneFacts> {
    let subscene = scenes.get(instanced(scene, node, resolver)?.as_str())?;
    (!chain.contains(&subscene.path.as_str())).then_some(*subscene)
}

/// The key of a node by its names from the composed root: the names joined with `/`.
fn key<S: std::borrow::Borrow<str>>(names: &[S]) -> String {
    names.join("/")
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
    use std::collections::{BTreeMap, BTreeSet, HashMap};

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

    /// Each `node-path` dependency of `project` as `(from, line, to)`.
    fn node_path_edges(project: &crate::model::Project) -> Vec<(&str, usize, &str)> {
        let node_paths = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism == Mechanism::NodePath);
        node_paths
            .map(|d| (d.from.as_str(), d.line, d.to.as_str()))
            .collect()
    }

    /// `player.tscn`: `Player` runs `player.gd`, with children `Gun` running
    /// `gun.gd` and `Body` running `body.gd`.
    const PLAYER: &str = r#"[gd_scene format=3]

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
"#;

    /// `level.tscn`: `Level` runs `level.gd`, instances `player.tscn` as
    /// `Player`, and has a `Hud` running `hud.gd`.
    const COMPOSED_LEVEL: &str = r#"[gd_scene format=3]

[ext_resource type="Script" path="res://level.gd" id="1"]
[ext_resource type="PackedScene" path="res://player.tscn" id="2"]
[ext_resource type="Script" path="res://hud.gd" id="3"]

[node name="Level" type="Node2D"]
script = ExtResource("1")

[node name="Player" parent="." instance=ExtResource("2")]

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
    fn composed_project(scripts: &[(&str, &str)]) -> crate::model::Project {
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
    fn ready(lines: &[&str]) -> String {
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

    /// `crowd.tscn` instances `player.tscn` twice under `Left` and once
    /// under `Right`, and overrides the root script of the second copy.
    #[test]
    #[expect(clippy::too_many_lines, reason = "fixture data")]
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
        let scenes = [
            crate::scene::extract("crowd.tscn", crowd.as_bytes()),
            crate::scene::extract("player.tscn", PLAYER.as_bytes()),
        ];
        let (existing, extension_classes) = (BTreeSet::new(), BTreeSet::new());
        let resolver = super::Resolver {
            scripts: BTreeMap::new(),
            declared: HashMap::new(),
            classes: BTreeMap::new(),
            autoloads: BTreeMap::new(),
            uids: BTreeMap::new(),
            files: files.into_iter().collect(),
            existing: &existing,
            extension_classes: &extension_classes,
        };
        let by_path = super::scenes_by_path(&scenes);
        let tree = super::compose(&scenes[0], &by_path, &resolver, &mut Vec::new());
        let running: Vec<String> = tree
            .nodes
            .iter()
            .filter(|node| node.runs && node.script.is_some())
            .map(|node| node.names.join("/"))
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
