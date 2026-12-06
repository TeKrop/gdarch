//! The style of each part of a text report, on stdout and stderr. Only the
//! 16 basic ANSI colors, bold and dim, so every terminal theme can show them.
use std::fmt;

use annotate_snippets::renderer::{AnsiColor, Effects, Style};

use super::escape::{escape_controls, escape_lines};
use crate::model::{Error, Level, Warning};

/// A violation's path in its header.
pub(super) const PATH: Style = Style::new().effects(Effects::BOLD);
/// The colons in a violation's position, and `full`'s gutter and `-->`.
pub(super) const COLON: Style = AnsiColor::Cyan.on_default();
/// What a reader may skip: arrows, dependency kinds, counts of the rest.
pub(super) const DIM: Style = Style::new().effects(Effects::DIMMED);
/// The verb that starts a status line, and `All checks passed`.
pub(super) const VERB: Style = HEADING;
/// A heading of `--help` or of a rule page, and the usage line of `--help`.
pub const HEADING: Style = AnsiColor::Green.on_default().effects(Effects::BOLD);
/// A command, flag or value in `--help`, and inline code in a rule page.
pub const LITERAL: Style = AnsiColor::Cyan.on_default().effects(Effects::BOLD);
/// A value to fill in, such as `<PATH>` in `--help`.
pub const PLACEHOLDER: Style = COLON;
/// No style, for text that a format must keep free of escapes.
pub(super) const PLAIN: Style = Style::new();
/// Counts of files `check` could only partly read.
pub(super) const CAUTION: Style = AnsiColor::Yellow.on_default();

/// The level word and rule ID of a violation, and the count of its level in
/// the summary. `full` passes it to annotate-snippets, so both text formats
/// agree.
pub(super) const fn level(level: Level) -> Style {
    let color = match level {
        Level::Error => AnsiColor::BrightRed,
        Level::Warn => AnsiColor::BrightYellow,
    };
    color.on_default().effects(Effects::BOLD)
}

/// `text` in `style`.
pub fn paint(style: Style, text: impl fmt::Display) -> String {
    format!("{style}{text}{style:#}")
}

/// A `:` in [`COLON`]'s style.
pub(super) fn colon() -> String {
    paint(COLON, ":")
}

/// `error: {error}` for stderr, with `error:` in bold bright red and
/// control characters escaped in each line, since a config key or a walked
/// path quotes project text. Line breaks stay, for multi-line errors.
pub fn error_line(error: &Error) -> String {
    prefixed(Level::Error, &escape_lines(&error.to_string()))
}

/// `warning: {warning}` for stderr, with `warning:` in bold bright yellow
/// and control characters escaped, since the path and message quote
/// project text. `root_from_cwd` goes before a project path.
pub fn warning_line(warning: &Warning, root_from_cwd: &str) -> String {
    let warning = warning.display_from(root_from_cwd);
    prefixed(Level::Warn, &escape_controls(&warning))
}

/// `verb message` with `verb` in bold green, such as `Wrote gdarch.toml`.
pub fn status_line(verb: &str, message: &str) -> String {
    format!("{} {message}", paint(VERB, verb))
}

/// `level: message`, with `level:` in the level's style.
fn prefixed(of: Level, message: &impl fmt::Display) -> String {
    let prefix = format!("{}:", of.label());
    format!("{} {message}", paint(level(of), prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_status_line_styles_only_its_verb() {
        assert_eq!(
            status_line("Wrote", "gdarch.toml."),
            "\x1b[1m\x1b[32mWrote\x1b[0m gdarch.toml."
        );
    }
}
