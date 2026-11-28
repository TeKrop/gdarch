//! Inline allows and per-rule `exclude` (SPEC.md §8): which violations they
//! hide, and the warnings on the ones that hide nothing.
use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::path::PathBuf;

use crate::config::Config;
use crate::model::{
    Error, LineViews, MemberKind, Position, Project, Violation, Warning, is_external, is_inside,
};
use crate::rules::{Enabled, is_known, tangle_files};

/// The rules whose violations sit on a whole file, which only a header allow
/// covers (SPEC.md §8.1).
const FILE_LEVEL: [&str; 4] = [
    "fan-in",
    "fan-out",
    "public-interface",
    "script-inheritance-depth",
];

/// What an allow comment must look like, for the malformed-allow error.
const SYNTAX: &str = "expected `# gdarch:allow <id>[, <id>...] -- <reason>`";

/// One `# gdarch:allow` comment of a script.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Allow {
    path: String,
    /// The 1-based line of the comment.
    line: usize,
    /// Each rule ID with its 1-based column.
    ids: Vec<(String, usize)>,
    /// The code line the allow covers, if the file has one after it.
    covers: Option<usize>,
    /// Whether the comment sits in the file's header, before any code line,
    /// so it covers the file-level violations too.
    header: bool,
}

/// The inline allows of every project script. An addon's allows can only be
/// unused, since the engine drops its violations first, and the user can't
/// fix its code, so gdarch never reads them.
fn project_allows(project: &Project, config: &Config) -> Result<Vec<Allow>, Error> {
    let scripts = project.scripts.iter();
    let scripts = scripts.filter(|(path, _)| !is_external(path));
    let allows =
        scripts.map(|(path, script)| allows(path, &script.lines, |id| is_known(config, id)));
    let allows: Vec<Vec<Allow>> = allows.collect::<Result<_, _>>()?;
    Ok(allows.into_iter().flatten().collect())
}

/// The allows of the script at `path`, read from `lines`. A comment that
/// starts with `gdarch:allow` and doesn't parse, or that names an ID
/// `is_known` rejects, is a config error at the script.
pub(crate) fn allows(
    path: &str,
    lines: &LineViews,
    is_known: impl Fn(&str) -> bool,
) -> Result<Vec<Allow>, Error> {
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
    let mut allows = Vec::new();
    for (index, (raw_line, code_line)) in lines.raw.lines().zip(code_lines).enumerate() {
        let comment = raw_line
            .get(code_line.len()..)
            .unwrap_or_default()
            .trim_start();
        let Some(ids) = ids(path, index + 1, raw_line, comment, &is_known)? else {
            continue;
        };
        allows.push(Allow {
            path: path.to_string(),
            line: index + 1,
            ids,
            covers: covered_line(&code, index),
            header: index < first_code,
        });
    }
    Ok(allows)
}

/// The rule IDs of the allow `comment` ends `raw_line` with, the 1-based
/// `line` of the script at `path`, each with its 1-based column. `None` when
/// the comment is no allow, and a config error when it is a malformed one or
/// names an ID `is_known` rejects.
fn ids(
    path: &str,
    line: usize,
    raw_line: &str,
    comment: &str,
    is_known: &impl Fn(&str) -> bool,
) -> Result<Option<Vec<(String, usize)>>, Error> {
    let Some(parsed) = parse(comment) else {
        return Ok(None);
    };
    // The 1-based column of the byte `offset` of `comment`.
    let column = |offset: usize| {
        raw_line[..raw_line.len() - comment.len() + offset]
            .chars()
            .count()
            + 1
    };
    let error = |offset: usize, message: String| Error::Config {
        file: PathBuf::from(path),
        line,
        column: column(offset),
        message,
    };
    let ids = parsed.map_err(|message| error(0, message))?;
    if let Some(&(id, offset)) = ids.iter().find(|(id, _)| !is_known(id)) {
        return Err(error(
            offset,
            format!("unknown rule `{id}` in `gdarch:allow`"),
        ));
    }
    let ids = ids
        .iter()
        .map(|&(id, offset)| (id.to_string(), column(offset)));
    Ok(Some(ids.collect()))
}

/// The 1-based code line an allow on the 0-based line `index` covers: that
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

/// The violations inside `focus` that no rule's `exclude` and no allow of a
/// project script hides, applied in that order (SPEC.md §8.4), and a warning
/// per `exclude` entry or allow ID that hides nothing. The warnings follow
/// `focus` too (SPEC.md §11), and a rule that is off, so not in `rules`, gets
/// none.
///
/// # Errors
///
/// A config error at a malformed allow or one that names an unknown rule.
pub(crate) fn suppress(
    violations: Vec<Violation>,
    rules: &[Enabled],
    project: &Project,
    config: &Config,
    focus: &[String],
) -> Result<(Vec<Violation>, Vec<Warning>), Error> {
    let allows = project_allows(project, config)?;
    let by_id: BTreeMap<&str, &Enabled> = rules.iter().map(|rule| (rule.rule.id(), rule)).collect();
    let mut used_excludes = BTreeSet::new();
    let mut used_allows = BTreeSet::new();
    let mut kept = Vec::new();
    for violation in violations {
        let enabled = by_id.get(violation.rule.as_ref()).copied();
        let excluded = enabled.and_then(|enabled| excluding(&violation, enabled, project));
        if let Some(entries) = excluded {
            used_excludes.extend(
                entries
                    .into_iter()
                    .map(|entry| (violation.rule.to_string(), entry)),
            );
        } else if let Some(used) = covering(&violation, &allows) {
            used_allows.insert(used);
        } else if violation.touches(focus) {
            kept.push(violation);
        }
    }
    let mut warnings = unused_excludes(rules, &used_excludes, project, config, focus);
    warnings.extend(unused_allows(&allows, &by_id, &used_allows, focus));
    Ok((kept, warnings))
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
        let entries = enabled.exclude.iter().enumerate();
        let mut matching = entries.filter(|(_, glob)| glob.matches(path)).peekable();
        matching.peek()?;
        used.extend(matching.map(|(index, _)| index));
    }
    (!used.is_empty()).then_some(used)
}

