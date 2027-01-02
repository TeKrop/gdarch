use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Source, Strength, cut_dependency,
    declare_rule,
};
use crate::graph::strongly_connected;
use crate::model::{
    Dependency, Level, MemberKind, MemberPair, Project, Related, Violation, is_external, is_inside,
    shortest_cycle,
};

/// A tangle between `app/magik` and its subfolder `spells` that no file pair
/// closes, and `ui`, which uses `app/magik` but which it doesn't use back. A
/// link's id starts with its mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: Inside app/magik, magik.gd preloads app/magik/spells/fire.gd, and spells/ice.gd extends app/magik/base.gd, so the folders app/magik and app/magik/spells depend on each other, which is flagged. ui/hud.gd preloading magik.gd adds no folder cycle and passes.
    subgraph flagged["Tangle in app/magik"]
        subgraph loose["app/magik"]
            magik["app/magik/magik.gd"]:::script
            base["app/magik/base.gd"]:::script
        end
        subgraph spells["app/magik/spells"]
            fire["app/magik/spells/fire.gd"]:::script
            ice["app/magik/spells/ice.gd"]:::script
        end
        magik compile1@-->|preload| fire
        ice inheritance1@-->|extends| base
    end
    subgraph clean["Passes"]
        hud["ui/hud.gd"]:::script
    end
    hud compile2@-->|preload| magik
"#;

declare_rule! {
    /// Flags each tangle of folder groups: two or more groups in the same
    /// folder that all reach each other through dependencies, even when no
    /// file pair forms a cycle. Cut or move dependencies until the groups
    /// depend one way.
    ///
    /// Every folder, the project root included, splits into folder groups:
    /// each subfolder with every file below it, and the files directly in
    /// the folder as one more group, named after the folder (`.` for the
    /// root). A file pair is compared only in the deepest folder that holds
    /// both files. `addons/` is never a folder group, and dependencies to or
    /// from it don't count.
    ///
    /// For example, `app/magik/magik.gd` preloads `app/magik/spells/fire.gd`,
    /// and `app/magik/spells/ice.gd` extends `app/magik/base.gd`. No file
    /// reaches back to the file that uses it, but the group `app/magik` and
    /// the group `app/magik/spells` depend on each other. `ui/hud.gd` uses
    /// `app/magik` too, and stays out of the tangle because nothing in `app`
    /// uses `ui`.
    pub(crate) struct FolderCycle {}
    meta: Meta {
        id: "folder-cycle",
        summary: "Folders that depend on each other",
        problem: "These folders need each other, so you can't change, move or reuse one alone.",
        help: "Move what one folder needs from the other into a folder both can use",
        family: Family::Coupling,
        scope: Scope::Tangle,
        presets: &[(Preset::Recommended, Level::Error), (Preset::Strict, Level::Error)],
        settings: &[],
        baseline: "One entry per distinct file pair between the tangle's folder \
                   groups. A tangle passes only when every such file pair is baselined.",
        why: "Godot has no packages, so nothing stops two folders from using each \
              other. A folder is the closest thing a Godot project has to a package: \
              you move it, reuse it in another project or hand it to another team as \
              a whole. When two folders depend on each other, you can't do any of that \
              to one of them without the other. The Martin and import-linter sources \
              state the rule for packages in other languages. gdarch compares sibling \
              folders at every depth, as import-linter's acyclic siblings contract does.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: concat!(
                "Find the dependency that points the wrong way. If a file is in the wrong \
                 folder, move it. That is often the file the dependency points to. Put it \
                 in a folder that both sides may use. A script with a \
                 [`class_name`](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#registering-named-classes) \
                 keeps its name when it moves, so the scripts that use it by name \
                 don't change.\n\n\
                 If every file is in the right folder, cut the dependency. Take the first \
                 answer that fits, and put any new file in a folder that both sides may \
                 use:\n\n",
                cut_dependency!(),
                "\n\n\
                 Below, `ui/health_bar.gd` uses `Damage` from `combat`, and `Damage` \
                 uses `Palette` from `ui`, so `combat` and `ui` depend on each other. \
                 After the fix, `palette.gd` sits in `theme`, and `ui` depends on \
                 `combat`, which depends on `theme`.",
            ),
            before: &[
                FixtureFile {
                    path: "combat/damage.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/before/combat/damage.gd"),
                },
                FixtureFile {
                    path: "ui/health_bar.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/before/ui/health_bar.gd"),
                },
                FixtureFile {
                    path: "ui/palette.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/before/ui/palette.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "combat/damage.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/after/combat/damage.gd"),
                },
                FixtureFile {
                    path: "ui/health_bar.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/after/ui/health_bar.gd"),
                },
                FixtureFile {
                    path: "theme/palette.gd",
                    text: include_str!("../../tests/fixtures/folder-cycle-fix/after/theme/palette.gd"),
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
                note: Some(
                    "About Python packages, not Godot. gdarch has none of the contract's \
                     `ancestors`, `depth` or `skip_descendants` settings: `exclude` and \
                     the baseline do their job.",
                ),
            },
        ],
    }
}

