//! Suppressions, the inline `# gdarch:allow` comments, and exclusions, each
//! rule's `exclude` (SPEC.md §8): which violations they hide, and the
//! warnings on the ones that hide nothing.
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::path::PathBuf;

use crate::config::Config;
use crate::model::{
    LineViews, MemberKind, Position, Project, Violation, Warning, in_focus, is_external,
};
use crate::rules::{Enabled, Scope, known_ids, tangle_files};

/// What an allow comment must look like, for the malformed-allow warning.
const SYNTAX: &str = "expected `# gdarch:allow <id>[, <id>...] -- <reason>`";

/// One suppression: a `# gdarch:allow` comment of a script.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Suppression {
    path: String,
    /// The 1-based line of the comment.
    line: usize,
    ids: Vec<AllowedId>,
    /// The 1-based code line the suppression covers, if the file has one after it.
    covered_line: Option<usize>,
    /// Whether the comment sits in the file's header, before any code line,
    /// so it covers the file-level violations too.
    header: bool,
}

/// One rule ID a suppression names.
#[derive(Debug, PartialEq, Eq)]
struct AllowedId {
    id: String,
    /// 1-based.
    column: usize,
}

/// The suppressions of every project script, and a warning on each bad one.
/// An addon's can only be unused, since the engine drops its violations
/// first, and the user can't fix its code, so gdarch never reads them.
fn project_suppressions(project: &Project, config: &Config) -> (Vec<Suppression>, Vec<Warning>) {
    let known = known_ids(config);
    let scripts = project.scripts.iter();
    let scripts = scripts.filter(|(path, _)| !is_external(path));
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    for (path, script) in scripts {
        let (suppressions, bad) = suppressions(path, &script.lines, |id| known.contains(id));
        found.extend(suppressions);
        warnings.extend(bad);
    }
    (found, warnings)
}

/// The suppressions of the script at `path`, read from `lines`, and a
/// warning at each comment that starts with `gdarch:allow` and doesn't parse,
/// which allows nothing, or at each ID `is_known` rejects, which the comment
/// then leaves out. A typo hides no other result, as ruff does with `# noqa`.
fn suppressions(
    path: &str,
    lines: &LineViews,
    is_known: impl Fn(&str) -> bool,
) -> (Vec<Suppression>, Vec<Warning>) {
    // A comment runs to the end of its line, so the code view of a line is a
    // prefix of the raw line, and what follows it is the comment.
    let code: Vec<bool> = lines
        .code
        .lines()
        .map(|line| !line.trim().is_empty())
        .collect();
    let first_code = code
        .iter()
        .position(|&is_code| is_code)
        .unwrap_or(usize::MAX);
    // A last line that holds only a comment has no code line at all.
    let code_lines = lines.code.lines().chain(iter::repeat(""));
    let mut found = Vec::new();
    let mut warnings = Vec::new();
    for (index, (raw_line, code_line)) in lines.raw.lines().zip(code_lines).enumerate() {
        let comment = raw_line
            .get(code_line.len()..)
            .unwrap_or_default()
            .trim_start();
        let Some(parsed) = parse_ids(path, index + 1, raw_line, comment, &is_known) else {
            continue;
        };
        warnings.extend(parsed.warnings);
        if parsed.ids.is_empty() {
            continue;
        }
        found.push(Suppression {
            path: path.to_string(),
            line: index + 1,
            ids: parsed.ids,
            covered_line: covered_line(&code, index),
            header: index < first_code,
        });
    }
    (found, warnings)
}

/// The IDs an allow comment allows, and a warning per problem that took an
/// ID or the whole comment out.
struct ParsedIds {
    ids: Vec<AllowedId>,
    warnings: Vec<Warning>,
}

impl ParsedIds {
    /// A malformed allow, which allows nothing and gives one `warning`.
    fn malformed(warning: Warning) -> Self {
        Self {
            ids: Vec::new(),
            warnings: vec![warning],
        }
    }
}

