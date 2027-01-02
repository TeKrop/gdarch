//! Writes violations in the format the user picks. Each reporter writes to
//! the writer it's given and never prints.
mod concise;
mod escape;
mod full;
mod github;
mod json;
mod markdown;
mod regular;
mod sarif;
mod statistics;
mod style;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::time::Duration;

use annotate_snippets::renderer::Style;
use escape::{escape_controls, escaped_violations, without_c1};
pub use json::SCHEMA_VERSION;
pub(crate) use markdown::to_terminal;
use style::{CAUTION, DIM, VERB};
pub use style::{HEADING, LITERAL, PLACEHOLDER, error_line, paint, status_line, warning_line};

use crate::Outcome;
use crate::model::{
    Level, Related, RuleOrigin, STALE_RULE, Scene, StaleEntry, Summary, TargetGodot, Unresolved,
    Violation,
};

/// How `check` writes its outcome.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Format {
    /// One line per violation.
    Concise,
    /// Each violation, then its related lines indented below.
    #[default]
    Regular,
    /// Snippets with carets, and every dependency inside a tangle.
    Full,
    /// GitHub Actions annotations.
    Github,
    /// One versioned document, with baselined violations kept.
    Json,
    /// A SARIF 2.1.0 log for GitHub code scanning.
    Sarif,
}

impl Format {
    /// Whether the format writes one machine-readable document instead of
    /// text lines. Such a format ignores `Outcome::show_statistics`.
    #[must_use]
    pub const fn writes_document(self) -> bool {
        match self {
            Self::Json | Self::Sarif => true,
            Self::Concise | Self::Regular | Self::Full | Self::Github => false,
        }
    }
}

/// What the reporters read from a run.
#[derive(Debug, Default)]
pub(crate) struct Report {
    /// In report order.
    pub(crate) violations: Vec<Violation>,
    /// The violations the baseline accepts, in report order. Only `json`
    /// lists them, the other formats count them.
    pub(crate) baselined: Vec<Violation>,
    /// The stale baseline entries inside the focus, sorted.
    pub(crate) stale: Vec<StaleEntry>,
    /// Sorted. Only `json` lists them, the text formats count them.
    pub(crate) unresolved: Vec<Unresolved>,
    /// The text of each file a violation's line points into, by project path.
    pub(crate) file_texts: BTreeMap<String, String>,
    /// What the rules read of each scene and resource, by path. Only `json`
    /// reads it, for the node a line is about.
    pub(crate) scenes: BTreeMap<String, Scene>,
    /// The config `message` of each project rule, by rule ID. Only `json` reads it.
    pub(crate) project_messages: BTreeMap<String, String>,
    /// The project root as seen from the cwd, joined with `/` and ending with
    /// one, or empty. Every format but `json` puts it before every path.
    pub(crate) root_from_cwd: String,
    /// Whether the text formats print the counts of `statistics::statistics`
    /// instead of the violations and stale entries.
    pub(crate) statistics: bool,
    /// The Godot version the run checked as, and the one `project.godot` declares.
    pub(crate) godot: TargetGodot,
}

/// Writes `outcome` in `format`: the violations, then the two summary lines
/// with the time since `check` began, or for `json` and `sarif` one document. `concise`,
/// `regular` and `full` end with the line that names each reported rule.
pub(crate) fn write(outcome: &Outcome, format: Format, out: &mut impl fmt::Write) -> fmt::Result {
    if let Some(written) = write_document(outcome, format, out) {
        return written;
    }
    let violations = violation_text(outcome, format)?;
    if !violations.is_empty() {
        // One blank line between the violations and the summary.
        writeln!(out, "{violations}\n")?;
    }
    // `github` keeps the summary plain even when color is forced, since a CI log shows it as is.
    if format == Format::Github {
        let mut lines = String::new();
        summary_lines(
            &mut lines,
            &outcome.summary,
            outcome.report.stale.len(),
            outcome.started.elapsed(),
        )?;
        out.write_str(&plain(&lines))
    } else {
        write_summary(outcome, out)
    }
}

