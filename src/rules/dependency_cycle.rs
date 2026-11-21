use std::collections::BTreeSet;

use super::{Builtin, Family, FixtureFile, Meta, Preset, Rule, Source, Strength, declare_rule};
use crate::model::{Dependency, Level, Project, Related, Violation, is_external};

/// The fixture's two tangles, and `log.gd`, which `game/board.gd` uses but
/// which uses nothing back.
const DIAGRAM: &str = r#"flowchart LR
    subgraph first["First tangle"]
        a["a.gd"] -->|class-ref| b["b.gd"]
        b -->|extends| a
    end
    subgraph second["Second tangle, in game/"]
        board["game/board.gd"] -->|preload| card["game/card.gd"]
        board -->|class-ref| pile["game/pile.gd"]
        card -->|preload| pile
        card -->|load| board
        pile -->|extends| board
    end
    board -->|class-ref| log["log.gd"]
"#;

declare_rule! {
    /// Flags each tangle: two or more project files that all reach each
    /// other through dependencies. Cut one dependency on every cycle to fix it.
    ///
    /// The violation sits on the tangle's first file in path order and lists
    /// every dependency inside the tangle. A tangle made only of files under
    /// `addons/` isn't reported, because the project can't fix it.
    ///
    /// In the fixture below, `a.gd` and `b.gd` form a tangle: `A` types a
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
        since: "0.1.0",
        sources: &[
            Source {
                title: "Robert C. Martin, Granularity, the Acyclic Dependencies Principle",
                url: "https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf",
                quote: "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). \
                        THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.",
                strength: Strength::Verified,
                note: None,
            },
            Source {
                title: "import-linter, Acyclic siblings contract",
                url: "https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/",
                quote: "An acyclic siblings contract forbids dependency cycles between siblings.",
                strength: Strength::Verified,
                note: None,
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
        related: inner
            .iter()
            .map(|d| Related {
                path: d.from.clone(),
                line: d.line,
                to: Some(d.to.clone()),
                note: d.mechanism.as_str().to_string(),
            })
            .collect(),
        ..Violation::default()
    }
}