/// The rule IDs of the suppression `comment` ends `raw_line` with, the 1-based
/// `line` of the script at `path`, each with its 1-based column. `None` when
/// the comment is no allow. A malformed one has no ID and one warning, and an
/// ID `is_known` rejects is left out with a warning.
fn parse_ids(
    path: &str,
    line: usize,
    raw_line: &str,
    comment: &str,
    is_known: &impl Fn(&str) -> bool,
) -> Option<ParsedIds> {
    let parsed = parse(comment)?;
    // The 1-based column of the byte `offset` of `comment`.
    let column = |offset: usize| {
        raw_line[..raw_line.len() - comment.len() + offset]
            .chars()
            .count()
            + 1
    };
    let warning = |offset: usize, message: String| Warning {
        path: PathBuf::from(path),
        is_project_path: true,
        position: Some(Position {
            line,
            column: column(offset),
        }),
        message,
    };
    let ids = match parsed {
        Ok(ids) => ids,
        Err(message) => return Some(ParsedIds::malformed(warning(0, message))),
    };
    let (known, unknown): (Vec<_>, Vec<_>) = ids.into_iter().partition(|(id, _)| is_known(id));
    let warnings = unknown
        .into_iter()
        .map(|(id, offset)| warning(offset, format!("unknown rule `{id}` in `gdarch:allow`")));
    let ids = known.into_iter().map(|(id, offset)| AllowedId {
        id: id.to_string(),
        column: column(offset),
    });
    Some(ParsedIds {
        ids: ids.collect(),
        warnings: warnings.collect(),
    })
}

/// The 1-based code line a suppression on the 0-based line `index` covers: that
/// line when it holds code, else the next line that does. `code` says which
/// lines hold code.
fn covered_line(code: &[bool], index: usize) -> Option<usize> {
    let mut after = code.iter().enumerate().skip(index);
    after
        .find(|&(_, &is_code)| is_code)
        .map(|(line, _)| line + 1)
}

/// The rule IDs of `comment` with their byte offsets in it, `None` when it is
/// no allow, or why it is a malformed one. `comment` starts at its `#`.
fn parse(comment: &str) -> Option<Result<Vec<(&str, usize)>, String>> {
    // A `##` doc comment is never an allow.
    let body = comment
        .strip_prefix('#')
        .filter(|body| !body.starts_with('#'))?;
    let rest = body.trim_start().strip_prefix("gdarch:allow")?;
    let rest_at = comment.len() - rest.len();
    if !rest.starts_with(char::is_whitespace) {
        return Some(Err(format!("malformed `gdarch:allow`, {SYNTAX}")));
    }
    let Some((ids, reason)) = rest.split_once("--") else {
        return Some(Err(format!("`gdarch:allow` has no reason, {SYNTAX}")));
    };
    if reason.trim().is_empty() {
        return Some(Err(format!("`gdarch:allow` has an empty reason, {SYNTAX}")));
    }
    let mut parsed = Vec::new();
    let mut at = rest_at;
    for id in ids.split(',') {
        let trimmed = id.trim();
        if trimmed.is_empty() || trimmed.contains(char::is_whitespace) {
            return Some(Err(format!("malformed `gdarch:allow`, {SYNTAX}")));
        }
        parsed.push((trimmed, at + (id.len() - id.trim_start().len())));
        at += id.len() + 1;
    }
    Some(Ok(parsed))
}

/// The violations that no rule's `exclude` and no allow of a project
/// script's suppression hides, applied in that order (SPEC.md §8.4), and a warning
/// per `exclude` entry or allow ID that hides nothing. Only the warnings
/// follow `focus` (SPEC.md §11), and a rule that is off, so not in `rules`, gets
/// none. The warnings on bad allows come first and cover the whole project.
pub(crate) fn apply(
    violations: Vec<Violation>,
    rules: &[Enabled],
    project: &Project,
    config: &Config,
    focus: &[String],
) -> (Vec<Violation>, Vec<Warning>) {
    let (suppressions, mut warnings) = project_suppressions(project, config);
    let by_id: BTreeMap<&str, &Enabled> = rules.iter().map(|rule| (rule.rule.id(), rule)).collect();
    let mut used_excludes = BTreeSet::new();
    let mut used_suppressions = BTreeSet::new();
    let mut kept = Vec::new();
    for violation in violations {
        // Every violation comes from a rule that runs.
        let enabled = by_id[violation.rule.as_ref()];
        if let Some(entries) = excluding(&violation, enabled, project) {
            let id = enabled.rule.id();
            used_excludes.extend(entries.into_iter().map(|entry| (id, entry)));
        } else if let Some(used) = covering(&violation, enabled.scope, &suppressions) {
            used_suppressions.insert(used);
        } else {
            kept.push(violation);
        }
    }
    warnings.extend(unused_excludes(
        rules,
        &used_excludes,
        project,
        config,
        focus,
    ));
    warnings.extend(unused_suppressions(
        &suppressions,
        &by_id,
        &used_suppressions,
        focus,
    ));
    (kept, warnings)
}