/// `text` without its ANSI styles.
pub(crate) fn plain(text: &str) -> String {
    anstream::adapter::strip_str(text).to_string()
}

/// Writes the violations and stale entries of `outcome` in `format`, each
/// line ending with a newline, or for `json` and `sarif` the whole document:
/// what `check --quiet` prints.
pub(crate) fn write_violations(
    outcome: &Outcome,
    format: Format,
    out: &mut impl fmt::Write,
) -> fmt::Result {
    if let Some(written) = write_document(outcome, format, out) {
        return written;
    }
    let violations = violation_text(outcome, format)?;
    if violations.is_empty() {
        return Ok(());
    }
    writeln!(out, "{violations}")
}

/// Writes the whole document of `outcome` when `format` writes one, `json`
/// or `sarif`, which `-q` and `-o` keep whole. `None` for any other format.
fn write_document(
    outcome: &Outcome,
    format: Format,
    out: &mut impl fmt::Write,
) -> Option<fmt::Result> {
    match format {
        Format::Json => Some(json::write(outcome, out)),
        Format::Sarif => Some(sarif::write(outcome, &stale_violations(outcome), out)),
        Format::Concise | Format::Regular | Format::Full | Format::Github => None,
    }
}

/// The stale entries of `outcome` as violations, as the reporters print them.
fn stale_violations(outcome: &Outcome) -> Vec<Violation> {
    outcome.report.stale.iter().map(stale_violation).collect()
}

/// The violations and stale entries of `outcome` in `format`, which writes
/// no whole document, with no trailing newline, or empty when there is none.
fn violation_text(outcome: &Outcome, format: Format) -> Result<String, fmt::Error> {
    let report = &outcome.report;
    let stale = stale_violations(outcome);
    let stale = escaped_violations(&stale);
    let found = escaped_violations(&report.violations);
    if report.statistics {
        let shown: Vec<&Violation> = found.iter().chain(stale.iter()).collect();
        let from_cwd = &*escape_controls(&report.root_from_cwd);
        // `github` stays plain, as its summary does, escapes each path so a
        // newline in it can't start a workflow command, and keeps its parse
        // warning annotations.
        let mut text = if format == Format::Github {
            let text = statistics::statistics(&shown, from_cwd, github::escape_data);
            let mut text = plain(&text);
            github::write(&mut text, &[], &[], &outcome.parse_warnings, from_cwd)?;
            text
        } else {
            statistics::statistics(&shown, from_cwd, str::to_owned)
        };
        text.truncate(text.trim_end_matches('\n').len());
        return Ok(text);
    }
    let mut text = violations(outcome, format, &found, &stale)?;
    // Trim the blank line `full` leaves after its last snippet.
    text.truncate(text.trim_end_matches('\n').len());
    Ok(text)
}

/// Writes the two summary lines of `outcome`, then the line that names each
/// reported rule and the line on stale entries, each when it applies.
pub(crate) fn write_summary(outcome: &Outcome, out: &mut impl fmt::Write) -> fmt::Result {
    let report = &outcome.report;
    let stale = report.stale.len();
    summary_lines(out, &outcome.summary, stale, outcome.started.elapsed())?;
    rules_line(out, &report.violations)?;
    stale_line(out, stale)
}

/// The `found` violations and `stale` entries of `outcome`, both escaped,
/// in `format`, which isn't `json`, with every path shown from the cwd.
fn violations(
    outcome: &Outcome,
    format: Format,
    found: &[Violation],
    stale: &[Violation],
) -> Result<String, fmt::Error> {
    let report = &outcome.report;
    let from_cwd = &*escape_controls(&report.root_from_cwd);
    let mut out = String::new();
    match format {
        // A stale entry has no line or related entry, so `regular` shows only
        // its header, as `concise` does. `full` gives it its own header shape.
        Format::Concise => concise::write(&mut out, found, from_cwd)
            .and_then(|()| concise::write(&mut out, stale, from_cwd)),
        Format::Regular => regular::write(&mut out, found, from_cwd)
            .and_then(|()| concise::write(&mut out, stale, from_cwd)),
        Format::Full => {
            let texts = &without_c1(&report.file_texts);
            full::write(&mut out, found, texts, from_cwd)
                .and_then(|()| full::write(&mut out, stale, texts, from_cwd))
        }
        Format::Github => github::write(&mut out, found, stale, &outcome.parse_warnings, from_cwd),
        Format::Json | Format::Sarif => {
            unreachable!("write hands json and sarif their whole document first")
        }
    }?;
    Ok(out)
}