/// The allow and ID index that covers `violation`, if one does: a header
/// allow for a file-level rule, else an allow on the violation's line. A
/// tangle has no line, so no allow covers it.
fn covering(violation: &Violation, allows: &[Allow]) -> Option<(usize, usize)> {
    let mut placed = allows
        .iter()
        .enumerate()
        .filter(|(_, allow)| covers(allow, violation));
    placed.find_map(|(index, allow)| {
        let id = allow
            .ids
            .iter()
            .position(|(id, _)| id == violation.rule.as_ref());
        id.map(|id| (index, id))
    })
}

/// Whether `allow` sits where it covers `violation`, whatever IDs it names.
fn covers(allow: &Allow, violation: &Violation) -> bool {
    if allow.path != violation.path {
        return false;
    }
    if FILE_LEVEL.contains(&violation.rule.as_ref()) {
        allow.header
    } else {
        // A tangle has no line, so this never covers one.
        violation.line.is_some() && allow.covers == violation.line
    }
}

/// A warning per `exclude` entry of `rules` not in `used`, as `(rule, entry
/// index)`, that matches a project file inside `focus`.
fn unused_excludes(
    rules: &[Enabled],
    used: &BTreeSet<(String, usize)>,
    project: &Project,
    config: &Config,
    focus: &[String],
) -> Vec<Warning> {
    let mut warnings = Vec::new();
    for enabled in rules {
        let id = enabled.rule.id();
        let entries = enabled.exclude.iter().enumerate();
        let unused = entries.filter(|&(index, _)| !used.contains(&(id.to_string(), index)));
        let shown = unused.filter(|(_, glob)| {
            focus.is_empty() || glob.files(project).any(|file| in_focus(file, focus))
        });
        warnings.extend(shown.map(|(_, glob)| {
            let message = format!("{id}: exclude entry `{}` excludes no violation", glob.text);
            config.warning(&enabled.exclude_span, message)
        }));
    }
    warnings
}

/// A warning per ID of `allows` not in `used`, as `(allow index, ID index)`,
/// in a script inside `focus`, skipping rules not in `by_id`, which are off.
fn unused_allows(
    allows: &[Allow],
    by_id: &BTreeMap<&str, &Enabled>,
    used: &BTreeSet<(usize, usize)>,
    focus: &[String],
) -> Vec<Warning> {
    let shown = allows.iter().enumerate();
    let shown = shown.filter(|(_, allow)| in_focus(&allow.path, focus));
    let ids = shown.flat_map(|(index, allow)| {
        let ids = allow.ids.iter().enumerate();
        ids.map(move |(id_index, (id, column))| (allow, (index, id_index), id, *column))
    });
    ids.filter(|&(_, at, id, _)| by_id.contains_key(id.as_str()) && !used.contains(&at))
        .map(|(allow, _, id, column)| Warning {
            path: PathBuf::from(&allow.path),
            position: Some(Position {
                line: allow.line,
                column,
            }),
            message: format!("`gdarch:allow {id}` covers no violation"),
        })
        .collect()
}

/// Whether the project path `path` lies inside `focus`, where no focus is the
/// whole project.
fn in_focus(path: &str, focus: &[String]) -> bool {
    focus.is_empty() || focus.iter().any(|focus_path| is_inside(path, focus_path))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The allows of `source`, where every rule ID but `unknown-rule` is known.
    fn allows_in(source: &str) -> Result<Vec<Allow>, Error> {
        let lines = crate::script::line_views(source);
        allows("a.gd", &lines, |id| id != "unknown-rule")
    }

    /// Each allow of `source` as `(line, covered line, header)`.
    fn placed(source: &str) -> Vec<(usize, Option<usize>, bool)> {
        let allows = allows_in(source).unwrap();
        allows
            .iter()
            .map(|a| (a.line, a.covers, a.header))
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
        let allows = allows_in(source).unwrap();
        let ids: Vec<&[(String, usize)]> = allows.iter().map(|a| a.ids.as_slice()).collect();
        assert_eq!(
            ids,
            [
                &[("a".to_string(), 27), ("b".to_string(), 30)][..],
                &[("c".to_string(), 25)][..],
            ]
        );
        assert_eq!(allows[1].covers, Some(2));
    }

    #[test]
    fn a_bad_allow_is_a_config_error_at_the_comment() {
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
                "x = 1 # gdarch:allow a, unknown-rule -- why",
                "a.gd:1:25: unknown rule `unknown-rule` in `gdarch:allow`",
            ),
        ];
        for (source, expected) in cases {
            let error = allows_in(source).unwrap_err().to_string();
            assert!(error.starts_with(expected), "{source:?} gave {error:?}");
        }
    }

    #[test]
    fn a_comment_that_only_mentions_gdarch_allow_is_no_allow() {
        let allows = allows_in("# see gdarch:allow in the docs\n## gdarch:allow\n").unwrap();
        assert_eq!(allows, []);
    }
}
