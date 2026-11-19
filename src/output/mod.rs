//! Writes violations in the format the user picks. Each reporter writes to
//! the writer it's given and never prints.
mod concise;
mod full;
mod github;

use std::collections::BTreeMap;
use std::fmt;

use annotate_snippets::renderer::{AnsiColor, Color, Effects, Style};

use crate::model::{Level, Related, Violation};

/// How `check` writes its outcome.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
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

/// What the reporters read from a run.
#[derive(Debug, Default)]
pub(crate) struct Report {
    /// In report order.
    pub(crate) violations: Vec<Violation>,
    /// The text of each file a violation's line points into, by project path.
    pub(crate) file_texts: BTreeMap<String, String>,
    /// The project root as seen from the cwd, joined with `/` and ending with
    /// one, or empty. `github` puts it before every path.
    pub(crate) root_from_cwd: String,
}

/// Writes `report`'s violations in `format`.
pub(crate) fn write(out: &mut impl fmt::Write, format: Format, report: &Report) -> fmt::Result {
    match format {
        Format::Concise => concise::write(out, &report.violations),
        Format::Full => full::write(out, &report.violations, &report.file_texts),
        Format::Github => github::write(out, &report.violations, &report.root_from_cwd),
    }
}

/// A related entry's note, after `-> target` when it points to a file, with
/// `prefix` before the target.
fn note(related: &Related, prefix: &str) -> String {
    match &related.to {
        Some(to) => format!("-> {prefix}{to} ({})", related.note),
        None => related.note.clone(),
    }
}

/// The level word's style in the text formats, the one annotate-snippets
/// gives it.
const fn level_style(level: Level) -> Style {
    let color = match level {
        Level::Error => AnsiColor::BrightRed,
        Level::Warn => AnsiColor::BrightYellow,
    };
    Style::new()
        .fg_color(Some(Color::Ansi(color)))
        .effects(Effects::BOLD)
}

/// The docs page of the rule `rule`, which lists its sources.
// shortcut: the page doesn't exist until #51 generates the rule pages; keep this scheme there.
fn docs_url(rule: &str) -> String {
    format!("https://tekrop.github.io/gdarch/rules/{rule}.html")
}
