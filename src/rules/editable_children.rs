use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
};
use crate::model::{Level, Project, Scene, SceneNode, Span, Violation};

/// The scene tree of `tests/fixtures/editable-children-fix`: `level.tscn`
/// tints the enemy's sprite in `before`, and sets the exported `tint` in
/// `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Level holds an instance of enemy.tscn, whose root Enemy holds Sprite. Level turning on Editable Children to reach Sprite is flagged. Level setting the tint through Enemy passes.
    level["Level"]:::treeNode
    subgraph instance["enemy.tscn"]
        enemy["Enemy (enemy.gd)"]:::treeNode
        sprite["Sprite"]:::treeNode
    end
    level --- enemy
    enemy --- sprite
    level flagged1@-->|"Editable Children on (flagged)"| sprite
    level passes1@-->|"Enemy tint"| enemy
"#;

declare_rule! {
    /// Flags each subscene that a scene reaches into with Editable Children
    /// on, once per subscene.
    ///
    /// The scene instances the subscene X, and then:
    ///
    /// - adds a node below a node inside X, with Editable Children on for X;
    /// - turns Editable Children on for X and adds nothing inside it, which
    ///   opens X's inner nodes to edits.
    ///
    /// Adding a node right under the instance itself passes, since the
    /// subscene's root is the one node it shows. So does an inherited
    /// scene adding nodes to the scene it inherits, and a scene reaching
    /// into an imported model such as a `.glb`, which has no root script to
    /// export anything. Scenes under `addons/` are never flagged.
    ///
    /// A node added below X with Editable Children off is not this rule's:
    /// Godot drops it on save, which `dropped-scene-child` flags.
    ///
    /// ```ini
    /// [node name="Guard" parent="." instance=ExtResource("1")]
    /// [node name="Shape" type="CollisionShape2D" parent="Guard/Body"]   # flagged, with [editable path="Guard"]
    /// [node name="Label" type="Label" parent="Guard"]                   # passes
    /// ```
    pub(crate) struct EditableChildren {}
    meta: Meta {
        id: "editable-children",
        summary: "A scene that turns on Editable Children for another scene",
        problem: "This scene turns on Editable Children for a scene it instances. Renaming or moving a node inside that other scene can then break this one.",
        help: "Turn Editable Children off, and set an `@export` of that scene instead",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per subscene, keyed by the instance's node path in the scene.",
        why: "Editable Children lets a scene change, or add to, the nodes inside a \
              scene it instances. The subscene then has users that depend on its \
              inner tree, so renaming or moving one of its nodes breaks a scene \
              that gdarch, and Godot, give no warning about. abmarnie advises \
              against it and allows exceptions such as collision shapes. Those \
              go in the baseline or in `exclude`, since a `.tscn` file has no \
              inline suppression.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Have the subscene's root script export what the parent needs to \
                     change, and set it on the [instance](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html) \
                     with Editable Children off. The subscene's script applies the value \
                     to its own inner nodes.\n\n\
                     Below, `level.tscn` turns on Editable Children to tint the enemy's \
                     sprite. After the fix, `enemy.gd` exports a `tint` and applies it to \
                     `$Sprite`, and `level.tscn` sets `tint` on its `Enemy` instance.",
            before: &[
                FixtureFile {
                    path: "enemy.gd",
                    text: include_str!("../../tests/fixtures/editable-children-fix/before/enemy.gd"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/editable-children-fix/before/level.tscn"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "enemy.gd",
                    text: include_str!("../../tests/fixtures/editable-children-fix/after/enemy.gd"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/editable-children-fix/after/level.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "abmarnie",
            title: "Game Project Architecture and Organization Advice for Godot 4.0+",
            url: "https://github.com/abmarnie/godot-architecture-organization-advice",
            quote: "Keep subscene children non-editable for encapsulation. Exceptions can be \
                    made (e.g., for editing collision shapes), but a design requiring editable \
                    children generally indicates that the scene's root node controller script \
                    is insufficiently exposing data or functionality.",
            strength: Strength::Loose,
            note: Some("A community guide, checked 2026-11-25."),
        }],
    }
}

impl Rule for EditableChildren {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, scene) in &project.scenes {
            let reached = reached(scene).into_iter();
            // Without the tag, Godot drops what the scene adds: `dropped-scene-child`.
            let kept = reached.filter(|(_, reach)| reach.is_kept());
            out.extend(kept.map(|(subscene, reach)| violation(file, &subscene, &reach)));
        }
    }
}

/// How a scene reaches into one subscene it instances.
#[derive(Debug, Default)]
pub(super) struct Reach {
    /// The header of the node that instances it, else of its `[editable]` entry.
    pub(super) span: Option<Span>,
    /// `[editable path=]` names it.
    editable: bool,
    /// The scene adds a node below one of its inner nodes.
    adds: bool,
}

impl Reach {
    /// The scene adds a node inside the subscene with Editable Children off,
    /// so Godot drops it on save.
    pub(super) const fn is_dropped(&self) -> bool {
        self.adds && !self.editable
    }

    /// Editable Children is on, so Godot keeps what the scene adds.
    const fn is_kept(&self) -> bool {
        self.editable
    }
}

