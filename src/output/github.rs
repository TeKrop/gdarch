//! `github`: one GitHub Actions annotation per violation, with its related
//! lines and docs link folded into the message.
use std::{fmt, iter};

use super::escape::escape_controls;
use super::style::PLAIN;
use super::{STALE_ENTRY_FIX, docs_url, note};
use crate::model::{Position, RuleOrigin, Span, Violation, Warning};

/// One annotation per violation, then one `::error` per stale baseline
/// entry, given as a violation, then one `::warning` per parse warning.
pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    stale: &[Violation],
    parse_warnings: &[Warning],
    root_from_cwd: &str,
) -> fmt::Result {
    for violation in violations.iter().chain(stale) {
        let file = format!("{root_from_cwd}{}", violation.path);
        let command = violation.level.label();
        annotation_start(out, command, &file, violation.span.map(At::Span))?;
        // Named after the tool, as ruff's `Ruff (F401)`, so a reader of the
        // checks tab can tell which linter wrote it.
        let title = escape_property(&format!("gdarch ({})", violation.rule));
        writeln!(
            out,
            ",title={title}::{}",
            escape_data(&message(violation, root_from_cwd))
        )?;
    }
    for warning in parse_warnings {
        let file = format!("{root_from_cwd}{}", warning.path.display());
        let file = escape_controls(&file);
        annotation_start(out, "warning", &file, warning.position.map(At::Start))?;
        let message = escape_controls(&warning.message);
        writeln!(out, "::{}", escape_data(&message))?;
    }
    Ok(())
}

/// Where an annotation points: a position, or a token with its end.
#[derive(Clone, Copy)]
enum At {
    Start(Position),
    Span(Span),
}

/// `::command file=...`, then `,line=...,col=...` and for a span
/// `,endLine=...,endColumn=...`, as ruff sends them.
fn annotation_start(
    out: &mut impl fmt::Write,
    command: &str,
    file: &str,
    at: Option<At>,
) -> fmt::Result {
    write!(out, "::{command} file={}", escape_property(file))?;
    match at {
        None => Ok(()),
        Some(At::Start(at)) => write!(out, ",line={},col={}", at.line, at.column),
        Some(At::Span(span)) => write!(
            out,
            ",line={},col={},endLine={},endColumn={}",
            span.line, span.column, span.end_line, span.end_column
        ),
    }
}

/// The violation's message, one line per related entry, then its docs link.
fn message(violation: &Violation, root_from_cwd: &str) -> String {
    let related = violation.related.iter().map(|related| {
        let text = note(related, root_from_cwd, PLAIN);
        format!("{root_from_cwd}{}:{} {text}", related.path, related.line)
    });
    // A stale entry has no page, so the annotation says how to fix it.
    let fix = (violation.origin == RuleOrigin::Baseline).then(|| STALE_ENTRY_FIX.to_owned());
    iter::once(violation.message.clone())
        .chain(related)
        .chain(docs_url(violation))
        .chain(fix)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escapes an annotation message the way the Actions toolkit does.
pub(super) fn escape_data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes an annotation property such as `file` or `title`.
fn escape_property(text: &str) -> String {
    escape_data(text).replace(':', "%3A").replace(',', "%2C")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn annotation(span: Option<Span>) -> String {
        let violation = Violation {
            rule: "node-search".into(),
            path: "hud.gd".to_string(),
            span,
            message: "m".to_string(),
            ..Violation::default()
        };
        let mut out = String::new();
        write(&mut out, &[violation], &[], &[], "").unwrap();
        out.lines().next().unwrap().to_string()
    }

    #[test]
    fn an_annotation_sends_the_start_and_end_of_the_token() {
        let span = Span {
            line: 9,
            column: 2,
            end_line: 10,
            end_column: 5,
        };
        assert!(
            annotation(Some(span))
                .starts_with("::error file=hud.gd,line=9,col=2,endLine=10,endColumn=5,title="),
            "{}",
            annotation(Some(span))
        );
    }

    #[test]
    fn an_annotation_with_no_span_sends_only_the_file() {
        assert!(annotation(None).starts_with("::error file=hud.gd,title="));
    }
}
