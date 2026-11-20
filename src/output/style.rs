//! The style of each part of a text report, on stdout and stderr. Only the
//! 16 basic ANSI colors, bold and dim, so every terminal theme can show them.
use std::fmt;

use annotate_snippets::renderer::{AnsiColor, Effects, Style};

use crate::model::{Error, Level, Warning};

/// A violation's path in its header.
pub(super) const PATH: Style = Style::new().effects(Effects::BOLD);
/// The colons in a violation's position, and `full`'s gutter and `-->`.
pub(super) const COLON: Style = AnsiColor::Cyan.on_default();
/// What a reader may skip: arrows, dependency kinds, counts of the rest.
pub(super) const DIM: Style = Style::new().effects(Effects::DIMMED);
/// The verb that starts a status line, and `All checks passed`.
pub(super) const VERB: Style = AnsiColor::Green.on_default().effects(Effects::BOLD);
/// Counts of files `check` could only partly read.
pub(super) const CAUTION: Style = AnsiColor::Yellow.on_default();

/// The level word and rule ID of a violation, and the count of its level in
/// the summary. The same as annotate-snippets' error style, so `concise` and
/// `full` agree.
pub(super) const fn level(level: Level) -> Style {
    let color = match level {
        Level::Error => AnsiColor::BrightRed,
        Level::Warn => AnsiColor::BrightYellow,
    };
    color.on_default().effects(Effects::BOLD)
}

/// `text` in `style`.
pub(super) fn paint(style: Style, text: impl fmt::Display) -> String {
    format!("{style}{text}{style:#}")
}

/// `error: {error}` for stderr, with `error:` in bold red.
pub fn error_line(error: &Error) -> String {
    prefixed(Level::Error, error)
}

/// `warning: {warning}` for stderr, with `warning:` in bold yellow.
pub fn warning_line(warning: &Warning) -> String {
    prefixed(Level::Warn, warning)
}

/// `verb rest` with `verb` in bold green, such as `Wrote gdarch.toml`.
pub fn status_line(verb: &str, rest: &str) -> String {
    format!("{} {rest}", paint(VERB, verb))
}

fn prefixed(at: Level, message: &impl fmt::Display) -> String {
    let prefix = format!("{}:", at.label());
    format!("{} {message}", paint(level(at), prefix))
}