/// Each subscene that `scene` reaches into, by the node path of its
/// instance. The root is never a subscene: an inherited scene owns what
/// it inherits.
pub(super) fn reached(scene: &Scene) -> BTreeMap<String, Reach> {
    // A node with a type or an instance is one the scene adds. Any other
    // `[node]` below the root only changes properties of an inherited or
    // instanced node.
    let added: Vec<(&SceneNode, String)> = scene
        .nodes
        .iter()
        .skip(1)
        .filter(|node| node.kind.is_some() || node.instance.is_some())
        .map(|node| (node, node.path()))
        .collect();
    let own: BTreeSet<&str> = added.iter().map(|(_, path)| path.as_str()).collect();
    let mut subscenes: BTreeMap<String, Reach> = added
        .iter()
        .filter(|(node, _)| node.instance.is_some())
        .map(|(node, path)| {
            (
                path.clone(),
                Reach {
                    span: Some(node.span),
                    ..Reach::default()
                },
            )
        })
        .collect();
    for editable in &scene.editable {
        let reach = subscenes.entry(editable.path.clone()).or_default();
        reach.span = reach.span.or(Some(editable.span));
        reach.editable = true;
    }
    let parents = added.iter().filter_map(|(node, _)| node.parent.as_deref());
    for parent in parents.filter(|parent| *parent != "." && !own.contains(parent)) {
        if let Some(reach) = inside(&mut subscenes, parent) {
            reach.adds = true;
        }
    }
    // An imported model has no root script that could export what the scene edits.
    subscenes
        .retain(|path, reach| (reach.editable || reach.adds) && !scene.imported.contains(path));
    subscenes
}

/// The subscene whose inner nodes hold the node at `parent`: the one with
/// the longest instance path that `parent` sits strictly below.
fn inside<'s>(subscenes: &'s mut BTreeMap<String, Reach>, parent: &str) -> Option<&'s mut Reach> {
    let below = |subscene: &&String| {
        parent
            .strip_prefix(subscene.as_str())
            .is_some_and(|rest| rest.starts_with('/'))
    };
    let found = subscenes
        .keys()
        .filter(below)
        .max_by_key(|subscene| subscene.len());
    let found = found?.clone();
    subscenes.get_mut(&found)
}

/// How `reach` reaches into the subscene at `subscene`, in words.
fn message(subscene: &str, reach: &Reach) -> String {
    if reach.adds {
        format!("the scene adds nodes inside subscene `{subscene}`, with Editable Children on")
    } else {
        format!(
            "the scene turns on Editable Children for subscene `{subscene}`, which opens its inner nodes to edits"
        )
    }
}

/// The violation for the subscene at `subscene` in the scene `file`.
fn violation(file: &str, subscene: &str, reach: &Reach) -> Violation {
    Violation {
        rule: EditableChildren::META.id.into(),
        path: file.to_string(),
        span: reach.span,
        message: message(subscene, reach),
        key: vec![(file.to_string(), subscene.to_string())],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    /// The line, subscene and message of each violation in `level.tscn`
    /// holding `text`.
    fn check(text: &str) -> Vec<(Option<usize>, String, String)> {
        let files = [("level.tscn", text)];
        let config = "[rules]\neditable-children = \"warn\"\n";
        let checked = crate::in_memory::check(GodotVersion::V4_7, &files, config);
        let violations = checked.expect("valid config").violations.into_iter();
        violations
            .filter(|v| v.rule == EditableChildren::META.id)
            .map(|v| (v.line(), v.key[0].1.clone(), v.message))
            .collect()
    }

    #[test]
    fn each_subscene_reached_into_is_flagged_once_with_its_case() {
        let found = check(
            r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1"]

[node name="Level" type="Node2D"]

[node name="Guard" parent="." instance=ExtResource("1")]

[node name="Shape" type="CollisionShape2D" parent="Guard/Body"]

[node name="Light" type="PointLight2D" parent="Guard/Body/Sprite"]

[node name="Scout" parent="." instance=ExtResource("1")]

[node name="Hat" type="Sprite2D" parent="Scout/Body"]

[node name="Tinted" parent="." instance=ExtResource("1")]

[node name="Sprite" parent="Tinted/Body"]
modulate = Color(1, 0, 0, 1)

[node name="Plain" parent="." instance=ExtResource("1")]

[node name="Label" type="Label" parent="Plain"]

[node name="Mark" type="Node2D" parent="Plain/Label"]

[editable path="Guard"]
[editable path="Tinted"]
"#,
        );
        let found: Vec<(Option<usize>, &str, bool)> = found
            .iter()
            .map(|(line, key, message)| (*line, key.as_str(), message.contains("adds nodes")))
            .collect();
        // `Scout` has no tag, so `dropped-scene-child` flags it instead.
        assert_eq!(
            found,
            [(Some(7), "Guard", true), (Some(17), "Tinted", false)]
        );
    }

    #[test]
    fn an_inherited_scene_may_add_nodes_to_its_base() {
        let found = check(
            r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1"]

[node name="Boss" instance=ExtResource("1")]

[node name="Crown" type="Sprite2D" parent="Body/Sprite"]
"#,
        );
        assert_eq!(found, []);
    }

    #[test]
    fn an_imported_model_may_be_edited() {
        let found = check(
            r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://player.glb" id="1"]

[node name="Player" type="CharacterBody3D"]

[node name="Model" parent="." instance=ExtResource("1")]

[node name="Attachment" type="BoneAttachment3D" parent="Model/Skeleton3D"]

[editable path="Model"]
"#,
        );
        assert_eq!(found, []);
    }
}
