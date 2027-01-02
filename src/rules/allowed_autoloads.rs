use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule,
};
use crate::model::{Level, PROJECT_GODOT, Project, Violation};

declare_rule! {
    /// Flags an autoload in `project.godot` whose name isn't in `allow`.
    /// Every autoload is global state that any file can reach, so this rule
    /// keeps the set to the ones the team agreed on.
    ///
    /// The rule is in `strict` at `warn`. Its empty default `allow` flags
    /// every autoload, so on the first run list the autoloads you already
    /// have in `allow`. Each one then becomes a decision the team wrote down.
    /// `recommended` leaves the rule off. The violation sits on the
    /// autoload's line in `project.godot`.
    ///
    /// For example, with `allow = ["Events"]`, an `Events` autoload passes
    /// and a `Sound` autoload is flagged.
    pub(crate) struct AllowedAutoloads {
        #[serde(default)]
        allow: Vec<String>,
    }
    meta: Meta {
        id: "allowed-autoloads",
        summary: "An autoload missing from the `allow` list",
        problem: "This autoload isn't in the rule's `allow` list. Any script can use and change an autoload, so bugs that involve one are hard to trace.",
        help: "Add the autoload to `allow`, or make it a node of the scene that needs it",
        family: Family::Coupling,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "allow",
            default: "[]",
            doc: "The autoload names `project.godot` may declare.",
            fields: &[],
        }],
        baseline: "One entry keyed by the autoload name, at `project.godot`.",
        why: "Godot lets any project add autoloads, and every script reaches one \
              by name from anywhere. The Godot docs show how a global sound \
              manager makes bugs hard to trace, and point to the node tree and \
              signals instead. They don't propose a list of allowed autoloads. \
              The list is gdarch's way to make each new autoload a reviewed decision.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "If the team agrees that the autoload stays, add its name to `allow`. \
                     Otherwise make it a node that the scene owns, and pass it to the nodes \
                     that use it through an \
                     [exported node reference](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes). \
                     The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html) \
                     page explains when a node is the better choice.\n\n\
                     Instead of a global:\n\
                     \n\
                     | Need | Instead of a global |\n\
                     |---|---|\n\
                     | State for one level or screen | A variable on the scene's root, read through `owner` or set on an `@export` |\n\
                     | Data shared by several scenes | A `Resource` (`.tres`) on an `@export`. Loads of the same path share one instance |\n\
                     | A service (audio, saves) | Created in a script listed in `wiring-scripts` and passed in, as [`port-only-use`](port-only-use.md) describes |\n\
                     | Global on purpose | An autoload in `allow`, or a `static var` file in `exclude` |\n\
                     \n\
                     Loads of one path share an instance because Godot's `ResourceLoader` returns the cached instance for a path it has loaded (`core/io/resource_loader.cpp`, 4.7-stable and 4.8-stable, lines 800-808).\n\n\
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
            publisher: "Godot",
            title: "Autoloads versus regular nodes",
            url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html",
            quote: "Global access: now that any object can call Sound.play(sound_path) from anywhere, there's no longer an easy way to find the source of a bug.",
            strength: Strength::Loose,
            note: Some("Verified on avoiding global state: the page lists global state, global access and global resource allocation as the costs of an autoload. It approves an autoload that manages its own data and proposes no allow list."),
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
            rule: Self::META.id.into(),
            path: PROJECT_GODOT.to_string(),
            span: Some(autoload.span),
            message: format!("autoload `{}` isn't in `allow`", autoload.name),
            key: vec![(PROJECT_GODOT.to_string(), autoload.name.clone())],
            ..Violation::default()
        }));
    }
}