/// The file dependencies between each ordered pair of folder groups, keyed
/// by the folder that compares them.
type Crossings<'p> = BTreeMap<&'p str, BTreeMap<(&'p str, &'p str), Vec<&'p Dependency>>>;

impl Rule for FolderCycle {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let mut crossings: Crossings<'_> = BTreeMap::new();
        let dependencies = project.dependencies.iter();
        let compared = dependencies.filter_map(|d| Some((compared_at(&d.from, &d.to)?, d)));
        for (at, d) in compared {
            let folder_groups = crossings.entry(at.folder).or_default();
            folder_groups.entry((at.from, at.to)).or_default().push(d);
        }
        for folder_groups in crossings.values() {
            let tangles = strongly_connected(folder_groups.keys().copied());
            out.extend(
                tangles
                    .iter()
                    .map(|members| violation(members, folder_groups)),
            );
        }
    }
}

/// Where `folder-cycle` compares a file pair, and the folder group of each file there.
#[derive(Debug, PartialEq, Eq)]
struct Comparison<'p> {
    /// The deepest folder holding both files, `""` for the root.
    folder: &'p str,
    from: &'p str,
    to: &'p str,
}

/// Where the project files `from` and `to` are compared. `None` when either
/// file is external or both fall in the same folder group.
fn compared_at<'p>(from: &'p str, to: &'p str) -> Option<Comparison<'p>> {
    if is_external(from) || is_external(to) {
        return None;
    }
    let shared = from.bytes().zip(to.bytes()).take_while(|(a, b)| a == b);
    let folder_len = shared
        .enumerate()
        .filter(|&(_, (byte, _))| byte == b'/')
        .last()
        .map_or(0, |(slash, _)| slash);
    let comparison = Comparison {
        folder: &from[..folder_len],
        from: folder_group(from, folder_len),
        to: folder_group(to, folder_len),
    };
    (comparison.from != comparison.to).then_some(comparison)
}

/// The folder group of `file` in its folder whose path is `folder_len`
/// bytes long: the subfolder holding it, or the folder itself, `.` for the
/// root, when `file` sits directly in it.
fn folder_group(file: &str, folder_len: usize) -> &str {
    let start = if folder_len == 0 { 0 } else { folder_len + 1 };
    match file[start..].find('/') {
        Some(slash) => &file[..start + slash],
        None if folder_len == 0 => ".",
        None => &file[..folder_len],
    }
}

/// The files of `files` in the folder groups `members` of one `folder-cycle`
/// tangle, which has two or more. A group's name alone is ambiguous, since
/// `app/magik` names the files directly in `app/magik` when the tangle sits
/// in `app/magik`, and every file below it when the tangle sits in `app`.
/// All members share one folder, so the member that holds another is that
/// folder's own group.
pub(crate) fn tangle_files<'p>(members: &[String], files: &'p [String]) -> Vec<&'p str> {
    let folder = match members.iter().find(|group| holds_another(group, members)) {
        Some(group) if group == "." => "",
        Some(group) => group.as_str(),
        None => members
            .first()
            .and_then(|group| group.rsplit_once('/'))
            .map_or("", |(parent, _)| parent),
    };
    let inside = files.iter().map(String::as_str);
    inside
        .filter(|file| !is_external(file) && is_inside(file, folder))
        .filter(|file| {
            let group = folder_group(file, folder.len());
            members.iter().any(|member| member == group)
        })
        .collect()
}

/// Whether the folder group `group` holds another of `members`, so it is the
/// files directly in their shared folder. The root's own files, `.`, always are.
fn holds_another(group: &str, members: &[String]) -> bool {
    let prefix = format!("{group}/");
    group == "." || members.iter().any(|other| other.starts_with(&prefix))
}

