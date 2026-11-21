//! `github`: one GitHub Actions annotation per violation, with its related
//! lines and docs link folded into the message.
use std::{fmt, iter};

use super::style::PLAIN;
use super::{docs_url, note};
use crate::model::{Violation, Warning};

/// One annotation per violation, then one `::warning` per parse warning.
// shortcut: no stale entries until #66; print them here as `::error` then.
pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    parse_warnings: &[Warning],
    root_from_cwd: &str,
) -> fmt::Result {
    for violation in violations {
        let command = violation.level.label();
        let file = format!("{root_from_cwd}{}", violation.path);
        write!(out, "::{command} file={}", escape_property(&file))?;
        if let Some(line) = violation.line {
            write!(out, ",line={line},col={}", violation.column.unwrap_or(1))?;
        }
        let title = escape_property(violation.rule);
        writeln!(
            out,
            ",title={title}::{}",
            escape_data(&message(violation, root_from_cwd))
        )?;
    }
    for warning in parse_warnings {
        let file = format!("{root_from_cwd}{}", warning.path.display());
        write!(out, "::warning file={}", escape_property(&file))?;
        if let Some(position) = warning.position {
            write!(out, ",line={},col={}", position.line, position.column)?;
        }
        writeln!(out, "::{}", escape_data(&warning.message))?;
    }
    Ok(())
}

/// The violation's message, one line per related entry, then its docs link.
fn message(violation: &Violation, root_from_cwd: &str) -> String {
    let related = violation.related.iter().map(|related| {
        let text = note(related, root_from_cwd, PLAIN);
        format!("{root_from_cwd}{}:{} {text}", related.path, related.line)
    });
    iter::once(violation.message.clone())
        .chain(related)
        .chain(iter::once(docs_url(violation.rule)))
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