/// `stale` as an `error` with no line, at the entry's path, under the
/// `stale-baseline-entry` title, which has no docs page.
fn stale_violation(stale: &StaleEntry) -> Violation {
    Violation {
        rule: STALE_RULE.into(),
        level: Level::Error,
        path: stale.entry.path.clone(),
        message: stale.message(),
        origin: RuleOrigin::Baseline,
        ..Violation::default()
    }
}

/// The two summary lines: what `check` read and how long it took, then
/// what it found, `stale` entries included. Each leaves out the counts that are 0.
fn summary_lines(
    out: &mut impl fmt::Write,
    summary: &Summary,
    stale: usize,
    elapsed: Duration,
) -> fmt::Result {
    write!(
        out,
        "{} {}",
        paint(VERB, "Checked"),
        counted(summary.files, "file")
    )?;
    let kinds = [
        (summary.gd, "gd"),
        (summary.tscn, "tscn"),
        (summary.tres, "tres"),
    ];
    let kinds: Vec<String> = nonzero(kinds)
        .map(|(count, kind)| format!("{count} {kind}"))
        .collect();
    if !kinds.is_empty() {
        write!(out, " ({})", kinds.join(", "))?;
    }
    write!(out, " in {}", seconds(elapsed))?;
    if summary.unparsed > 0 {
        write!(
            out,
            ", {}",
            paint(CAUTION, format!("{} unparsed", summary.unparsed))
        )?;
    }
    if summary.unresolved > 0 {
        // Only `json` lists them, so the line says where to look.
        let unresolved = format!(
            "{} not resolved, listed in --format json",
            counted(summary.unresolved, "reference")
        );
        write!(out, ", {}", paint(CAUTION, unresolved))?;
    }
    writeln!(out)?;
    found_line(out, summary, stale)
}

/// The command that prints the page of the one rule in `violations`, or
/// `gdarch rule <id>` and the IDs of several, sorted and once each, dimmed.
/// Nothing when `violations` is empty.
fn rules_line(out: &mut impl fmt::Write, violations: &[Violation]) -> fmt::Result {
    // A project rule has no page to read.
    let built_in = violations
        .iter()
        .filter(|violation| violation.origin.is_built_in());
    let rules: BTreeSet<&str> = built_in.map(|violation| violation.rule.as_ref()).collect();
    let rules: Vec<&str> = rules.into_iter().collect();
    let line = match rules.as_slice() {
        [] => return Ok(()),
        [rule] => format!("Read the rule with gdarch rule {rule}"),
        several => format!("Read a rule with gdarch rule <id>: {}", several.join(", ")),
    };
    writeln!(out, "{}", paint(DIM, line))
}

/// The start of the stale entry fix, as a literal both fix texts extend.
macro_rules! stale_fix {
    () => {
        "Run gdarch baseline to drop or lower"
    };
}

/// How to fix stale entries, which have no rule page. The text formats name
/// the entries after it.
const STALE_FIX: &str = stale_fix!();

/// How to fix one stale entry. `github` ends each stale annotation with it,
/// and `sarif` gives it as the help of the `stale-baseline-entry` rule.
const STALE_ENTRY_FIX: &str = concat!(stale_fix!(), " the entry");

/// How to fix the `stale` entries, dimmed. Nothing when there is none.
fn stale_line(out: &mut impl fmt::Write, stale: usize) -> fmt::Result {
    if stale == 0 {
        return Ok(());
    }
    let entries = if stale == 1 { "entry" } else { "entries" };
    let line = format!("{STALE_FIX} the stale {entries}");
    writeln!(out, "{}", paint(DIM, line))
}