/// The violation for the tangle `members`, keyed by the file pairs between them.
fn violation(
    members: &[&str],
    folder_groups: &BTreeMap<(&str, &str), Vec<&Dependency>>,
) -> Violation {
    let inner: Vec<(&(&str, &str), &Vec<&Dependency>)> = folder_groups
        .iter()
        .filter(|((from, to), _)| members.contains(from) && members.contains(to))
        .collect();
    // Each dependency with its pair of folder groups.
    let mut dependencies: Vec<(&Dependency, (&str, &str))> = inner
        .iter()
        .flat_map(|&(&pair, deps)| deps.iter().map(move |&d| (d, pair)))
        .collect();
    dependencies.sort();
    let distinct_pairs: BTreeSet<(&str, &str)> = dependencies
        .iter()
        .map(|(d, _)| (d.from.as_str(), d.to.as_str()))
        .collect();
    let folder_pairs: BTreeSet<(&str, &str)> = inner.iter().map(|&(&pair, _)| pair).collect();
    let cycle = shortest_cycle(members[0], &folder_pairs);
    Violation {
        rule: FolderCycle::META.id.into(),
        path: members[0].to_string(),
        message: format!(
            "{} folder groups depend on each other through {} folder dependencies ({} file pairs): {}",
            members.len(),
            inner.len(),
            distinct_pairs.len(),
            cycle.join(" -> ")
        ),
        key: distinct_pairs
            .iter()
            .map(|&(from, to)| (from.to_string(), to.to_string()))
            .collect(),
        members: members.iter().map(ToString::to_string).collect(),
        cycle: cycle.into_iter().map(String::from).collect(),
        pairs: MemberPair::group(dependencies.iter().map(|&(_, pair)| pair)),
        member_kind: MemberKind::FolderGroup,
        related: dependencies
            .iter()
            .map(|(d, _)| Related::dependency(d))
            .collect(),
        ..Violation::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tangle_files_its_groups_by_the_folder_they_share() {
        let files: Vec<String> = [
            "app/magik/base.gd",
            "app/magik/spells/fire.gd",
            "app/magik/spells/deep/ice.gd",
            "app/ui/hud.gd",
            "app/main.gd",
            "root.gd",
            "lib/a.gd",
        ]
        .map(String::from)
        .to_vec();
        let members =
            |names: &[&str]| -> Vec<String> { names.iter().map(ToString::to_string).collect() };
        assert_eq!(
            tangle_files(&members(&["app/magik", "app/magik/spells"]), &files),
            [
                "app/magik/base.gd",
                "app/magik/spells/fire.gd",
                "app/magik/spells/deep/ice.gd"
            ],
            "`app/magik` holds `spells`, so it is the folder's own files"
        );
        assert_eq!(
            tangle_files(&members(&["app/magik", "app/ui"]), &files),
            [
                "app/magik/base.gd",
                "app/magik/spells/fire.gd",
                "app/magik/spells/deep/ice.gd",
                "app/ui/hud.gd"
            ],
            "siblings in `app` are whole subtrees"
        );
        assert_eq!(
            tangle_files(&members(&[".", "lib"]), &files),
            ["root.gd", "lib/a.gd"],
            "`.` is the root's own files"
        );
    }

    #[test]
    fn a_file_pair_is_compared_in_the_deepest_folder_holding_both() {
        assert_eq!(
            compared_at("app/magik/magik.gd", "app/magik/spells/fire.gd"),
            Some(Comparison {
                folder: "app/magik",
                from: "app/magik",
                to: "app/magik/spells"
            })
        );
        assert_eq!(
            compared_at("app/magik/spells/fire.gd", "app/menu.gd"),
            Some(Comparison {
                folder: "app",
                from: "app/magik",
                to: "app"
            })
        );
        assert_eq!(
            compared_at("main.gd", "game/rules.gd"),
            Some(Comparison {
                folder: "",
                from: ".",
                to: "game"
            })
        );
        assert_eq!(
            compared_at("app/x.gd", "apple/y.gd"),
            Some(Comparison {
                folder: "",
                from: "app",
                to: "apple"
            }),
            "a shared name prefix is no shared folder"
        );
        assert_eq!(compared_at("ui/a.gd", "ui/b.gd"), None, "same group");
        assert_eq!(
            compared_at("a.gd", "b.gd"),
            None,
            "both in the root's own files"
        );
        assert_eq!(compared_at("app/a.gd", "addons/lib/b.gd"), None);
    }
}
