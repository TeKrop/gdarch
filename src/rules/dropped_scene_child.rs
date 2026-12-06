use super::editable_children::{Reach, reached};
use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
};
use crate::model::{Level, Project, Violation};

/// The scene tree of `tests/fixtures/dropped-scene-child-fix/before`: `level.tscn`
/// adds a `Hat` below the enemy's `Sprite`, which Godot drops on save. A tree
/// line has no arrow, and the link id `flagged` picks its color in
/// `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Level holds an instance of enemy.tscn, with Enemy, Body and Sprite. Level adds a child Hat under Sprite while Editable Children is off, which is flagged, since Godot drops Hat when it saves the scene.
    level["Level"]:::treeNode
    subgraph instance["enemy.tscn"]
        enemy["Enemy"]:::treeNode
        body["Body"]:::treeNode
        sprite["Sprite"]:::treeNode
    end
    hat["Hat (dropped on save)"]:::treeNode
    level --- enemy
    enemy --- body
    body --- sprite
    level flagged1@-->|"adds Hat, Editable Children off"| hat
    hat -.- sprite
"#;

declare_rule! {
    /// Flags a scene that adds a node below a node inside a subscene X
    /// without `[editable path="X"]`, once per subscene. Godot drops the
    /// node when it saves or exports the scene.
    ///
    /// Adding a node right under the instance itself passes, since the
    /// subscene's root is the one node it shows. So does an inherited
    /// scene adding nodes to the scene it inherits, and a scene reaching
    /// into an imported model such as a `.glb`. Scenes under `addons/` are
    /// never flagged. With the tag on, `editable-children` flags the scene
    /// instead.
    ///
    /// ```ini
    /// [node name="Guard" parent="." instance=ExtResource("1")]
    /// [node name="Hat" type="Sprite2D" parent="Guard/Body"]   # flagged
    /// [node name="Label" type="Label" parent="Guard"]         # passes
    /// ```
    pub(crate) struct DroppedSceneChild {}
    meta: Meta {
        id: "dropped-scene-child",
        summary: "A node added inside a subscene that Godot drops on save",
        help: "Add the node in the subscene's own scene, or below the instance's root",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per subscene, keyed by the instance's node path in the scene.",
        why: "When Godot packs a scene to save or export it, it skips each node \
              owned by a subscene that isn't editable, and every node below it. \
              A node the scene adds inside such a subscene is lost the next time \
              the editor saves the scene, or when the game is exported, with no \
              warning. The rule has no false positives, since the scene loses \
              the node whatever the project does.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Add the node in the subscene's own scene, so every instance has it, \
                     or below the instance's root, which Godot keeps. Turning on \
                     Editable Children for the subscene keeps the node too, but \
                     `editable-children` then flags the scene.\n\n\
                     Below, `level.tscn` adds a `Hat` below the enemy's `Sprite` without \
                     Editable Children, so Godot drops it on the next save. After the fix, \
                     `enemy.tscn` holds the `Hat`.",
            before: &[FixtureFile {
                path: "level.tscn",
                text: include_str!("../../tests/fixtures/dropped-scene-child-fix/before/level.tscn"),
            }],
            after: &[FixtureFile {
                path: "enemy.tscn",
                text: include_str!("../../tests/fixtures/dropped-scene-child-fix/after/enemy.tscn"),
            }],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "Godot",
            title: "scene/resources/packed_scene.cpp, 4.7-stable, SceneState::_parse_node",
            url: "https://github.com/godotengine/godot/blob/4.7-stable/scene/resources/packed_scene.cpp#L798-L801",
            quote: "discard nodes that do not belong to be processed",
            strength: Strength::Verified,
            note: Some("The engine source, read at the 4.7-stable tag and the 4.8-rc2 build commit. The comment sits on line 798 (882 at 4.8-rc2), above the check that returns for a node whose owner is neither the packed scene nor an editable instance of it (lines 799-801, and 883-885 at 4.8-rc2). The editor packs a scene with it on every save, and an export packs each scene again (`editor/export/editor_export_platform.cpp`, lines 1086-1094, and 1090-1098 at 4.8-rc2)."),
        }],
    }
}

impl Rule for DroppedSceneChild {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, scene) in &project.scenes {
            let dropped = reached(scene)
                .into_iter()
                .filter(|(_, reach)| reach.is_dropped());
            out.extend(dropped.map(|(subscene, reach)| violation(file, &subscene, &reach)));
        }
    }
}

/// The violation for the subscene at `subscene` in the scene `file`.
fn violation(file: &str, subscene: &str, reach: &Reach) -> Violation {
    Violation {
        rule: DroppedSceneChild::META.id.into(),
        path: file.to_string(),
        span: reach.span,
        message: format!(
            "the scene adds nodes inside subscene `{subscene}` with Editable Children off, \
             and Godot drops them when it saves or exports the scene"
        ),
        key: vec![(file.to_string(), subscene.to_string())],
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;
    use crate::model::Scene;

    fn check(text: &str) -> Vec<(Option<usize>, String)> {
        let facts = crate::scene::extract("level.tscn", text.as_bytes(), GodotVersion::default());
        let project = Project {
            scenes: [("level.tscn".to_string(), Scene::from(&facts))].into(),
            ..Project::default()
        };
        let mut out = Vec::new();
        DroppedSceneChild {}.check(&project, &mut out);
        out.into_iter()
            .map(|v| (v.line(), v.key[0].1.clone()))
            .collect()
    }

    #[test]
    fn a_node_added_without_the_tag_is_flagged_once_per_subscene() {
        let found = check(
            r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1"]

[node name="Level" type="Node2D"]

[node name="Guard" parent="." instance=ExtResource("1")]

[node name="Hat" type="Sprite2D" parent="Guard/Body"]

[node name="Mask" type="Sprite2D" parent="Guard/Body"]

[node name="Tagged" parent="." instance=ExtResource("1")]

[node name="Shape" type="Node2D" parent="Tagged/Body"]

[node name="Plain" parent="." instance=ExtResource("1")]

[node name="Label" type="Label" parent="Plain"]

[editable path="Tagged"]
"#,
        );
        assert_eq!(found, [(Some(7), "Guard".to_string())]);
    }

    #[test]
    fn an_inherited_scene_and_an_imported_model_pass() {
        let found = check(
            r#"[gd_scene format=3]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1"]
[ext_resource type="PackedScene" path="res://player.glb" id="2"]

[node name="Boss" instance=ExtResource("1")]

[node name="Crown" type="Sprite2D" parent="Body/Sprite"]

[node name="Model" parent="." instance=ExtResource("2")]

[node name="Light" type="OmniLight3D" parent="Model/Skeleton3D"]
"#,
        );
        assert_eq!(found, []);
    }
}