/// `Found 3 errors, 1 warning and 1 stale baseline entry`, with only the
/// counts above 0, or `All checks passed` when none is, then `, N warnings
/// hidden` and `, and the baseline accepted N violations` when N is above
/// 0. Each count is in its level's style, a stale entry's in the error style.
fn found_line(out: &mut impl fmt::Write, summary: &Summary, stale: usize) -> fmt::Result {
    let found = [
        (summary.errors, Level::Error),
        (summary.warnings, Level::Warn),
    ];
    let mut found: Vec<String> = nonzero(found)
        .map(|(count, level)| paint(style::level(level), counted(count, level.label())))
        .collect();
    if stale > 0 {
        let entries = if stale == 1 { "entry" } else { "entries" };
        let stale = format!("{stale} stale baseline {entries}");
        found.push(paint(style::level(Level::Error), stale));
    }
    match found.split_last() {
        None => write!(out, "{}", paint(VERB, "All checks passed"))?,
        Some((last, [])) => write!(out, "Found {last}")?,
        Some((last, rest)) => write!(out, "Found {} and {last}", rest.join(", "))?,
    }
    if summary.hidden > 0 {
        let hidden = format!(", {} hidden", counted(summary.hidden, Level::Warn.label()));
        write!(out, "{}", paint(DIM, hidden))?;
    }
    if summary.baselined > 0 {
        let baselined = format!(
            ", and the baseline accepted {}",
            counted(summary.baselined, "violation")
        );
        write!(out, "{}", paint(DIM, baselined))?;
    }
    writeln!(out)
}

/// The `(count, what)` pairs whose count is above 0, in order.
fn nonzero<T, const N: usize>(counts: [(usize, T); N]) -> impl Iterator<Item = (usize, T)> {
    counts.into_iter().filter(|(count, _)| *count > 0)
}

/// `count` and `noun`, plural unless `count` is 1.
fn counted(count: usize, noun: &str) -> String {
    let plural = if count == 1 { "" } else { "s" };
    format!("{count} {noun}{plural}")
}

/// `elapsed` with two decimals under 1 second (`0.12s`), one above (`3.4s`).
fn seconds(elapsed: Duration) -> String {
    let secs = elapsed.as_secs_f64();
    // Below 0.995 two decimals can't round up to `1.00s`.
    if secs < 0.995 {
        format!("{secs:.2}s")
    } else {
        format!("{secs:.1}s")
    }
}

/// A related entry's note, as `-> target (kind)` when it points to a file,
/// with `prefix` before the target and the arrow and kind in `dim`.
fn note(related: &Related, prefix: &str, dim: Style) -> String {
    match &related.to {
        Some(to) => {
            let kind = format!("({})", related.note);
            format!("{} {prefix}{to} {}", paint(dim, "->"), paint(dim, kind))
        }
        None => related.note.clone(),
    }
}

