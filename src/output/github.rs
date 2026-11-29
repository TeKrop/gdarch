//! `github`: one GitHub Actions annotation per violation, with its related
//! lines and docs link folded into the message.
use std::{fmt, iter};

use super::style::PLAIN;
use super::{docs_url, note};
use crate::model::{RuleOrigin, Violation, Warning};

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
        annotation_start(
            out,
            violation.level.label(),
            &file,
            violation.line,
            violation.column,
        )?;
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
        let (line, column) = warning
            .position
            .map_or((None, None), |at| (Some(at.line), Some(at.column)));
        annotation_start(out, "warning", &file, line, column)?;
        writeln!(out, "::{}", escape_data(&warning.message))?;
    }
    Ok(())
}

/// `::command file=...`, then `,line=...` and `,col=...` for the ones it
/// knows.
fn annotation_start(
    out: &mut impl fmt::Write,
    command: &str,
    file: &str,
    line: Option<usize>,
    column: Option<usize>,
) -> fmt::Result {
    write!(out, "::{command} file={}", escape_property(file))?;
    if let Some(line) = line {
        write!(out, ",line={line}")?;
    }
    match column {
        Some(column) => write!(out, ",col={column}"),
        None => Ok(()),
    }
}

/// The violation's message, one line per related entry, then its docs link.
fn message(violation: &Violation, root_from_cwd: &str) -> String {
    let related = violation.related.iter().map(|related| {
        let text = note(related, root_from_cwd, PLAIN);
        format!("{root_from_cwd}{}:{} {text}", related.path, related.line)
    });
    // A stale entry has no page, so the annotation says how to fix it.
    let fix = (violation.origin == RuleOrigin::Baseline)
        .then(|| "Run gdarch baseline to drop or lower the entry".to_string());
    iter::once(violation.message.clone())
        .chain(related)
        .chain(docs_url(violation))
        .chain(fix)
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escapes an annotation message the way the Actions toolkit does.
fn escape_data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes an annotation property such as `file` or `title`.
fn escape_property(text: &str) -> String {
    escape_data(text).replace(':', "%3A").replace(',', "%2C")
}
