//! `full`: rustc-style snippets with carets. A violation with no snippet
//! keeps the same title and `-->` line, then prints every related entry, so
//! a tangle lists every dependency inside it. A folder tangle groups them by
//! folder dependency.
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;
use std::ptr;

use annotate_snippets::{AnnotationKind, Element, Group, Origin, Renderer, Snippet, Title};

use super::note;
use super::regular::{
    cycle_hops, folder_cycle_hops, folder_dependencies, folder_dependency_line, related_line,
};
use super::style::{self, COLON, PLAIN};
use crate::model::{Level, MemberKind, Related, Violation};

/// Each violation, its snippet read from `file_texts` by project path, and
/// every path shown with `root_from_cwd` before it.
pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    file_texts: &BTreeMap<String, String>,
    root_from_cwd: &str,
) -> fmt::Result {
    let renderer = Renderer::styled()
        .error(style::level(Level::Error))
        .warning(style::level(Level::Warn))
        .line_num(COLON);
    for violation in violations {
        if let Some(group) = snippet(violation, file_texts, root_from_cwd) {
            writeln!(out, "{}\n", renderer.render(&[group]))?;
            continue;
        }
        let origin = origin(violation, root_from_cwd);
        writeln!(out, "{}", renderer.render(&[origin]))?;
        related_lines(out, violation, root_from_cwd)?;
        writeln!(out)?;
    }
    Ok(())
}

/// Every related entry of a violation with no snippet, the hops of one
/// shortest cycle first, so the cycle reads in order, then the rest in sort
/// order. A `folder-cycle` violation shows each folder dependency, then its
/// file dependencies indented below it.
fn related_lines(
    out: &mut impl fmt::Write,
    violation: &Violation,
    root_from_cwd: &str,
) -> fmt::Result {
    if violation.member_kind == MemberKind::File {
        let hops = cycle_hops(violation);
        let rest = violation.related.iter().filter(|related| {
            // Two dependencies can share a path, a line and a target, so compare addresses.
            !hops.iter().any(|hop| ptr::eq(*hop, *related))
        });
        for related in hops.iter().copied().chain(rest) {
            related_line(out, related, root_from_cwd)?;
        }
        return Ok(());
    }
    let mut folder_dependencies = folder_dependencies(violation);
    let hops = folder_cycle_hops(&violation.path, &folder_dependencies);
    let on_cycle: Vec<_> = hops
        .iter()
        .filter_map(|hop| Some((*hop, folder_dependencies.remove(hop)?)))
        .collect();
    for (hop, related) in on_cycle.into_iter().chain(folder_dependencies) {
        folder_dependency_line(out, hop, &related, root_from_cwd)?;
        for related in related {
            write!(out, "    ")?;
            related_line(out, related, root_from_cwd)?;
        }
    }
    Ok(())
}

/// The violation as a snippet with a caret at its line and column, or under
/// its code with no column, and each related entry as a labeled line. `None`
/// when the violation has no line or its line isn't in `file_texts`.
fn snippet<'a>(
    violation: &'a Violation,
    file_texts: &'a BTreeMap<String, String>,
    root_from_cwd: &str,
) -> Option<Group<'a>> {
    let text = file_texts.get(&violation.path)?;
    let line = line_span(text, violation.line?)?;
    let at = caret(&text[line.clone()], violation.column);
    let primary = Snippet::source(text.as_str())
        .path(format!("{root_from_cwd}{}", violation.path))
        .annotation(AnnotationKind::Primary.span(line.start + at.start..line.start + at.end));
    let group = title(violation).element(primary);
    let related = violation
        .related
        .iter()
        .map(|related| related_element(related, file_texts, root_from_cwd));
    Some(group.elements(related))
}

/// The `error[rule-id]: message` title of a violation's group.
fn title(violation: &Violation) -> Title<'_> {
    let level = match violation.level {
        Level::Error => annotate_snippets::Level::ERROR,
        Level::Warn => annotate_snippets::Level::WARNING,
    };
    level
        .primary_title(violation.message.as_str())
        .id(violation.rule.as_ref())
}

/// The title and ` --> path:line` of a violation with no snippet, so its
/// header has the shape of one with a snippet.
fn origin<'a>(violation: &'a Violation, root_from_cwd: &str) -> Group<'a> {
    let origin = Origin::path(format!("{root_from_cwd}{}", violation.path));
    let origin = match violation.line {
        Some(line) => origin.line(line),
        None => origin,
    };
    title(violation).element(origin)
}