/// The docs page of the rule of `violation`, which lists its sources, or
/// `None` for a project rule, which has no page.
// shortcut: the page doesn't exist until #51 generates the rule pages; keep this scheme there.
fn docs_url(violation: &Violation) -> Option<String> {
    let page = violation.origin.is_built_in();
    page.then(|| {
        format!(
            "https://tekrop.github.io/gdarch/rules/{}.html",
            violation.rule
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Family;

    fn styled_lines(summary: Summary, elapsed: Duration) -> String {
        let mut out = String::new();
        summary_lines(&mut out, &summary, 0, elapsed).unwrap();
        out
    }

    fn lines(summary: Summary, elapsed: Duration) -> String {
        plain(&styled_lines(summary, elapsed))
    }

    #[test]
    fn the_summary_styles_the_verb_the_cautions_and_each_count() {
        let summary = Summary {
            files: 2,
            gd: 2,
            unparsed: 1,
            errors: 1,
            warnings: 2,
            baselined: 3,
            ..Summary::default()
        };
        assert_eq!(
            styled_lines(summary, Duration::ZERO),
            "\x1b[1m\x1b[32mChecked\x1b[0m 2 files (2 gd) in 0.00s, \x1b[33m1 unparsed\x1b[0m\n\
             Found \x1b[1m\x1b[91m1 error\x1b[0m and \x1b[1m\x1b[93m2 warnings\x1b[0m\x1b[2m, and the baseline accepted 3 violations\x1b[0m\n"
        );
        assert_eq!(
            styled_lines(Summary::default(), Duration::ZERO)
                .lines()
                .nth(1),
            Some("\x1b[1m\x1b[32mAll checks passed\x1b[0m")
        );
    }

    #[test]
    fn the_checked_line_counts_each_kind_and_leaves_out_zeros() {
        let summary = Summary {
            files: 41,
            gd: 30,
            tscn: 8,
            tres: 3,
            unparsed: 1,
            unresolved: 7,
            errors: 3,
            warnings: 1,
            hidden: 1,
            baselined: 40,
        };
        assert_eq!(
            lines(summary, Duration::from_millis(120)),
            "Checked 41 files (30 gd, 8 tscn, 3 tres) in 0.12s, 1 unparsed, 7 references not resolved, listed in --format json\n\
             Found 3 errors and 1 warning, 1 warning hidden, and the baseline accepted 40 violations\n"
        );
    }

    #[test]
    fn no_files_and_no_violations_pass() {
        assert_eq!(
            lines(Summary::default(), Duration::from_millis(10)),
            "Checked 0 files in 0.01s\nAll checks passed\n"
        );
    }

    #[test]
    fn only_baselined_violations_pass_and_name_the_baselined_count() {
        let summary = Summary {
            files: 1,
            gd: 1,
            baselined: 40,
            ..Summary::default()
        };
        assert_eq!(
            lines(summary, Duration::from_millis(3400)),
            "Checked 1 file (1 gd) in 3.4s\nAll checks passed, and the baseline accepted 40 violations\n"
        );
    }

    #[test]
    fn the_found_line_names_only_nonzero_counts_in_the_singular_at_1() {
        let errors = Summary {
            errors: 1,
            ..Summary::default()
        };
        let warnings = Summary {
            warnings: 2,
            ..Summary::default()
        };
        let found = |summary| {
            lines(summary, Duration::ZERO)
                .lines()
                .nth(1)
                .unwrap()
                .to_owned()
        };
        assert_eq!(found(errors), "Found 1 error");
        let mut stale = String::new();
        let all = Summary {
            errors: 1,
            warnings: 2,
            ..Summary::default()
        };
        found_line(&mut stale, &all, 1).unwrap();
        assert_eq!(
            plain(&stale),
            "Found 1 error, 2 warnings and 1 stale baseline entry\n"
        );
        assert_eq!(found(warnings), "Found 2 warnings");
    }

    fn rules(ids: &[&'static str]) -> String {
        let violations: Vec<Violation> = ids
            .iter()
            .map(|&rule| Violation {
                rule: rule.into(),
                origin: RuleOrigin::built_in(Family::Coupling, ""),
                ..Violation::default()
            })
            .collect();
        let mut out = String::new();
        rules_line(&mut out, &violations).unwrap();
        plain(&out)
    }

    #[test]
    fn the_rules_line_names_each_reported_rule_once_in_sort_order() {
        assert_eq!(
            rules(&["overloaded-script", "dependency-cycle", "overloaded-script"]),
            "Read a rule with gdarch rule <id>: dependency-cycle, overloaded-script\n"
        );
    }

    #[test]
    fn one_reported_rule_gets_the_full_command() {
        assert_eq!(
            rules(&["overloaded-script", "overloaded-script"]),
            "Read the rule with gdarch rule overloaded-script\n"
        );
    }

    #[test]
    fn no_violations_print_no_rules_line() {
        assert_eq!(rules(&[]), "");
    }

    #[test]
    fn a_time_that_rounds_to_1_second_prints_one_decimal() {
        let line = lines(Summary::default(), Duration::from_millis(999));
        assert!(line.starts_with("Checked 0 files in 1.0s\n"), "{line}");
    }
}
