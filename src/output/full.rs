//! `full`: rustc-style snippets with carets. A violation with no line prints
//! its concise header, then every related entry, so a tangle lists every
//! dependency inside it.
use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use annotate_snippets::renderer::{AnsiColor, Color, Effects, Style};
use annotate_snippets::{AnnotationKind, Element, Group, Renderer, Snippet};

use super::concise::{header, related_line};
use crate::model::{Level, Related, Violation};

pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    sources: &BTreeMap<String, String>,
) -> fmt::Result {
    let renderer = Renderer::styled();
    for violation in violations {
        if let Some(group) = snippet(violation, sources) {
            writeln!(out, "{}\n", renderer.render(&[group]))?;
            continue;
        }
        header(out, violation, level_style(violation.level))?;
        for related in &violation.related {
            related_line(out, related)?;
        }
    }
    Ok(())
}

/// The level word's style, the one annotate-snippets gives it.
const fn level_style(level: Level) -> Style {
    let color = match level {
        Level::Error => AnsiColor::BrightRed,
        Level::Warn => AnsiColor::BrightYellow,
    };
    Style::new()
        .fg_color(Some(Color::Ansi(color)))
        .effects(Effects::BOLD)
}

/// The violation as a snippet with a caret at its line and column, and each
/// related entry as a labeled line. `None` when the violation has no line or
/// its line isn't in `sources`.
fn snippet<'a>(
    violation: &'a Violation,
    sources: &'a BTreeMap<String, String>,
) -> Option<Group<'a>> {
    let source = sources.get(&violation.path)?;
    let line = line_span(source, violation.line?)?;
    let at = caret(&source[line.clone()], violation.column.unwrap_or(1));
    let level = match violation.level {
        Level::Error => annotate_snippets::Level::ERROR,
        Level::Warn => annotate_snippets::Level::WARNING,
    };
    let primary = Snippet::source(source.as_str())
        .path(violation.path.as_str())
        .annotation(AnnotationKind::Primary.span(line.start + at.start..line.start + at.end));
    let group = level
        .primary_title(violation.message.as_str())
        .id(violation.rule)
        .element(primary);
    let related = violation
        .related
        .iter()
        .map(|related| related_element(related, sources));
    Some(group.elements(related))
}

/// A related entry as its labeled line, or as a note when its line isn't in
/// `sources`.
fn related_element<'a>(related: &'a Related, sources: &'a BTreeMap<String, String>) -> Element<'a> {
    let span = sources
        .get(&related.path)
        .and_then(|text| Some((text, line_span(text, related.line)?)));
    let Some((text, span)) = span else {
        let note = format!("{}:{} {}", related.path, related.line, related.note);
        return annotate_snippets::Level::NOTE.message(note).into();
    };
    Snippet::source(text.as_str())
        .path(related.path.as_str())
        .annotation(
            AnnotationKind::Context
                .span(span)
                .label(related.note.as_str()),
        )
        .into()
}

/// The byte range of 1-based `line` in `source`, without its line break.
/// `None` past the last line.
fn line_span(source: &str, line: usize) -> Option<Range<usize>> {
    let mut start = 0;
    for (number, text) in (1..).zip(source.split_inclusive('\n')) {
        let end = start + text.trim_end_matches(['\n', '\r']).len();
        if number == line {
            return Some(start..end);
        }
        start += text.len();
    }
    None
}

/// The byte range of the character at 1-based `column` in `line`, empty at
/// the end of the line.
fn caret(line: &str, column: usize) -> Range<usize> {
    let mut chars = line.char_indices().skip(column.saturating_sub(1));
    chars.next().map_or(line.len()..line.len(), |(at, char)| {
        at..at + char.len_utf8()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_violation_with_a_line_gets_a_caret_and_its_related_lines() {
        let violation = Violation {
            rule: "upward-node-access",
            level: Level::Error,
            path: "hud.gd".to_string(),
            line: Some(2),
            column: Some(5),
            message: "hud.gd reaches its parent".to_string(),
            key: Vec::new(),
            members: Vec::new(),
            related: vec![Related {
                path: "main.tscn".to_string(),
                line: 1,
                to: None,
                note: "the parent".to_string(),
            }],
        };
        let sources = BTreeMap::from([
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
        write(&mut out, &[violation], &sources).unwrap();
        insta::assert_snapshot!(anstream::adapter::strip_str(&out).to_string());
    }
}
