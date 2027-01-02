use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, declare_rule,
    per_script, script_violation,
};
use crate::model::{DeclarationKind, Level, Project, Violation};

declare_rule! {
    /// Flags every public `static var`, in any script, with or without
    /// `class_name`. A static variable belongs to the class, so every
    /// instance and every script that names the class reads and writes the
    /// same value: it is global state. Inner classes are checked too.
    /// `static func` and `const` pass.
    ///
    /// A private `static var`, whose name starts with `_`, passes, so a cache
    /// such as `_cache` needs no suppression. This relies on
    /// `private-member-access`, which flags a script that reads or writes
    /// `Icons._cache`. gdarch doesn't flag such an access in a file that
    /// `private-member-access` excludes or that `test-files` lists, or
    /// anywhere when `private-member-access` is `off`. Neither rule flags a
    /// subclass that uses the bare name `_cache`.
    ///
    /// Files that may keep static state go in the rule's `exclude`.
    ///
    /// The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html)
    /// page offers `static var` as a way to share variables without an
    /// autoload. gdarch counts both as global state, so the fix below uses a
    /// custom resource, which that page also suggests for shared data.
    ///
    /// ```gdscript
    /// # flagged
    /// static var best := 0
    /// ```
    ///
    /// ```gdscript
    /// # flagged, in an inner class
    /// class Icons:
    ///     static var cache := {}
    /// ```
    ///
    /// ```gdscript
    /// # passes, a private cache
    /// static var _cache := {}
    /// ```
    ///
    /// ```gdscript
    /// # passes
    /// const MAX_SCORE := 999
    ///
    /// static func clamp_score(score: int) -> int:
    ///     return clampi(score, 0, MAX_SCORE)
    /// ```
    pub(crate) struct StaticVar {}
    meta: Meta {
        id: "static-var",
        summary: "A public `static var`, which any script can change",
        problem: "Any script can change this value, and it carries over from one scene or test to the next. That makes the code that uses it hard to follow.",
        help: "Keep the value in a node or a `Resource`, and pass that to its users",
        family: Family::Coupling,
        scope: Scope::Line,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "One entry per static variable, keyed by its name.",
        why: "GDScript 4.1 added `static var`. Its value lives on the class, so any \
              script that names the class can change it, and it keeps its value \
              between scenes and between tests. That is a global variable with a \
              class name in front. Nystrom's chapter on singletons says such global \
              state makes code harder to reason about and couples the code that \
              shares it. Every instance shares a private one too, but its name \
              tells other scripts to leave it alone, so gdarch passes it.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Keep the state on an object that a scene owns, and hand it to the \
                     scripts that need it, through an \
                     [exported property](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html) \
                     or a method argument. A [custom resource](https://docs.godotengine.org/en/4.8/tutorials/scripting/resources.html#creating-your-own-resources) \
                     suits data that several scenes share.\n\n\
                     Instead of a global:\n\
                     \n\
                     | Need | Instead of a global |\n\
                     |---|---|\n\
                     | State for one level or screen | A variable on the scene's root, read through `owner` or set on an `@export` |\n\
                     | Data shared by several scenes | A `Resource` (`.tres`) on an `@export`. Loads of the same path share one instance |\n\
                     | A service (audio, saves) | Created in a script listed in `wiring-scripts` and passed in, as [`port-only-use`](port-only-use.md) describes |\n\
                     | Global on purpose | An autoload in `allow`, or a `static var` file in `exclude` |\n\
                     \n\
                     Loads of one path share an instance because Godot's `ResourceLoader` returns the cached instance for a path it has loaded (`core/io/resource_loader.cpp`, 4.7-stable and 4.8-stable, lines 800-808). The first row follows the [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html) page: \"Store the data in an object to which each node has access, for example using the owner property to access the scene's root node.\"\n\n\
                     Below, `game.gd` writes the best score to a static variable of \
                     `Score`. After the fix, `Score` is a resource with an exported \
                     `best`, and `game.gd` exports the `Score` it writes to.",
            before: &[
                FixtureFile {
                    path: "game.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/before/game.gd"),
                },
                FixtureFile {
                    path: "score.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/before/score.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "game.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/after/game.gd"),
                },
                FixtureFile {
                    path: "score.gd",
                    text: include_str!("../../tests/fixtures/static-var-fix/after/score.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Robert Nystrom",
                title: "Game Programming Patterns, Singleton",
                url: "https://gameprogrammingpatterns.com/singleton.html",
                quote: "One lesson we learned is that global variables are bad for a variety of reasons:",
                strength: Strength::Verified,
                note: Some("The reasons that follow include \"They make it harder to reason about code.\" and \"They encourage coupling.\""),
            },
            Source {
                publisher: "Godot",
                title: "GDScript reference, Static variables",
                url: "https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#static-variables",
                quote: "This means that static variables share values between multiple instances, unlike regular member variables.",
                strength: Strength::Verified,
                note: Some("Backs the fact that the value is shared, not the advice against it."),
            },
        ],
    }
}

impl Rule for StaticVar {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let statics = per_script(project, |script| &script.declarations)
            .filter(|(_, declaration)| declaration.kind == DeclarationKind::StaticVar)
            .filter(|(_, declaration)| declaration.public);
        for (file, declaration) in statics {
            let message = format!(
                "`static var {}` keeps state that every user of the class shares",
                declaration.name
            );
            let (span, name) = (declaration.span, &declaration.name);
            out.push(script_violation(Self::META.id, file, span, message, name));
        }
    }
}
