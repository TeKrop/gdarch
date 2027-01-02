use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule,
};
use crate::model::{InheritedScene, Level, Project, Violation};

/// The fixture's chain with `max = 1`. A link's id starts with its
/// mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: robot.tscn instances robot.glb, 1 step of inheritance, which passes. boss.tscn instances robot.tscn, 2 steps, which is flagged.
    glb["robot.glb"]
    subgraph clean["Passes, 1 step"]
        robot["robot.tscn"]:::scene
    end
    subgraph flagged["Flagged, 2 steps"]
        boss["boss.tscn"]:::scene
    end
    robot wiring1@-->|instances| glb
    boss wiring2@-->|instances| robot
"#;

/// The default for `max`.
const fn default_max() -> usize {
    1
}

declare_rule! {
    /// Flags an inherited scene, one whose root node is an instance of
    /// another scene, that is more than `max` steps deep. Each change to a
    /// base scene reaches every scene that inherits it, and Godot doesn't
    /// let an inherited scene remove the nodes it inherits.
    ///
    /// Each `instance=` step on the root counts, the step from an imported
    /// `.glb`, `.gltf`, `.blend` or `.fbx` included. So with the default
    /// `max = 1`, `robot.tscn` inheriting `robot.glb` passes, and
    /// `boss.tscn` inheriting `robot.tscn` is flagged. Only the scene over
    /// `max` is flagged, at its root node, and the violation reports the
    /// measured depth.
    pub(crate) struct SceneInheritanceDepth {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "scene-inheritance-depth",
        summary: "A scene that inherits through too many scenes",
        problem: "This scene inherits through too many scenes. A change to any of them also changes this one, and it can't remove the nodes it inherits.",
        help: "Instance the base scene as a child instead of inheriting it",
        family: Family::Coupling,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "max",
            default: "1",
            doc: "The most inherited scenes deep a scene may be.",
            fields: &[],
        }],
        baseline: "A threshold entry with key `depth` that stores the measured depth. \
                   The scene passes while its depth stays at or below the stored one.",
        why: "Godot lets a scene inherit from a scene that inherits from another, \
              with no limit. An inherited scene can add nodes and change properties, \
              but can't remove what it inherits, and a change to a base reaches every \
              scene below it. Inheriting an imported 3D file is the case Godot's own \
              docs give for it, since that is how a scene keeps local changes when \
              the file is imported again. abmarnie advises one layer, which is the \
              default.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Instance the base scene as a child of a new scene instead of \
                     inheriting it. [Instancing](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html) \
                     keeps the base whole, and the new scene adds its own nodes next to \
                     it. Keep [scene inheritance](https://docs.godotengine.org/en/4.8/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html) \
                     for the step from an imported file.\n\n\
                     Below, `robot.tscn` inherits `robot.glb` and `boss.tscn` inherits \
                     `robot.tscn`, so `boss.tscn` is 2 deep. After the fix, `boss.tscn` \
                     has a `Node3D` root with `robot.tscn` instanced under it.",
            before: &[
                FixtureFile {
                    path: "robot.tscn",
                    text: include_str!("../../tests/fixtures/scene-inheritance-depth-fix/before/robot.tscn"),
                },
                FixtureFile {
                    path: "boss.tscn",
                    text: include_str!("../../tests/fixtures/scene-inheritance-depth-fix/before/boss.tscn"),
                },
            ],
            after: &[FixtureFile {
                path: "boss.tscn",
                text: include_str!("../../tests/fixtures/scene-inheritance-depth-fix/after/boss.tscn"),
            }],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "Limit inheritance to one layer if it's too convenient to pass up. It is \
                        most useful and necessary when inherting from an imported scene (from a \
                        `.blend` or a `.gltf` file).",
                strength: Strength::Loose,
                note: Some("A community guide. \"inherting\" is the guide's spelling."),
            },
            Source {
                publisher: "Godot",
                title: "Import configuration",
                url: "https://docs.godotengine.org/en/4.8/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html",
                quote: "However, it is possible to make local modifications by using *scene inheritance*.",
                strength: Strength::Loose,
                note: Some("Backs the step from an imported file. No number."),
            },
        ],
    }
}

impl Rule for SceneInheritanceDepth {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let over = project
            .inherited_scenes
            .iter()
            .filter(|scene| scene.depth > self.max);
        out.extend(over.map(|scene| self.violation(scene)));
    }
}

impl SceneInheritanceDepth {
    /// The violation at the root node of `scene`.
    fn violation(&self, scene: &InheritedScene) -> Violation {
        Violation {
            rule: Self::META.id.into(),
            path: scene.path.clone(),
            span: Some(scene.span),
            message: format!(
                "the scene is {} inherited scenes deep, more than the max of {}",
                scene.depth, self.max
            ),
            key: vec![(scene.path.clone(), "depth".to_string())],
            value: Some(scene.depth),
            ..Violation::default()
        }
    }
}