/// The indices of `enabled`'s `exclude` entries that match a path `violation`
/// names, when every such path matches one, else `None`. A tangle names its
/// members, and a folder group stands for each project file in it (SPEC.md §8.2).
fn excluding(
    violation: &Violation,
    enabled: &Enabled,
    project: &Project,
) -> Option<BTreeSet<usize>> {
    let named: Vec<&str> = match violation.member_kind {
        _ if violation.members.is_empty() => vec![violation.path.as_str()],
        MemberKind::File => violation.members.iter().map(String::as_str).collect(),
        MemberKind::FolderGroup => tangle_files(&violation.members, &project.files),
    };
    let mut used = BTreeSet::new();
    for path in named {
        let entries = enabled.exclude.globs.iter().enumerate();
        let mut matching = entries.filter(|(_, glob)| glob.matches(path)).peekable();
        matching.peek()?;
        used.extend(matching.map(|(index, _)| index));
    }
    (!used.is_empty()).then_some(used)
}

/// The suppression and ID index that covers `violation`, whose rule's
/// violations sit at `scope`, if one does.
fn covering(
    violation: &Violation,
    scope: Scope,
    suppressions: &[Suppression],
) -> Option<(usize, usize)> {
    let mut placed = suppressions
        .iter()
        .enumerate()
        .filter(|(_, suppression)| sits_over(suppression, violation, scope));
    placed.find_map(|(index, suppression)| {
        let mut ids = suppression.ids.iter();
        let id = ids.position(|named| named.id == violation.rule.as_ref());
        id.map(|id| (index, id))
    })
}

/// Whether `suppression` sits where it covers `violation`, whatever IDs it
/// names: in the header for a file-level rule, over the violation's line for
/// a line rule, and never for a tangle (SPEC.md §8.1).
fn sits_over(suppression: &Suppression, violation: &Violation, scope: Scope) -> bool {
    let placed = match scope {
        Scope::Line => violation.span.is_some() && suppression.covered_line == violation.line(),
        Scope::File => suppression.header,
        Scope::Tangle => false,
    };
    placed && suppression.path == violation.path
}

/// A warning per `exclude` entry of `rules` not in `used`, as `(rule, entry
/// index)`, that matches a project file inside `focus`.
fn unused_excludes(
    rules: &[Enabled],
    used: &BTreeSet<(&str, usize)>,
    project: &Project,
    config: &Config,
    focus: &[String],
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for enabled in rules {
        let id = enabled.rule.id();
        let entries = enabled.exclude.globs.iter().enumerate();
        let unused = entries.filter(|&(index, _)| !used.contains(&(id, index)));
        // With no focus, an entry that matches no file warns too.
        let shown = unused.filter(|(_, glob)| {
            focus.is_empty() || glob.files(&project.files).any(|file| in_focus(file, focus))
        });
        warnings.extend(shown.map(|(_, glob)| {
            let message = format!("{id}: exclude entry `{}` excludes no violation", glob.text);
            config.warning(&enabled.exclude.span, message)
        }));
    }
    warnings
}

