//! Writes violations in the format the user picks. Each reporter writes to
//! the writer it's given and never prints.
mod concise;
mod full;
mod github;

use std::collections::BTreeMap;
use std::fmt;

use crate::model::Violation;

/// How `check` writes its outcome.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
#[non_exhaustive]
pub enum Format {
    /// One line per violation.
    #[default]
    Concise,
    /// Snippets with carets, and every dependency inside a tangle.
    Full,
    /// GitHub Actions annotations.
    Github,
}

/// Writes `violations` in `format`. `sources` holds the text of each file a
/// violation's line points into, and `root_from_cwd` is the prefix `github`
/// puts before each path.
pub(crate) fn write(
    out: &mut impl fmt::Write,
    format: Format,
    violations: &[Violation],
    sources: &BTreeMap<String, String>,
    root_from_cwd: &str,
) -> fmt::Result {
    match format {
        Format::Concise => concise::write(out, violations),
        Format::Full => full::write(out, violations, sources),
        Format::Github => github::write(out, violations, root_from_cwd),
    }
}
