use std::collections::BTreeSet;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Source, Strength, declare_rule,
};
use crate::model::{Dependency, Level, Project, Related, Violation, is_external};

/// The fixture's two tangles, and `log.gd`, which `game/board.gd` uses but
/// which uses nothing back. A link's id starts with its mechanism group,
/// which `docs/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    subgraph first["First tangle"]
        a["a.gd"]:::script
        b["b.gd"]:::script
        a compile1@-->|class-ref| b
        b inheritance1@-->|extends| a
    end
    subgraph second["Second tangle, in game/"]
        board["game/board.gd"]:::script
        card["game/card.gd"]:::script
        pile["game/pile.gd"]:::script
        board compile2@-->|preload| card
        board compile3@-->|class-ref| pile
        card compile4@-->|preload| pile
        card runtime1@-->|load| board
        pile inheritance2@-->|extends| board
    end
    log["log.gd"]:::script
    board compile5@-->|class-ref| log
"#;

declare_rule! {
    /// Flags each tangle: two or more project files that all reach each
    /// other through dependencies. Cut one dependency on every cycle to fix it.
    ///
    /// The violation sits on the tangle's first file in path order and lists
    /// every dependency inside the tangle. A tangle made only of files under
    /// `addons/` isn't reported, because the project can't fix it.
    ///
    /// In the fixture further down, `a.gd` and `b.gd` form a tangle: `A` types a
    /// variable as `B`, and `B` extends `A`. `game/board.gd`, `game/card.gd`
    /// and `game/pile.gd` form a second one. `log.gd` passes: `Board` uses
    /// `Log`, but `Log` uses nothing back.
    pub(crate) struct DependencyCycle {}
    meta: Meta {
        id: "dependency-cycle",
        family: Family::Coupling,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per distinct file pair inside the tangle. A tangle \
                   passes only when every file pair inside it is baselined.",
        why: "Godot doesn't stop most script cycles. GDScript 2.0 loads two scripts \
              that type each other through `class_name`, two that `preload` each \
              other, and a script that extends one that refers back to it. It \
              rejects only an `extends` chain that loops back, and its editor \
              refuses to instance a scene inside itself. A cycle couples its \
              files, so you can't read, test, reuse or move one of them without \
              the others. The Martin and import-linter sources state the rule for \
              packages in other languages. gdarch applies it per file, since a \
              Godot project has no package boundary.",
        diagram: Some(DIAGRAM),
        fixture: &[
            FixtureFile {
                path: "a.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/a.gd"),
            },
            FixtureFile {
                path: "b.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/b.gd"),
            },
            FixtureFile {
                path: "game/board.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/game/board.gd"),
            },
            FixtureFile {
                path: "game/card.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/game/card.gd"),
            },
            FixtureFile {
                path: "game/pile.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/game/pile.gd"),
            },
            FixtureFile {
                path: "log.gd",
                text: include_str!("../../tests/fixtures/dependency-cycle/log.gd"),
            },
        ],
        fix: Fix {
            prose: "Find a dependency on the cycle that you can cut. When a child node calls its parent, \
                     give the child a [signal](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) \
                     to emit instead, and let the parent connect to it. The child then no \
                     longer refers to the parent's script. When two scripts share code, \
                     move that code into a third script that both use.\n\n\
                     Below, `Player` casts its parent to `Level` to add a point, and `Level` \
                     types its child as `Player`. After the fix, `Player` emits \
                     `coin_collected` and `Level` connects to it, so only `Level` depends \
                     on `Player`.",
            before: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/before/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/before/level.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "player.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/after/player.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/after/level.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                title: "Robert C. Martin, Granularity, the Acyclic Dependencies Principle",
                url: "https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf",
                quote: "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). \
                        THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.",
                strength: Strength::Verified,
                note: Some("About C++ packages, not Godot."),
            },
            Source {
                title: "import-linter, Acyclic siblings contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/",
                quote: "An acyclic siblings contract forbids dependency cycles between siblings.",
                strength: Strength::Verified,
                note: Some("About Python packages, not Godot."),
            },
            Source {
                title: "Godot 4.7 source, the GDScript analyzer",
                url: "https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_analyzer.cpp#L613",
                quote: "Cyclic inheritance.",
                strength: Strength::Verified,
                note: Some("The only cycle GDScript rejects is an `extends` chain that loops back."),
            },
            Source {
                title: "Godot 4.7 source, the scene tree dock",
                url: "https://github.com/godotengine/godot/blob/4.7-stable/editor/docks/scene_tree_dock.cpp#L345",
                quote: "Cannot instantiate the scene '%s' because the current scene exists within one of its nodes.",
                strength: Strength::Verified,
                note: Some("The editor refuses to instance a scene inside itself."),
            },
        ],
    }
}

impl Rule for DependencyCycle {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let violations = project
            .tangles
            .iter()
            .map(|members| violation(members, &project.dependencies));
        out.extend(violations);
    }
}

/// The violation for the tangle `members`, keyed by the dependencies between them.
fn violation(members: &[String], dependencies: &[Dependency]) -> Violation {
    let member_set: BTreeSet<&str> = members.iter().map(String::as_str).collect();
    let is_member = |path: &str| member_set.contains(path);
    let inner: Vec<&Dependency> = dependencies
        .iter()
        .filter(|d| is_member(&d.from) && is_member(&d.to))
        .collect();
    let pairs: BTreeSet<(&str, &str)> = inner
        .iter()
        .map(|d| (d.from.as_str(), d.to.as_str()))
        .collect();
    Violation {
        rule: DependencyCycle::META.id,
        // An all-external tangle keeps an external path, so the engine drops it.
        path: members
            .iter()
            .find(|member| !is_external(member))
            .unwrap_or(&members[0])
            .clone(),
        message: format!(
            "{} files depend on each other through {} dependencies",
            members.len(),
            pairs.len()
        ),
        key: pairs
            .iter()
            .map(|&(from, to)| (from.to_string(), to.to_string()))
            .collect(),
        members: members.to_vec(),
        related: inner.iter().map(|d| Related::dependency(d)).collect(),
        ..Violation::default()
    }
}
