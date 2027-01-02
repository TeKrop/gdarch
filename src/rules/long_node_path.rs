use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, node_violation, non_test_node_accesses,
};
use crate::model::{Level, Project, Violation};

/// The default for `max`.
const fn default_max() -> usize {
    2
}

/// The scene tree of `tests/fixtures/long-node-path-fix` with the default
/// `max = 2`: `hud.gd` walks three segments down in `before`, and names the
/// unique `%Score` in `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Hud holds Margin, which holds Panel, which holds Score. Hud reaching Score with $Margin/Panel/Score, 3 segments, is flagged. Hud reaching it with %Score, 1 segment, passes.
    hud["Hud (hud.gd)"]:::treeNode
    margin["Margin"]:::treeNode
    panel["Panel"]:::treeNode
    score["Score"]:::treeNode
    hud --- margin
    margin --- panel
    panel --- score
    hud flagged1@-->|"$Margin/Panel/Score, 3 segments (flagged)"| score
    hud passes1@-->|"%Score, 1 segment"| score
"#;

declare_rule! {
    /// Flags a node path with more than `max` segments, in `$`, `%`,
    /// `get_node()`, `get_node_or_null()` and `has_node()`. Every segment
    /// counts, `..` and a `%` name included, so with the default `max = 2`,
    /// `$A/B` passes and `$A/B/C` and `%A/B/C` are flagged.
    ///
    /// The rule never flags a script that the top-level `test-files` lists,
    /// since a test looks inside the scene it checks.
    ///
    /// ```gdscript
    /// $Margin/Panel/Score.text = "0"      # flagged
    /// %Hud/Panel/Score.text = "0"         # flagged
    /// get_node("Margin/Panel/Score")      # flagged
    /// $Margin/Panel.show()                # passes
    /// %Score.text = "0"                   # passes
    /// ```
    pub(crate) struct LongNodePath {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "long-node-path",
        summary: "A node path that goes through too many nodes",
        problem: "This path depends on several nodes between the script and its target. Moving or renaming one can break it, and you only find out when the line runs.",
        help: "Mark the node as unique in the editor and reach it with `%Name`",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "max",
            default: "2",
            doc: "How many segments a node path may have.",
            fields: &[],
        }],
        baseline: "One entry per lookup, keyed by the node path.",
        why: "Godot resolves a node path when the line runs, so a path that names \
              every node on the way breaks as soon as one of them moves or is renamed. \
              The Godot docs call such paths fragile and offer scene unique nodes \
              instead, but give no length. The default of 2 segments is gdarch's \
              choice: a direct child and one level below it.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Mark the node as a [scene unique node](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html) \
                     in the editor and reach it with `%Name`, which keeps working when \
                     the node moves inside the scene.\n\n\
                     Below, `hud.gd` reaches the score label through two containers. After \
                     the fix, `hud.tscn` marks `Score` as unique, and `hud.gd` uses `%Score`.",
            before: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/long-node-path-fix/before/hud.gd"),
                },
                FixtureFile {
                    path: "hud.tscn",
                    text: include_str!("../../tests/fixtures/long-node-path-fix/before/hud.tscn"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/long-node-path-fix/after/hud.gd"),
                },
                FixtureFile {
                    path: "hud.tscn",
                    text: include_str!("../../tests/fixtures/long-node-path-fix/after/hud.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Scene unique nodes",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html",
                quote: "Using `get_node()` to reference nodes from a script can sometimes be fragile.",
                strength: Strength::Loose,
                note: Some("Calls paths fragile, gives no length."),
            },
            Source {
                publisher: "Godot",
                title: "Godot interfaces",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html",
                quote: "Fastest. Doesn't break if node is moved in the Scene tree dock.",
                strength: Strength::Loose,
                note: Some("A code comment on `@export var child: Node`. Prefers an export to a path, gives no length."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too.",
                strength: Strength::Loose,
                note: None,
            },
        ],
    }
}

impl Rule for LongNodePath {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let paths = non_test_node_accesses(project)
            .filter_map(|(file, access)| Some((file, access, access.path.as_deref()?)));
        for (file, access, path) in paths {
            let message = self.message(path);
            out.extend(message.map(|m| node_violation(Self::META.id, file, access, m, path)));
        }
    }
}

impl LongNodePath {
    /// Why the node path `path` is too long, or `None` when it isn't.
    fn message(&self, path: &str) -> Option<String> {
        let segments = path
            .split('/')
            .filter(|segment| !segment.is_empty())
            .count();
        (segments > self.max).then(|| {
            format!(
                "node path `{path}` has {segments} segments, and `max` is {}",
                self.max
            )
        })
    }
}
