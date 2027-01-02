use std::borrow::Cow;
use std::collections::BTreeSet;

use super::{
    Builtin, Exempt, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source,
    Strength, cut_dependency, declare_rule,
};
use crate::graph;
use crate::model::{
    Dependency, Level, MemberPair, Project, Related, Tangles, Violation, is_external,
    shortest_cycle,
};

/// The fixture's tangle in `game/`, and `log.gd`, which `game/board.gd` uses but
/// which uses nothing back. `a.gd` and `b.gd` are no tangle without their
/// `class-ref`. A link's id starts with its mechanism group, which
/// `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: On the left, a.gd names b.gd as a class and b.gd extends a.gd, which is no tangle. On the right, game/board.gd, game/card.gd and game/pile.gd depend on each other through preload, load, class-ref and extends, which is a tangle. board.gd also names log.gd, which stays outside the tangle.
    subgraph first["No tangle"]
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
    /// other through dependencies other than a `class-ref`. Cut one
    /// dependency on every cycle to fix it.
    ///
    /// The violation sits on the tangle's first file in path order and lists
    /// every dependency inside the tangle. A tangle made only of files under
    /// `addons/` isn't reported, because the project can't fix it.
    ///
    /// For example, `a.gd` and `b.gd` form a tangle when `A` preloads `B` and
    /// `B` loads `A`. A file that others use but that uses none of them back,
    /// such as a logger, stays out of every tangle. So does a pair where `A`
    /// types a variable as `B` and `B` extends `A`, since that cycle needs the
    /// `class-ref`. `class-ref-cycle` reports it.
    ///
    /// A file matching an `exempt` glob is in no tangle, because the rule
    /// drops its dependencies before it looks for tangles. That suits a hub,
    /// such as an autoload that every subsystem calls back into, that you
    /// accept in cycles for good. The other files of the hub's tangle can
    /// still form smaller tangles, which the rule reports.
    pub(crate) struct DependencyCycle {
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        exempt: Exempt,
    }
    meta: Meta {
        id: "dependency-cycle",
        summary: "Files that depend on each other",
        problem: "Each of these files needs the others, directly or through one another. You can't read, test, reuse or move one alone.",
        help: "Use a signal one way, or move what the files share into another script",
        family: Family::Coupling,
        scope: Scope::Tangle,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[EXEMPT],
        baseline: "One entry per distinct file pair inside the tangle. A tangle \
                   passes only when every file pair inside it is baselined.",
        why: "Godot doesn't stop most script cycles. GDScript 2.0 loads two scripts \
              that `preload` each other, and a script that extends one that refers \
              back to it. It rejects only an `extends` chain that loops back, and \
              its editor refuses to instance a scene inside itself. A cycle couples \
              its files, so you can't read, test, reuse or move one of them without \
              the others. The Martin and import-linter sources state the rule for \
              packages in other languages. gdarch applies it per file, since a \
              Godot project has no package boundary.\n\n\
              A `class-ref` dependency, a type hint or a call to a `class_name`, is \
              left out here. A tangle that needs one is reported by `class-ref-cycle`, \
              in `strict`.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: concat!(
                cut_dependency!(from_owner),
                "\n\nThe `class-ref-cycle` page shows a script before and after it takes the \
                 value.\n\n\
                 Below, `item.gd` preloads `shop.gd` to call `earn`, and `shop.gd` \
                 preloads `item.gd` to create items. After the fix, `item.gd` emits \
                 `sold` and `shop.gd` connects to it, so only `shop.gd` depends on \
                 `item.gd`.",
            ),
            before: &[
                FixtureFile {
                    path: "shop.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/before/shop.gd"),
                },
                FixtureFile {
                    path: "item.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/before/item.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "shop.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/after/shop.gd"),
                },
                FixtureFile {
                    path: "item.gd",
                    text: include_str!("../../tests/fixtures/dependency-cycle-fix/after/item.gd"),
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
                title: "Source of the scene tree dock",
                url: "https://github.com/godotengine/godot/blob/4.8-stable/editor/docks/scene_tree_dock.cpp#L395",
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
        let tangles = exempted_tangles(project, &self.exempt);
        let dependencies = project.dependencies.iter().filter(|d| !d.is_class_ref());
        let violations = tangles
            .without_class_refs
            .iter()
            .map(|members| violation(Self::META.id, members, dependencies.clone()));
        out.extend(violations);
    }
}

/// The `exempt` setting of both cycle rules.
pub(super) const EXEMPT: Setting = Setting {
    name: "exempt",
    default: "[]",
    doc: "Project-relative globs of files that are in no tangle, in the gitignore \
          syntax of the top-level `exclude`. A directory stands for every file below \
          it, and a glob with no `/` matches at any depth.",
    fields: &[],
};

/// The tangles of `project` once the dependencies of each `exempt` file are
/// dropped. A file with no dependency of its own is on no cycle.
pub(super) fn exempted_tangles<'p>(project: &'p Project, exempt: &Exempt) -> Cow<'p, Tangles> {
    if exempt.is_empty() {
        return Cow::Borrowed(&project.tangles);
    }
    // Match each file once, not each dependency: a glob match costs far more than a lookup.
    let exempt_files: BTreeSet<&str> = project
        .files
        .iter()
        .map(String::as_str)
        .filter(|file| exempt.matches(file))
        .collect();
    let kept = project
        .dependencies
        .iter()
        .filter(|d| !exempt_files.contains(d.from.as_str()));
    Cow::Owned(graph::tangles(&project.files, kept))
}

/// The violation of `rule` for the tangle `members`, keyed by the `dependencies`
/// between them.
pub(super) fn violation<'d>(
    rule: &'static str,
    members: &[String],
    dependencies: impl IntoIterator<Item = &'d Dependency>,
) -> Violation {
    let member_set: BTreeSet<&str> = members.iter().map(String::as_str).collect();
    let is_member = |path: &str| member_set.contains(path);
    let inner: Vec<&Dependency> = dependencies
        .into_iter()
        .filter(|d| is_member(&d.from) && is_member(&d.to))
        .collect();
    let file_pairs = inner.iter().map(|d| (d.from.as_str(), d.to.as_str()));
    let distinct_pairs: BTreeSet<(&str, &str)> = file_pairs.clone().collect();
    // An all-external tangle keeps an external path, so the engine drops it.
    let path = members
        .iter()
        .find(|member| !is_external(member))
        .unwrap_or(&members[0]);
    let cycle = shortest_cycle(path, &distinct_pairs);
    Violation {
        rule: rule.into(),
        path: path.clone(),
        message: format!(
            "{} files depend on each other through {} dependencies: {}",
            members.len(),
            distinct_pairs.len(),
            cycle.join(" -> ")
        ),
        key: distinct_pairs
            .iter()
            .map(|&(from, to)| (from.to_string(), to.to_string()))
            .collect(),
        members: members.to_vec(),
        cycle: cycle.into_iter().map(String::from).collect(),
        pairs: MemberPair::group(file_pairs),
        related: inner.iter().map(|&d| Related::dependency(d)).collect(),
        ..Violation::default()
    }
}
