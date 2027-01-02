use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
};
use crate::model::{Level, NodePathValue, Project, Violation, walk, without_property};

/// The scene tree of `tests/fixtures/node-path-leaves-scene`: `enemy.tscn`
/// sets `target` on its root to a node of `level.tscn`, and `sprite` to its
/// own child.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: level.tscn holds Level, Player and an instance of enemy.tscn, whose root Enemy holds Sprite. Enemy's target = ../Player leaves enemy.tscn and is flagged. Enemy's sprite = Sprite stays inside it and passes.
    subgraph levelScene["level.tscn"]
        level["Level"]:::treeNode
        player["Player"]:::treeNode
        subgraph enemyScene["enemy.tscn"]
            enemy["Enemy (enemy.gd)"]:::treeNode
            sprite["Sprite"]:::treeNode
        end
    end
    level --- player
    level --- enemy
    enemy --- sprite
    enemy flagged1@-->|"target = ../Player (flagged)"| player
    enemy passes1@-->|"sprite = Sprite"| sprite
"#;

declare_rule! {
    /// Flags an exported `NodePath` value in a `.tscn` file that points
    /// outside the scene: a path that climbs with `..` above the scene's
    /// root, or an absolute path such as `/root/Level/Player`. A `NodePath`
    /// is relative to the node that holds the property, so `NodePath("..")`
    /// on a child of the root passes and the same value on the root is
    /// flagged.
    ///
    /// Only a property that the node's script, or a project script it
    /// extends, declares with `@export` counts. Engine properties that the
    /// editor saves as a `NodePath`, such as `MeshInstance3D.skeleton`, pass.
    ///
    /// A value that the parent scene sets on the node that instances the
    /// scene passes. It is written in the parent's file and climbs only
    /// inside the parent's tree, which is how a parent hands a node to its
    /// child.
    ///
    /// ```ini
    /// # enemy.tscn, on the root node Enemy
    /// target = NodePath("../Player")     # flagged
    /// home = NodePath("/root/Level")     # flagged
    /// sprite = NodePath("Sprite")        # passes
    ///
    /// # level.tscn, on the Enemy instance
    /// target = NodePath("../Player")     # passes
    /// ```
    pub(crate) struct NodePathLeavesScene {}
    meta: Meta {
        id: "node-path-leaves-scene",
        summary: "An exported `NodePath` that points outside its scene",
        problem: "This `NodePath` points outside its own scene. The scene depends on a node it doesn't hold, so it may not work when you run it alone or use it elsewhere.",
        help: "Export it on the scene's root, and set it on the instance in the parent scene",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per value, keyed by the node, the property and the value, \
                   as in `.:target = NodePath(\"../Player\")` for the root node.",
        why: "Godot saves an exported `NodePath` as text and resolves it when the \
              game reads it, so a scene whose own file names a node above its root \
              only works where some parent happens to hold that node. Run the scene \
              alone, or instance it somewhere else, and the lookup finds nothing. \
              The Godot docs ask for scenes that keep what they need inside \
              themselves, and for the parent to hand a scene anything outside it.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Leave the export empty in the scene, and set it on the instance in \
                     the parent scene, which holds both nodes. This is the `NodePath` \
                     form of the dependency injection that \
                     [scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) \
                     describes.\n\n\
                     Below, `enemy.tscn` points its `target` at a `Player` beside it in \
                     some parent. After the fix, `level.tscn` sets `target` on its \
                     `Enemy` instance, where `../Player` is a node of its own.",
            before: &[
                FixtureFile {
                    path: "enemy.tscn",
                    text: include_str!("../../tests/fixtures/node-path-leaves-scene-fix/before/enemy.tscn"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/node-path-leaves-scene-fix/before/level.tscn"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "enemy.tscn",
                    text: include_str!("../../tests/fixtures/node-path-leaves-scene-fix/after/enemy.tscn"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/node-path-leaves-scene-fix/after/level.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Instancing with signals",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/instancing_with_signals.html",
                quote: "Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree.",
                strength: Strength::Loose,
                note: Some("About code that reaches for its parent. A saved `NodePath` above the root does the same."),
            },
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies. \
                        That is, you should create scenes that keep everything they need \
                        within themselves.",
                strength: Strength::Verified,
                note: Some("Then says \"you must expose data and then rely on a parent context to initialize it\", with \"Initialize a NodePath\" among the ways, which is the rule's fix."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "The controller script attached to the root node should only directly \
                        reference their children (or descendants); otherwise dependencies need \
                        to be externally injected (see next tip).",
                strength: Strength::Loose,
                note: None,
            },
        ],
    }
}

impl Rule for NodePathLeavesScene {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let scenes = project.scenes.iter();
        let values =
            scenes.flat_map(|(file, scene)| scene.node_paths.iter().map(move |v| (file, v)));
        for (file, value) in values.filter(|(_, value)| leaves_scene(value)) {
            out.push(violation(file, value));
        }
    }
}

/// Whether the `NodePath` in `value` is absolute, or climbs above the root
/// from the node that holds it.
fn leaves_scene(value: &NodePathValue) -> bool {
    let path = without_property(&value.path);
    let mut at = Vec::new();
    path.starts_with('/')
        || walk(&mut at, &value.node)
            .and_then(|()| walk(&mut at, path))
            .is_none()
}

/// How a message names the node at `node`, a path from the scene root.
fn holder(node: &str) -> String {
    if node == "." {
        "the root node".to_string()
    } else {
        format!("node `{node}`")
    }
}

/// The violation at `value` in the scene `file`.
fn violation(file: &str, value: &NodePathValue) -> Violation {
    let NodePathValue {
        node,
        property,
        path,
        span,
    } = value;
    let place = if path.starts_with('/') {
        "starts at the tree's root"
    } else {
        "climbs above the scene's root"
    };
    Violation {
        rule: NodePathLeavesScene::META.id.into(),
        path: file.to_string(),
        span: Some(*span),
        message: format!(
            "`{property}` on {} is `{path}`, which {place}",
            holder(node)
        ),
        key: vec![(
            file.to_string(),
            format!("{node}:{property} = NodePath(\"{path}\")"),
        )],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    /// A scene whose root and inner nodes each run a script exporting their
    /// `NodePath` properties, since the rule reads only exported values.
    const ENEMY: [(&str, &str); 4] = [
        (
            "enemy.tscn",
            r#"[gd_scene format=3]

[ext_resource type="Script" path="res://enemy.gd" id="1"]
[ext_resource type="Script" path="res://sprite.gd" id="2"]
[ext_resource type="Script" path="res://eye.gd" id="3"]

[node name="Enemy" type="Node2D"]
script = ExtResource("1")
target = NodePath("../Player")
home = NodePath("/root/Level")
sprite = NodePath("Sprite")
empty = NodePath("")

[node name="Sprite" type="Sprite2D" parent="."]
script = ExtResource("2")
anchor = NodePath("..")

[node name="Eye" type="Node2D" parent="Sprite"]
script = ExtResource("3")
look = NodePath("../../../Player:position")
blink = NodePath("../../Sprite/./Eye")
"#,
        ),
        (
            "enemy.gd",
            "extends Node2D\n@export var target: NodePath\n@export var home: NodePath\n\
             @export var sprite: NodePath\n@export var empty: NodePath\n",
        ),
        (
            "sprite.gd",
            "extends Sprite2D\n@export var anchor: NodePath\n",
        ),
        (
            "eye.gd",
            "extends Node2D\n@export var look: NodePath\n@export var blink: NodePath\n",
        ),
    ];

    #[test]
    fn a_path_that_climbs_above_the_root_or_starts_at_root_is_flagged() {
        let checked = crate::in_memory::check(GodotVersion::V4_7, &ENEMY, "");
        let violations = checked.expect("valid config").violations;
        let found: Vec<(Option<usize>, &str)> = violations
            .iter()
            .filter(|v| v.rule == NodePathLeavesScene::META.id)
            .map(|v| (v.line(), v.key[0].1.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                (Some(9), r#".:target = NodePath("../Player")"#),
                (Some(10), r#".:home = NodePath("/root/Level")"#),
                (
                    Some(20),
                    r#"Sprite/Eye:look = NodePath("../../../Player:position")"#
                ),
            ]
        );
    }
}