/// A warning per ID of `suppressions` not in `used`, as `(suppression index,
/// ID index)`, in a script inside `focus`, skipping rules not in `by_id`,
/// which are off.
fn unused_suppressions(
    suppressions: &[Suppression],
    by_id: &BTreeMap<&str, &Enabled>,
    used: &BTreeSet<(usize, usize)>,
    focus: &[String],
) -> Vec<Warning> {
    let shown = suppressions.iter().enumerate();
    let shown = shown.filter(|(_, suppression)| in_focus(&suppression.path, focus));
    let ids = shown.flat_map(|(index, suppression)| {
        let ids = suppression.ids.iter().enumerate();
        ids.map(move |(id_index, named)| (suppression, (index, id_index), named))
    });
    ids.filter(|&(_, at, named)| by_id.contains_key(named.id.as_str()) && !used.contains(&at))
        .map(|(suppression, _, named)| Warning {
            path: PathBuf::from(&suppression.path),
            is_project_path: true,
            position: Some(Position {
                line: suppression.line,
                column: named.column,
            }),
            message: format!("`gdarch:allow {}` covers no violation", named.id),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The suppressions of `source`, where every rule ID but `unknown-rule`
    /// is known, and the warnings on its bad ones.
    fn allows_in(source: &str) -> (Vec<Suppression>, Vec<Warning>) {
        let lines = crate::script::line_views(source);
        suppressions("a.gd", &lines, |id| id != "unknown-rule")
    }

    /// Each allow of `source` as `(line, covered line, header)`.
    fn placed(source: &str) -> Vec<(usize, Option<usize>, bool)> {
        let (allows, _) = allows_in(source);
        allows
            .iter()
            .map(|a| (a.line, a.covered_line, a.header))
            .collect()
    }

    #[test]
    fn an_own_line_allow_covers_the_next_code_line_and_a_trailing_one_its_own() {
        let source = "\
# gdarch:allow fan-in -- header
extends Node

func f():
\t# gdarch:allow a -- own line
\t# a comment

\tprint(1)
\tprint(2)  # gdarch:allow b -- trailing
\t## gdarch:allow c -- a doc comment is never an allow
\tprint(\"# gdarch:allow d -- inside a string\")
# gdarch:allow e -- covers nothing
";
        assert_eq!(
            placed(source),
            [
                (1, Some(2), true),
                (5, Some(8), false),
                (9, Some(9), false),
                (12, None, false),
            ]
        );
    }

    #[test]
    fn allows_read_crlf_files_and_columns_of_each_id() {
        let source =
            "var a = 1  # gdarch:allow a, b -- two\r\nvar é = 2 #gdarch:allow c -- tight\r\n";
        let (allows, _) = allows_in(source);
        let ids: Vec<Vec<(&str, usize)>> = allows
            .iter()
            .map(|a| {
                a.ids
                    .iter()
                    .map(|named| (named.id.as_str(), named.column))
                    .collect()
            })
            .collect();
        assert_eq!(ids, [vec![("a", 27), ("b", 30)], vec![("c", 25)]]);
        assert_eq!(allows[1].covered_line, Some(2));
    }

    #[test]
    fn a_bad_allow_warns_at_the_comment_and_allows_nothing() {
        let cases = [
            ("# gdarch:allow a", "a.gd:1:1: `gdarch:allow` has no reason"),
            (
                "# gdarch:allow a --  ",
                "a.gd:1:1: `gdarch:allow` has an empty reason",
            ),
            (
                "# gdarch:allow -- why",
                "a.gd:1:1: malformed `gdarch:allow`",
            ),
            (
                "# gdarch:allow a b -- why",
                "a.gd:1:1: malformed `gdarch:allow`",
            ),
            (
                "# gdarch:allow a,, b -- why",
                "a.gd:1:1: malformed `gdarch:allow`",
            ),
            (
                "# gdarch:allowed a -- why",
                "a.gd:1:1: malformed `gdarch:allow`",
            ),
            (
                "x = 1 # gdarch:allow unknown-rule -- why",
                "a.gd:1:22: unknown rule `unknown-rule` in `gdarch:allow`",
            ),
        ];
        for (source, expected) in cases {
            let (allows, warnings) = allows_in(source);
            assert_eq!(allows, [], "{source:?} still allows");
            let warning = warnings.first().map(ToString::to_string);
            assert!(
                warning.as_ref().is_some_and(|w| w.starts_with(expected)),
                "{source:?} gave {warning:?}"
            );
        }
    }

    #[test]
    fn an_unknown_id_allows_nothing_and_the_known_ones_still_allow() {
        let (allows, warnings) = allows_in("x = 1 # gdarch:allow a, unknown-rule -- why");
        let ids: Vec<&str> = allows[0]
            .ids
            .iter()
            .map(|named| named.id.as_str())
            .collect();
        assert_eq!(ids, ["a"]);
        assert_eq!(
            warnings.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["a.gd:1:25: unknown rule `unknown-rule` in `gdarch:allow`"]
        );
    }

    #[test]
    fn a_comment_that_only_mentions_gdarch_allow_is_no_allow() {
        let (allows, warnings) = allows_in("# see gdarch:allow in the docs\n## gdarch:allow\n");
        assert_eq!((allows, warnings), (vec![], vec![]));
    }
}
