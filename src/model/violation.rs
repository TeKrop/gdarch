//! What a rule reports, and the counts of the summary.
use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BTreeMap;

use serde::Serialize;

use super::{Dependency, Span};

/// A violation's level, which a rule runs at. `Warn` sorts below `Error`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    test,
    derive(schemars::JsonSchema),
    schemars(rename_all = "snake_case")
)]
#[non_exhaustive]
pub enum Level {
    /// Reported, and never changes the exit code.
    Warn,
    /// Reported, and fails the run unless the baseline accepts it.
    #[default]
    Error,
}

impl Level {
    /// The word `[rules]` and presets write for the level.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
        }
    }

    /// The word the text formats print, and the GitHub annotation command.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warning",
        }
    }
}

/// The group a rule's page and the rules index file it under.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Coupling,
    Boundaries,
    NodeAccess,
    Signals,
}

impl Family {
    /// The family's name, as `--statistics` prints it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Coupling => "coupling",
            Self::Boundaries => "boundaries",
            Self::NodeAccess => "node access",
            Self::Signals => "signals",
        }
    }
}

/// What a tangle's members are.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberKind {
    #[default]
    File,
    /// A folder group of `folder-cycle` (SPEC.md §5.3), named by its folder,
    /// or `.` for the root's own files.
    FolderGroup,
}

/// The dependencies of a tangle from one of its members to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MemberPair {
    pub(crate) from: String,
    pub(crate) to: String,
    /// Indexes into the violation's `related`, ascending.
    pub(crate) related: Vec<usize>,
}

impl MemberPair {
    /// The pairs of a tangle, sorted, from the member pair of each of its
    /// `related` entries, in their order.
    pub(crate) fn group<'m>(of_related: impl IntoIterator<Item = (&'m str, &'m str)>) -> Vec<Self> {
        let mut pairs: BTreeMap<(&str, &str), Vec<usize>> = BTreeMap::new();
        for (index, pair) in of_related.into_iter().enumerate() {
            pairs.entry(pair).or_default().push(index);
        }
        let pairs = pairs.into_iter().map(|((from, to), related)| Self {
            from: from.to_string(),
            to: to.to_string(),
            related,
        });
        pairs.collect()
    }
}

/// One place where a rule's check fails.
#[derive(Debug, Default, Clone)]
pub(crate) struct Violation {
    pub(crate) rule: Cow<'static, str>,
    /// The engine sets it from the level config resolved for the rule.
    pub(crate) level: Level,
    pub(crate) path: String,
    /// The flagged token. `None` for a violation of a whole file or tangle.
    pub(crate) span: Option<Span>,
    pub(crate) message: String,
    /// The baseline entries this violation needs, each a `(path, key)` pair
    /// (SPEC.md §9.2). Most rules set one at `path`. A tangle sets one per
    /// inner file pair, from-file and to-file.
    pub(crate) key: Vec<(String, String)>,
    /// The measured value of a threshold rule, such as a file count. The
    /// baseline stores it (SPEC.md §9.3). `regular` prints only the first
    /// related entries of a violation with a value, since they can run to hundreds.
    pub(crate) value: Option<usize>,
    /// A tangle's members, sorted: files, or folder groups for `folder-cycle`.
    /// Empty for any other violation.
    pub(crate) members: Vec<String>,
    /// One shortest cycle through the members, the one `message` names, with
    /// its start at both ends. Empty for any violation but a tangle.
    pub(crate) cycle: Vec<String>,
    /// The `related` entries by ordered pair of members, sorted, each entry
    /// in exactly one. Empty for any violation but a tangle.
    pub(crate) pairs: Vec<MemberPair>,
    /// What `members` holds, which picks how the text formats show the tangle.
    pub(crate) member_kind: MemberKind,
    /// Other places the violation points to. For a tangle, every dependency
    /// inside it, sorted.
    pub(crate) related: Vec<Related>,
    /// Whether a built-in or a `[[forbid]]` rule found it. The engine sets
    /// it, so a rule leaves it at its default.
    pub(crate) origin: RuleOrigin,
}

/// Where the rule of a violation comes from, which decides whether it has a docs page.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RuleOrigin {
    /// A built-in, with a page on the docs site and in `gdarch rule`. It
    /// carries the part of the built-in's `Meta` the reporters read.
    BuiltIn(RuleInfo),
    /// A `[[forbid]]` project rule, which has no page. It is the default a
    /// rule leaves, and the engine (`lib.rs::violations`) overwrites it.
    #[default]
    Project,
    /// A stale baseline entry the reporters print as a violation. It is no
    /// rule and has no page.
    Baseline,
}

/// The part of a built-in's `Meta` the reporters read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RuleInfo {
    /// What the rule flags, which `sarif` gives as the rule's description.
    pub(crate) summary: &'static str,
    /// What is wrong and what it costs the reader, which `json` prints.
    pub(crate) problem: &'static str,
    /// How to fix a violation in one line, which `full` and `json` print.
    pub(crate) help: &'static str,
    /// The rule's family, which `--statistics` counts by.
    pub(crate) family: Family,
}