/// A related entry as its labeled line, or as a note when its line isn't in
/// `file_texts`.
fn related_element<'a>(
    related: &'a Related,
    file_texts: &'a BTreeMap<String, String>,
    root_from_cwd: &str,
) -> Element<'a> {
    let span = file_texts
        .get(&related.path)
        .and_then(|text| Some((text, line_span(text, related.line)?)));
    let Some((text, span)) = span else {
        let text = format!(
            "{root_from_cwd}{}:{} {}",
            related.path,
            related.line,
            note(related, root_from_cwd, PLAIN)
        );
        return annotate_snippets::Level::NOTE.message(text).into();
    };
    Snippet::source(text.as_str())
        .path(format!("{root_from_cwd}{}", related.path))
        .annotation(
            AnnotationKind::Context
                .span(span)
                .label(note(related, root_from_cwd, PLAIN)),
        )
        .into()
}

/// The byte range of 1-based `line` in `text`, without its line break.
/// `None` past the last line.
fn line_span(text: &str, line: usize) -> Option<Range<usize>> {
    let mut start = 0;
    for (number, row) in (1..).zip(text.split_inclusive('\n')) {
        let end = start + row.trim_end_matches(['\n', '\r']).len();
        if number == line {
            return Some(start..end);
        }
        start += row.len();
    }
    None
}

/// The byte range of the character at 1-based `column` in `line`, empty at
/// the end of the line. With no column, the line without its leading and
/// trailing blanks, so the underline doesn't sit under the indentation.
fn caret(line: &str, column: Option<usize>) -> Range<usize> {
    let Some(column) = column else {
        let start = line.len() - line.trim_start().len();
        return start..line.trim_end().len().max(start);
    };
    line.char_indices()
        .nth(column.saturating_sub(1))
        .map_or(line.len()..line.len(), |(at, char)| {
            at..at + char.len_utf8()
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_violation_with_no_snippet_gets_the_same_header_shape() {
        let violation = Violation {
            rule: "dependency-cycle".into(),
            level: Level::Error,
            path: "a.gd".to_string(),
            message: "2 files depend on each other through 2 dependencies".to_string(),
            related: vec![Related {
                path: "a.gd".to_string(),
                line: 2,
                to: Some("b.gd".to_string()),
                note: "preload".to_string(),
            }],
            ..Violation::default()
        };
        let mut out = String::new();
        write(&mut out, &[violation], &BTreeMap::new(), "").unwrap();
        let plain = anstream::adapter::strip_str(&out).to_string();
        assert_eq!(
            plain,
            "error[dependency-cycle]: 2 files depend on each other through 2 dependencies\n--> a.gd\n    a.gd:2 -> b.gd (preload)\n\n"
        );
    }

    #[test]
    fn with_no_column_the_caret_skips_the_blanks_around_the_code() {
        assert_eq!(caret("\tfind_child(\"A\")  ", None), 1..16);
        assert_eq!(caret(" \t ", None), 3..3);
    }

    #[test]
    fn a_violation_with_a_line_gets_a_caret_and_its_related_lines() {
        let violation = Violation {
            rule: "upward-node-access".into(),
            level: Level::Error,
            path: "hud.gd".to_string(),
            line: Some(2),
            column: Some(5),
            message: "hud.gd reaches its parent".to_string(),
            key: Vec::new(),
            value: None,
            members: Vec::new(),
            member_kind: MemberKind::File,
            related: vec![Related {
                path: "main.tscn".to_string(),
                line: 1,
                to: Some("hud.gd".to_string()),
                note: "instances".to_string(),
            }],
            ..Violation::default()
        };
        let file_texts = BTreeMap::from([
            (
                "hud.gd".to_string(),
                "extends Node\n# é\tget_parent()\n".to_string(),
            ),
            (
                "main.tscn".to_string(),
                "[node name=\"Main\"]\n".to_string(),
            ),
        ]);
        let mut out = String::new();
        write(&mut out, &[violation], &file_texts, "").unwrap();
        assert!(
            out.starts_with("\x1b[1m\x1b[91merror[upward-node-access]\x1b[0m"),
            "{out:?}"
        );
        assert!(out.contains("\x1b[36m--> \x1b[0mhud.gd:2:5"), "{out:?}");
        insta::assert_snapshot!(anstream::adapter::strip_str(&out).to_string());
    }
}
