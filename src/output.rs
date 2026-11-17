//! Writes violations as text for people and tools.
use std::fmt;

use crate::model::{Level, Violation};

/// `concise`: one line per violation, its related lines indented below.
pub(crate) fn concise(out: &mut impl fmt::Write, violations: &[Violation]) -> fmt::Result {
    for violation in violations {
        let level = match violation.level {
            Level::Error => "error",
            Level::Warn => "warning",
        };
        write!(out, "{}", violation.path)?;
        if let Some(line) = violation.line {
            write!(out, ":{line}:{}", violation.column.unwrap_or(1))?;
        }
        writeln!(out, ": {level}[{}] {}", violation.rule, violation.message)?;
        for related in &violation.related {
            writeln!(
                out,
                "    {}:{} {}",
                related.path, related.line, related.note
            )?;
        }
        if let Some(tail) = &violation.tail {
            writeln!(out, "    {tail}")?;
        }
    }
    Ok(())
}