impl RuleOrigin {
    /// A built-in in `family` with `help`, for tests.
    #[cfg(test)]
    pub(crate) const fn built_in(family: Family, help: &'static str) -> Self {
        Self::BuiltIn(RuleInfo {
            summary: "A rule under test",
            problem: "The test needs a problem.",
            help,
            family,
        })
    }

    /// The built-in's info. `None` for a project rule and a stale entry.
    pub(crate) const fn info(self) -> Option<RuleInfo> {
        match self {
            Self::BuiltIn(info) => Some(info),
            Self::Project | Self::Baseline => None,
        }
    }

    /// Whether a built-in found the violation, so it has a docs page.
    pub(crate) const fn is_built_in(self) -> bool {
        matches!(self, Self::BuiltIn(_))
    }
}

impl Violation {
    /// The report order: path, span, rule, then message.
    pub(crate) fn cmp_report_order(&self, other: &Self) -> Ordering {
        (&self.path, self.span, &self.rule, &self.message).cmp(&(
            &other.path,
            other.span,
            &other.rule,
            &other.message,
        ))
    }

    /// The line of the flagged token. `None` for a whole file or tangle.
    pub(crate) fn line(&self) -> Option<usize> {
        self.span.map(|span| span.line)
    }

    /// Whether the violation's path or a related path lies inside `focus`,
    /// project paths to files or folders. An empty `focus` is the whole project.
    pub(crate) fn touches(&self, focus: &[String]) -> bool {
        let related = self.related.iter().map(|related| related.path.as_str());
        let mut paths = std::iter::once(self.path.as_str()).chain(related);
        focus.is_empty() || paths.any(|path| in_focus(path, focus))
    }
}

/// Whether the project path `path` lies inside one of the `focus` paths. An
/// empty `focus` is the whole project.
pub(crate) fn in_focus(path: &str, focus: &[String]) -> bool {
    focus.is_empty() || focus.iter().any(|focus_path| is_inside(path, focus_path))
}

/// Whether the project path `path` is `focus` or lies in the folder `focus`.
/// The empty `focus` is the root, which holds every path.
pub(crate) fn is_inside(path: &str, focus: &str) -> bool {
    focus.is_empty()
        || path
            .strip_prefix(focus)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[derive(Debug, Default, Clone)]
pub(crate) struct Related {
    pub(crate) path: String,
    pub(crate) line: usize,
    /// The file a related dependency points to. Reporters print it before
    /// `note`, which then holds only the mechanism.
    pub(crate) to: Option<String>,
    pub(crate) note: String,
}

impl Related {
    /// The dependency `d` as a related entry: its file and line, its target
    /// and its mechanism.
    pub(crate) fn dependency(d: &Dependency) -> Self {
        Self {
            path: d.from.clone(),
            line: d.span.line,
            to: Some(d.to.clone()),
            note: d.mechanism.as_str().to_string(),
        }
    }
}

/// The counts the two summary lines of the text output print, and the
/// `summary` of the `json` document.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
#[non_exhaustive]
pub struct Summary {
    /// Violations at `error` level the baseline doesn't accept.
    pub errors: usize,
    /// Violations at `warn` level the baseline doesn't accept, hidden ones too.
    pub warnings: usize,
    /// Violations the baseline doesn't accept that `--min-level` leaves out
    /// of the report.
    pub hidden: usize,
    /// Violations the baseline hides.
    pub baselined: usize,
    /// Project files analyzed: the sum of `gd`, `tscn` and `tres`.
    pub files: usize,
    /// `.gd` scripts analyzed.
    pub gd: usize,
    /// `.tscn` scenes analyzed.
    pub tscn: usize,
    /// `.tres` resources analyzed.
    pub tres: usize,
    /// Scripts, scenes and resources that failed to parse, whose facts are partial.
    pub unparsed: usize,
    /// References whose target gdarch couldn't resolve.
    pub unresolved: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_violation_touches_the_focus_through_its_path_or_a_related_path() {
        let violation = Violation {
            path: "game/board.gd".to_string(),
            related: vec![Related {
                path: "ui/hud.gd".to_string(),
                ..Related::default()
            }],
            ..Violation::default()
        };
        let touches = |focus: &[&str]| {
            let focus: Vec<String> = focus.iter().map(ToString::to_string).collect();
            violation.touches(&focus)
        };
        assert!(touches(&[]), "no focus is the whole project");
        assert!(touches(&[""]), "the root is the whole project");
        assert!(touches(&["game/board.gd"]));
        assert!(touches(&["game"]));
        assert!(touches(&["ui"]), "a related path counts");
        assert!(touches(&["other.gd", "ui/hud.gd"]));
        assert!(!touches(&["game/b"]), "a focus path ends at a `/`");
        assert!(!touches(&["game/board"]));
        assert!(!touches(&["other.gd"]));
    }
}
