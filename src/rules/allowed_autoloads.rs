use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Rule, Setting, Source, Strength, declare_rule,
};
use crate::model::{Project, Violation};

/// The file that declares the autoloads, where each violation sits.
const PROJECT_GODOT: &str = "project.godot";

declare_rule! {
    /// Flags an autoload in `project.godot` whose name isn't in `allow`.
    /// Every autoload is global state that any file can reach, so this rule
    /// keeps the set to the ones the team agreed on.
    ///
    /// The rule is in no preset, because its empty default `allow` would
    /// flag every autoload. Turn it on in `[rules]` with the list. The
    /// violation sits on the autoload's line in `project.godot`.
    ///
    /// In the fixture further down, `allow` lists `Events`, so the `Events`
    /// autoload passes and the `Sound` autoload is flagged.
    pub(crate) struct AllowedAutoloads {
        #[serde(default)]
        allow: Vec<String>,
    }
    meta: Meta {
        id: "allowed-autoloads",
        family: Family::Coupling,
        presets: &[],
        settings: &[Setting {
            name: "allow",
            default: "[]",
            doc: "The autoload names `project.godot` may declare.",
        }],
        baseline: "One entry keyed by the autoload name, at `project.godot`.",
        why: "Godot lets any project add autoloads, and every script reaches one \
              by name from anywhere. The Godot docs show how a global sound \
              manager makes bugs hard to trace, and point to the node tree and \
              signals instead. They don't propose a list of allowed autoloads. \
              The list is gdarch's way to make each new autoload a reviewed decision.",
        diagram: None,
        fixture: &[
            FixtureFile {
                path: "gdarch.toml",
                text: include_str!("../../tests/fixtures/allowed-autoloads/gdarch.toml"),
            },
            FixtureFile {
                path: "project.godot",
                text: include_str!("../../tests/fixtures/allowed-autoloads/project.godot"),
            },
        ],
        fix: Fix {
            prose: "If the team agrees that the autoload stays, add its name to `allow`. \
                     Otherwise make it a node that the scene owns, and pass it to the nodes \
                     that use it through an \
                     [exported node reference](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html#nodes). \
                     The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html) \
                     page explains when a node is the better choice.\n\n\
                     Below, `player.gd` plays its jump sound through the `Sound` autoload. \
                     After the fix, `project.godot` declares no autoload, `level.tscn` holds \
                     a `Sound` node, and the `Player` node gets it through its exported \
                     `sound` property.",
            before: &[
                FixtureFile {
                    path: "project.godot",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/before/project.godot"),
                },
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/before/player.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "project.godot",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/after/project.godot"),
                },
                FixtureFile {
                    path: "sound.gd",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/after/sound.gd"),
                },
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/after/player.gd"),
                },
                FixtureFile {
                    path: "level.tscn",
                    text: include_str!("../../tests/fixtures/allowed-autoloads-fix/after/level.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[Source {
            title: "Godot 4.7 docs, Autoloads versus regular nodes",
            url: "https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html",
            quote: "Godot offers many ways to avoid global state thanks to the node tree and signals.",
            strength: Strength::Loose,
            note: Some("Verified on avoiding global state. The page proposes no allow list."),
        }],
    }
}

impl Rule for AllowedAutoloads {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let unlisted = project
            .autoloads
            .iter()
            .filter(|autoload| !self.allow.contains(&autoload.name));
        out.extend(unlisted.map(|autoload| Violation {
            rule: Self::META.id,
            path: PROJECT_GODOT.to_string(),
            line: Some(autoload.line),
            message: format!("autoload `{}` isn't in `allow`", autoload.name),
            key: vec![(PROJECT_GODOT.to_string(), autoload.name.clone())],
            ..Violation::default()
        }));
    }
}
