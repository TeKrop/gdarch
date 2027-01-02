use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    per_script, script_violation,
};
use crate::model::{Level, Project, Violation};

declare_rule! {
    /// Flags `x._name`, a member with a leading `_` read or called on
    /// anything but `self`. The style guide of Godot's scripting language
    /// marks private functions and variables with that `_`, so the script
    /// reaches into code its author may change without notice.
    ///
    /// Engine virtual methods such as `_ready` pass, because the engine
    /// declares them with the `_` itself.
    ///
    /// ```gdscript
    /// player._health -= 10           # flagged
    /// hud._refresh()                 # flagged
    /// get_parent()._score += 1       # flagged
    /// self._health -= 10             # passes
    /// _refresh()                     # passes
    /// super._ready()                 # passes
    /// player.health -= 10            # passes
    /// $Child._ready()                # passes, an engine virtual method
    /// ```
    ///
    /// The rule never flags a script that the top-level `test-files` lists,
    /// since a test sometimes has to use private members.
    pub(crate) struct PrivateMemberAccess {}
    meta: Meta {
        id: "private-member-access",
        summary: "A private `_member` used on another object",
        problem: "A leading `_` marks a member as private. The script that declares it can change or remove it without notice, and this code would then break.",
        help: "Add a public method, signal or property to the script that owns it",
        family: Family::Boundaries,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per access, keyed by the access as written with whitespace collapsed.",
        why: "GDScript has no private members. The leading `_` is a naming \
              convention that the style guide sets, and Godot lets any script \
              read or call such a member. The convention only helps when other \
              scripts keep to it, so gdarch checks it. The member then stays \
              free to change, and the script that owns it decides what others see.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Give the owner a public member for what others need: a method, a \
                     [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html), \
                     or a property without the `_`.\n\n\
                     Below, `hud.gd` reads the player's private `_health` each frame. \
                     After the fix, `player.gd` emits `health_changed` when its health \
                     changes, and `hud.gd` connects to it.",
            before: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/private-member-access-fix/before/hud.gd"),
                },
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/private-member-access-fix/before/player.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/private-member-access-fix/after/hud.gd"),
                },
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/private-member-access-fix/after/player.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "GDScript style guide",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_styleguide.html#functions-and-variables",
                quote: "Prepend a single underscore (_) to virtual methods/functions the user must override, private functions, and private variables:",
                strength: Strength::Loose,
                note: Some("Defines the convention only. It says nothing about other scripts."),
            },
            Source {
                publisher: "abmarnie",
                title: "Game Project Architecture and Organization Advice for Godot 4.0+",
                url: "https://github.com/abmarnie/godot-architecture-organization-advice",
                quote: "Scene controller has a public (non-underscore-prefixed) method for externals to directly call.",
                strength: Strength::Loose,
                note: Some("One of its dependency injection techniques, not a rule against private access."),
            },
        ],
    }
}

impl Rule for PrivateMemberAccess {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let accesses = per_script(project, |script| &script.private_accesses)
            .filter(|(file, _)| !project.is_test(file))
            .filter(|(_, access)| !project.godot.is_virtual_method(&access.name));
        for (file, access) in accesses {
            let message = format!(
                "`{}` reaches the private member `{}` of another object",
                access.text, access.name
            );
            out.push(script_violation(
                Self::META.id,
                file,
                access.span,
                message,
                &access.text,
            ));
        }
    }
}
