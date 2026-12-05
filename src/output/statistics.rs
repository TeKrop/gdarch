//! What `check --statistics` prints instead of the violations: their counts
//! by rule, file, family and level.
use std::cmp::Reverse;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::{HEADING, paint};
use crate::model::{RuleOrigin, Violation};

/// The counts of `violations` by rule, file, family and level, each table
/// under its heading, most first then by name, then their total. A blank
/// line separates the tables and the total. `root_from_cwd` goes before each
/// path, and `escape` turns the result into its key. Empty when `violations` is.
pub(super) fn statistics(
    violations: &[&Violation],
    root_from_cwd: &str,
    escape: fn(&str) -> String,
) -> String {
    if violations.is_empty() {
        return String::new();
    }
    // The total is the widest count, so every table aligns with it.
    let width = violations.len().to_string().len();
    [
        table(
            "Rules",
            violations,
            |violation| violation.rule.to_string(),
            width,
        ),
        table(
            "Files",
            violations,
            |violation| escape(&format!("{root_from_cwd}{}", violation.path)),
            width,
        ),
        table(
            "Families",
            violations,
            |violation| family(violation).to_owned(),
            width,
        ),
        table(
            "Levels",
            violations,
            |violation| violation.level.label().to_owned(),
            width,
        ),
        format!("{}  {}\n", paint(HEADING, "Total"), violations.len()),
    ]
    .join("\n")
}

/// The family of the rule of `violation`. A project rule and a stale entry
/// get their own.
const fn family(violation: &Violation) -> &'static str {
    match (violation.origin, violation.family) {
        (RuleOrigin::Baseline, _) => "baseline",
        (_, Some(family)) => family,
        (_, None) => "project rules",
    }
}

/// `heading`, then one line per `key` of `violations` with its count
/// right-aligned to `width`, most first then by key.
fn table(
    heading: &str,
    violations: &[&Violation],
    key: impl Fn(&Violation) -> String,
    width: usize,
) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for violation in violations {
        *counts.entry(key(violation)).or_default() += 1;
    }
    let mut counts: Vec<(String, usize)> = counts.into_iter().collect();
    // Stable, so equal counts keep the key order of the map.
    counts.sort_by_key(|(_, count)| Reverse(*count));
    let mut out = format!("{}\n", paint(HEADING, heading));
    for (key, count) in counts {
        let _ = writeln!(out, "  {count:>width$}  {key}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Level, RuleOrigin, Violation};

    /// A violation of `rule` in `family`, which a project rule and a stale entry lack.
    fn violation(
        rule: &'static str,
        family: Option<&'static str>,
        path: &str,
        level: Level,
        origin: RuleOrigin,
    ) -> Violation {
        Violation {
            rule: rule.into(),
            family,
            path: path.to_owned(),
            level,
            origin,
            ..Violation::default()
        }
    }

    /// What `each_table_counts_by_its_key_most_first_then_by_name` expects.
    const EXPECTED: &str = "\
Rules
  10  fan-in
   1  no-ui
   1  node-search
   1  stale-baseline-entry
   1  static-var

Files
  10  ../game/a.gd
   3  ../game/b.gd
   1  ../game/c.gd

Families
  11  coupling
   1  baseline
   1  node access
   1  project rules

Levels
  11  warning
   3  error

Total  14
";

    #[test]
    fn each_table_counts_by_its_key_most_first_then_by_name() {
        let mut violations = vec![
            violation(
                "static-var",
                Some("coupling"),
                "b.gd",
                Level::Error,
                RuleOrigin::BuiltIn,
            ),
            violation("no-ui", None, "b.gd", Level::Error, RuleOrigin::Project),
            violation(
                "node-search",
                Some("node access"),
                "b.gd",
                Level::Warn,
                RuleOrigin::BuiltIn,
            ),
            violation(
                "stale-baseline-entry",
                None,
                "c.gd",
                Level::Error,
                RuleOrigin::Baseline,
            ),
        ];
        // Ten of one rule widen every count to two columns.
        let fan_in = |_| {
            violation(
                "fan-in",
                Some("coupling"),
                "a.gd",
                Level::Warn,
                RuleOrigin::BuiltIn,
            )
        };
        violations.extend((0..10).map(fan_in));
        let violations: Vec<&Violation> = violations.iter().collect();
        let text = statistics(&violations, "../game/", str::to_owned);
        assert_eq!(anstream::adapter::strip_str(&text).to_string(), EXPECTED);
    }

    #[test]
    fn github_escapes_a_newline_in_a_path() {
        let injected = violation(
            "fan-in",
            Some("coupling"),
            "a.gd\n::warning::injected",
            Level::Warn,
            RuleOrigin::BuiltIn,
        );
        let text = statistics(&[&injected], "", super::super::github::escape_data);
        let text = anstream::adapter::strip_str(&text).to_string();
        assert!(text.contains("a.gd%0A::warning::injected"), "{text}");
        assert!(!text.lines().any(|line| line.starts_with("::")), "{text}");
    }

    #[test]
    fn nothing_to_count_writes_nothing() {
        assert_eq!(statistics(&[], "", str::to_owned), "");
    }
}
