//! `full`: rustc-style snippets with carets. A violation with no snippet
//! keeps the same title and `-->` line, then prints every related entry, so
//! a tangle lists every dependency inside it. A folder tangle groups them by
//! folder dependency.
use std::collections::BTreeMap;
use std::fmt;
use std::iter;
use std::ops::Range;
use std::ptr;

use annotate_snippets::{AnnotationKind, Element, Group, Origin, Renderer, Snippet, Title};

use super::note;
use super::regular::{
    cycle_hops, folder_cycle_hops, folder_dependencies, folder_dependency_line, related_line,
};
use super::style::{self, COLON, PLAIN};
use crate::model::{Level, MemberKind, Related, Span, Violation};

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
            let groups: Vec<_> = iter::once(group).chain(help(violation)).collect();
            writeln!(out, "{}\n", renderer.render(&groups))?;
            continue;
        }
        let origin = origin(violation, root_from_cwd);
        writeln!(out, "{}", renderer.render(&[origin]))?;
        related_lines(out, violation, root_from_cwd)?;
        // After the related lines, which annotate-snippets doesn't render here.
        if let Some(help) = help(violation) {
            writeln!(out, "{}", renderer.render(&[help]))?;
        }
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

/// The violation as a snippet with a caret under its token, and each related
/// entry as a labeled line. `None` when the violation has no span or its
/// line isn't in `file_texts`.
fn snippet<'a>(
    violation: &'a Violation,
    file_texts: &'a BTreeMap<String, String>,
    root_from_cwd: &str,
) -> Option<Group<'a>> {
    let text = file_texts.get(&violation.path)?;
    let at = caret(text, violation.span?)?;
    let primary = Snippet::source(text.as_str())
        .path(format!("{root_from_cwd}{}", violation.path))
        .annotation(AnnotationKind::Primary.span(at));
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

/// The `help: text` line of a violation whose rule has a help, as ruff prints it.
fn help(violation: &Violation) -> Option<Group<'static>> {
    violation
        .origin
        .info()
        .map(|info| Group::with_title(annotate_snippets::Level::HELP.secondary_title(info.help)))
}

/// The title and ` --> path:line` of a violation with no snippet, so its
/// header has the shape of one with a snippet.
fn origin<'a>(violation: &'a Violation, root_from_cwd: &str) -> Group<'a> {
    let origin = Origin::path(format!("{root_from_cwd}{}", violation.path));
    let origin = match violation.line() {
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

/// The byte range of `span` in `text`. `None` when its start line isn't
/// in `text`. An end past its line, or past the text, stops there.
fn caret(text: &str, span: Span) -> Option<Range<usize>> {
    let start = offset(text, span.line, span.column)?;
    let end = offset(text, span.end_line, span.end_column).unwrap_or(text.len());
    Some(start..end.max(start))
}

/// The byte offset of 1-based `column` on 1-based `line` of `text`, the
/// line's end when the column is past it. `None` past the last line.
fn offset(text: &str, line: usize, column: usize) -> Option<usize> {
    let line = line_span(text, line)?;
    let chars = text[line.clone()].char_indices();
    let at = chars.map(|(at, _)| at).nth(column.saturating_sub(1));
    Some(line.start + at.unwrap_or(line.len()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Family, RuleOrigin};
    use std::slice;

    use crate::output::escape::without_c1;
    use crate::output::plain;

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
        let text = plain(&out);
        assert_eq!(
            text,
            "error[dependency-cycle]: 2 files depend on each other through 2 dependencies\n--> a.gd\n    a.gd:2 -> b.gd (preload)\n\n"
        );
    }

    /// `violation` in `full`, plain, with `line` as line 2 of its file, C1 replaced.
    fn render_line(violation: &Violation, line: &str) -> String {
        let text = format!("extends Node\n{line}\n");
        let texts = BTreeMap::from([(violation.path.clone(), text)]);
        let mut out = String::new();
        write(
            &mut out,
            slice::from_ref(violation),
            &without_c1(&texts),
            "",
        )
        .unwrap();
        plain(&out)
    }

    #[test]
    fn a_c1_character_in_a_snippet_line_becomes_u_fffd_in_the_same_column() {
        let violation = Violation {
            rule: "upward-node-access".into(),
            path: "hud.gd".to_string(),
            span: Some(Span {
                line: 2,
                column: 7,
                end_line: 2,
                end_column: 19,
            }),
            ..Violation::default()
        };
        let with_c1 = render_line(&violation, "\"\u{9b}\" + get_parent()");
        assert!(!with_c1.contains('\u{9b}'), "{with_c1:?}");
        // The caret sits under the same columns as with a plain char.
        let with_x = render_line(&violation, "\"x\" + get_parent()");
        assert_eq!(with_c1.replace('\u{fffd}', "x"), with_x);
        assert!(with_x.contains("\n  |       ^^^^^^^^^^^^\n"), "{with_x:?}");
    }

    #[test]
    fn a_violation_with_a_snippet_ends_with_its_help_line() {
        let violation = Violation {
            rule: "upward-node-access".into(),
            level: Level::Error,
            path: "hud.gd".to_string(),
            span: Some(Span::on_line(2)),
            message: "hud.gd reaches its parent".to_string(),
            origin: RuleOrigin::built_in(
                Family::NodeAccess,
                "Emit a signal the parent connects to",
            ),
            ..Violation::default()
        };
        let file_texts = BTreeMap::from([(
            "hud.gd".to_string(),
            "extends Node\nget_parent()\n".to_string(),
        )]);
        let mut out = String::new();
        write(&mut out, &[violation], &file_texts, "").unwrap();
        let text = plain(&out);
        assert!(
            text.ends_with("  |\nhelp: Emit a signal the parent connects to\n\n"),
            "{text:?}"
        );
    }

    #[test]
    fn a_violation_with_no_snippet_ends_with_its_help_line() {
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
            origin: RuleOrigin::built_in(
                Family::Coupling,
                "Move what both files share into a third file",
            ),
            ..Violation::default()
        };
        let mut out = String::new();
        write(&mut out, &[violation], &BTreeMap::new(), "").unwrap();
        let text = plain(&out);
        assert!(
            text.ends_with(
                "    a.gd:2 -> b.gd (preload)\nhelp: Move what both files share into a third file\n\n"
            ),
            "{text:?}"
        );
    }

    #[test]
    fn the_caret_underlines_the_token_by_characters() {
        let text = "extends Node\n\t# é get_parent()\n";
        let span = Span {
            line: 2,
            column: 6,
            end_line: 2,
            end_column: 18,
        };
        assert_eq!(&text[caret(text, span).unwrap()], "get_parent()");
    }

    #[test]
    fn a_caret_over_several_lines_ends_on_the_last_one() {
        let text = "a(\n  b)\nc\n";
        let span = Span {
            line: 1,
            column: 1,
            end_line: 2,
            end_column: 5,
        };
        assert_eq!(&text[caret(text, span).unwrap()], "a(\n  b)");
    }

    #[test]
    fn a_violation_with_a_line_gets_a_caret_and_its_related_lines() {
        let violation = Violation {
            rule: "upward-node-access".into(),
            level: Level::Error,
            path: "hud.gd".to_string(),
            span: Some(Span {
                column: 5,
                end_column: 17,
                ..Span::on_line(2)
            }),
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
        insta::assert_snapshot!(plain(&out));
    }
}
