//! `github`: one GitHub Actions annotation per violation, with its related
//! lines and docs link folded into the message.
use std::{fmt, iter};

use crate::model::{self, Level, Violation};

// shortcut: no parse warnings yet (unparsed files aren't reported) and no stale
// entries until #66; print them here as `::warning` and `::error` when they exist.
pub(super) fn write(
    out: &mut impl fmt::Write,
    violations: &[Violation],
    root_from_cwd: &str,
) -> fmt::Result {
    for violation in violations {
        let command = match violation.level {
            Level::Error => "error",
            Level::Warn => "warning",
        };
        let file = format!("{root_from_cwd}{}", violation.path);
        write!(out, "::{command} file={}", property(&file))?;
        if let Some(line) = violation.line {
            write!(out, ",line={line},col={}", violation.column.unwrap_or(1))?;
        }
        let title = property(violation.rule);
        writeln!(
            out,
            ",title={title}::{}",
            data(&message(violation, root_from_cwd))
        )?;
    }
    Ok(())
}

/// The violation's message, one line per related entry, then its docs link.
fn message(violation: &Violation, root_from_cwd: &str) -> String {
    let related = violation.related.iter().map(|related| {
        format!(
            "{root_from_cwd}{}:{} {}",
            related.path, related.line, related.note
        )
    });
    iter::once(violation.message.clone())
        .chain(related)
        .chain(iter::once(model::docs_url(violation.rule)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Escapes an annotation message the way the Actions toolkit does.
fn data(text: &str) -> String {
    text.replace('%', "%25")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}

/// Escapes an annotation property such as `file` or `title`.
fn property(text: &str) -> String {
    data(text).replace(':', "%3A").replace(',', "%2C")
}
