use std::collections::BTreeSet;

use super::dependency_cycle::{EXEMPT, exempted_tangles, violation};
use super::{
    Builtin, Exempt, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength,
    cut_dependency, declare_rule,
};
use crate::model::{Level, Project, Violation};

/// The fixture's tangle that needs a `class-ref`, and the one that `dependency-cycle`
/// reports on its own. A link's id starts with its mechanism group, which
/// `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: On the left, a.gd names b.gd as a class and b.gd extends a.gd, which the rule flags as a cycle only through a class-ref. On the right, game/board.gd and game/card.gd preload each other, and game/pile.gd and board.gd name each other as classes, which makes one tangle in game/.
    subgraph first["Only through a class-ref"]
        a["a.gd"]:::script
        b["b.gd"]:::script
        a compile1@-->|class-ref| b
        b inheritance1@-->|extends| a
    end
    subgraph second["Tangle, in game/"]
        board["game/board.gd"]:::script
        card["game/card.gd"]:::script
        pile["game/pile.gd"]:::script
        board compile2@-->|preload| card
        card compile3@-->|preload| board
        pile compile4@-->|class-ref| board
        board compile5@-->|class-ref| pile
    end
"#;

declare_rule! {
    /// Flags each tangle that needs a `class-ref` dependency: two or more
    /// project files that all reach each other through dependencies, where
    /// the files don't reach each other without the `class-ref` ones. Cut one
    /// dependency on every cycle to fix it.
    ///
    /// The violation sits on the tangle's first file in path order and lists
    /// every dependency inside the tangle. A tangle made only of files under
    /// `addons/` isn't reported, because the project can't fix it. A tangle
    /// that stays whole without its `class-ref` dependencies is the business
    /// of `dependency-cycle`. When a `class-ref` joins more files to such a
    /// tangle, both rules report: `dependency-cycle` the core, and this rule
    /// the larger tangle.
    ///
    /// For example, `a.gd` and `b.gd` form a tangle when `A` types a variable
    /// as `B` and `B` extends `A`.
    ///
    /// A file matching an `exempt` glob is in no tangle, as in
    /// `dependency-cycle`. Each rule reads its own `exempt`.
    pub(crate) struct ClassRefCycle {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        exempt: Exempt,
    }
    meta: Meta {
        id: "class-ref-cycle",
        summary: "A dependency cycle between files that needs a class-ref",
        help: "Cut a dependency on the cycle with a signal or a shared third script",
        family: Family::Coupling,
        scope: Scope::Tangle,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[EXEMPT],
        baseline: "One entry per distinct file pair inside the tangle. A tangle \
                   passes only when every file pair inside it is baselined.",
        why: "Godot compiles a cycle that needs a `class-ref` dependency, a type hint or a use of a \
              `class_name`, so it is no defect. It is still coupling: each script \
              knows the other's type, and a change to one means checking the other. \
              What the engine does, in source order (in the \
              GDScript module):\n\n\
              - To resolve a type hint, the analyzer \
              takes the other script only as far as its name and base class, the \
              first of the cache's three solved stages.\n\
              - A cyclic reference is \
              an error only when a class, type, member or function is still resolving \
              when something needs it.\n\
              - An `extends` chain that loops back is \
              an error.\n\
              - `preload` uses its own loader to permit \
              cycles, since the regular resource loader rejects them.\n\n\
              A cycle couples its files, so you can't read, test, reuse or move one \
              of them without the others. The Martin and import-linter sources state the rule for packages in \
              other languages. gdarch applies it per file, since a Godot project has no \
              package boundary.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: concat!(
                "Find the dependency that points the wrong way. It is often the one from a \
                 child, or from a script that others use, back to its owner. Then take the \
                 first answer that fits:\n\n",
                cut_dependency!(),
                "\n\nTo pass the value, start from a `Player` that types its health bar as \
                 `HealthBar` and calls `health_bar.show_health(self)`. `health_bar.gd` \
                 names `Player` back, which closes the cycle:\n\n```gdscript\n",
                include_str!("../../tests/fixtures/class-ref-cycle-value-fix/before/health_bar.gd"),
                "```\n\nWhen `Player` calls `health_bar.show_health(health)` instead, only \
                 `Player` depends on `HealthBar`:\n\n```gdscript\n",
                include_str!("../../tests/fixtures/class-ref-cycle-value-fix/after/health_bar.gd"),
                "```\n\n\
                 In the next example, the child reports an event. `Player` casts its \
                 parent to `Level` to add a point, and `Level` types its child as \
                 `Player`. After the fix, `Player` emits `coin_collected` and `Level` \
                 connects to it, so only `Level` depends on `Player`.",
            ),
            before: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/class-ref-cycle-fix/before/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/class-ref-cycle-fix/before/level.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/class-ref-cycle-fix/after/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/class-ref-cycle-fix/after/level.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Robert C. Martin",
                title: "Granularity, the Acyclic Dependencies Principle",
                url: "https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf",
                quote: "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). \
                        THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.",
                strength: Strength::Verified,
                note: Some("About C++ packages, not Godot."),
            },
            Source {
                publisher: "import-linter",
                title: "Acyclic siblings contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/",
                quote: "An acyclic siblings contract forbids dependency cycles between siblings.",
                strength: Strength::Verified,
                note: Some("About Python packages, not Godot."),
            },
            Source {
                publisher: "Godot",
                title: "Source of the GDScript analyzer",
                url: "https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_analyzer.cpp#L645",
                quote: "Cyclic inheritance.",
                strength: Strength::Verified,
                note: Some("The only cycle GDScript rejects is an `extends` chain that loops back."),
            },
            Source {
                publisher: "Godot",
                title: "Source of the GDScript analyzer, preload",
                url: "https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_analyzer.cpp#L4822-L4823",
                quote: "A comment says the loader for a preload is separate on purpose: the regular resource loader detects and rejects cyclic references.",
                strength: Strength::Verified,
                note: Some("A `preload` cycle works only through this special loader."),
            },
            Source {
                publisher: "Godot",
                title: "Source of the GDScript cache",
                url: "https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_cache.h#L47-L53",
                quote: "A parsed script goes through three solved stages in turn: inheritance, interface, then fully solved.",
                strength: Strength::Verified,
                note: Some("The stages a script goes through. A type hint raises the other script only to `INHERITANCE_SOLVED`."),
            },
        ],
    }
}

impl Rule for ClassRefCycle {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        // Both sets come from the same exempted graph, or a core left by an exempt hub
        // would look like a tangle that needs a `class-ref`.
        let tangles = exempted_tangles(project, &self.exempt);
        let plain: BTreeSet<&Vec<String>> = tangles.without_class_refs.iter().collect();
        // Every dependency counts here, the `class-ref` ones too, unlike in `DependencyCycle`.
        let violations = tangles
            .all
            .iter()
            .filter(|members| !plain.contains(members))
            .map(|members| violation(Self::META.id, members, &project.dependencies));
        out.extend(violations);
    }
}
