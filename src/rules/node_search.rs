use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    node_violation, non_test_node_accesses,
};
use crate::model::{Level, NodeAccessKind, Project, Violation};

/// The scene tree of `tests/fixtures/node-search-fix`: `game_over.gd`
/// searches the level for the player in `before`, and exports a `player`
/// set to `../Player` in `after`.
/// A tree line has no arrow, and a lookup's link id, `flagged` or `passes`,
/// picks its color in `docs/src/gdarch.css`.
const DIAGRAM: &str = r#"flowchart TB
    accDescr: Level has two children, Player and GameOver. GameOver finds Player with current_scene.find_child, which searches all of Level and is flagged. GameOver reaching Player through the exported path ../Player passes.
    level["Level"]:::treeNode
    player["Player (player.gd)"]:::treeNode
    gameOver["GameOver (game_over.gd)"]:::treeNode
    level --- player
    level --- gameOver
    gameOver flagged1@-->|"current_scene.find_child(#quot;Player#quot;) searches all of Level (flagged)"| player
    gameOver passes1@-->|"player = ../Player"| player
"#;

declare_rule! {
    /// Flags `find_child()` and `find_children()`, on any node. A search
    /// finds whatever node below matches a name or type, so the script
    /// depends on nodes it never names, and it walks the subtree on each call.
    ///
    /// The rule never flags a script that the top-level `test-files` lists,
    /// since a test looks inside the scene it checks.
    ///
    /// ```gdscript
    /// find_child("Player")                                  # flagged
    /// get_tree().current_scene.find_children("*", "Enemy")  # flagged
    /// %Player.show()                                        # passes
    /// ```
    pub(crate) struct NodeSearch {}
    meta: Meta {
        id: "node-search",
        summary: "A `find_child()` or `find_children()` call",
        problem: "This script searches for a node by name or type. The scene can't show which node the script needs, and a second match can change the result.",
        help: "Export a node property and assign the node in the scene that holds both",
        family: Family::NodeAccess,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per lookup, keyed by the call as written with whitespace collapsed.",
        why: "Godot lets a script search any subtree by name or type. The search \
              hides which node the script needs, so the scene can't show it, and a \
              second node that matches changes the result. GDQuest's page on \
              dependency injection uses such a search in its own sample, then says \
              a team should avoid it and pass the node in instead.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Give the script an [exported node property](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) \
                     and assign the node in the scene that holds both.\n\n\
                     Below, `game_over.gd` searches the current scene for the player. After \
                     the fix, it exports `player`, and `level.tscn` assigns the `Player` node.",
            before: &[FixtureFile {
                path: "game_over.gd",
                text: include_str!("../../tests/fixtures/node-search-fix/before/game_over.gd"),
            }],
            after: &[
                FixtureFile {
                    path: "game_over.gd",
                    text: include_str!("../../tests/fixtures/node-search-fix/after/game_over.gd"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/node-search-fix/after/level.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            publisher: "GDQuest",
            title: "Dependency injection",
            url: "https://www.gdquest.com/library/glossary/dependency_injection/",
            quote: "in a team you'll generally want to avoid this pattern to make the UI easier to replace",
            strength: Strength::Verified,
            note: Some("The pattern is the UI searching the tree for the player with `find_children()`."),
        }],
    }
}

impl Rule for NodeSearch {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let searches = non_test_node_accesses(project).filter(|(_, access)| {
            matches!(
                access.kind,
                NodeAccessKind::FindChild | NodeAccessKind::FindChildren
            )
        });
        for (file, access) in searches {
            let message = format!("`{}` searches the tree for a node", access.text);
            out.push(node_violation(
                Self::META.id,
                file,
                access,
                message,
                &access.text,
            ));
        }
    }
}
