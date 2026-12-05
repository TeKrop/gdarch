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
/// path. Empty when `violations` is.
pub(super) fn statistics(violations: &[&Violation], root_from_cwd: &str) -> String {
    if violations.is_empty() {
        return String::new();
    }
    // The total is the widest count, so every table aligns with it.
    let width = violations.len().to_string().len();
    let rules = violations
        .iter()
        .map(|violation| violation.rule.to_string());
    let files = violations
        .iter()
        .map(|violation| format!("{root_from_cwd}{}", violation.path));
    let family_names = violations
        .iter()
        .map(|violation| family(violation).to_owned());
    let levels = violations
        .iter()
        .map(|violation| violation.level.label().to_owned());
    [
        table("Rules", rules, width),
        table("Files", files, width),
        table("Families", family_names, width),
        table("Levels", levels, width),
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

/// `heading`, then one line per key in `keys` with its count right-aligned
/// to `width`, most first then by key.
fn table(heading: &str, keys: impl Iterator<Item = String>, width: usize) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for key in keys {
        *counts.entry(key).or_default() += 1;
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

    /// A violation of `rule`, whose family the registry gives when it is a built-in.
    fn violation(rule: &'static str, path: &str, level: Level, origin: RuleOrigin) -> Violation {
        let family = crate::rules::builtins()
            .into_iter()
            .find(|builtin| builtin.meta.id == rule)
            .map(|builtin| builtin.meta.family.name());
        Violation {
            rule: rule.into(),
            family,
            path: path.to_owned(),
            level,
            origin,
            ..Violation::default()
        }
    }

    #[test]
    fn each_table_counts_by_its_key_most_first_then_by_name() {
        let mut violations = vec![
            violation("static-var", "b.gd", Level::Error, RuleOrigin::BuiltIn),
            violation("no-ui", "b.gd", Level::Error, RuleOrigin::Project),
            violation("node-search", "b.gd", Level::Warn, RuleOrigin::BuiltIn),
            violation(
                "stale-baseline-entry",
                "c.gd",
                Level::Error,
                RuleOrigin::Baseline,
            ),
        ];
        // Ten of one rule widen every count to two columns.
        let fan_in = |_| violation("fan-in", "a.gd", Level::Warn, RuleOrigin::BuiltIn);
        violations.extend((0..10).map(fan_in));
        let violations: Vec<&Violation> = violations.iter().collect();
        let text = statistics(&violations, "../game/");
        assert_eq!(
            anstream::adapter::strip_str(&text).to_string(),
            "\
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
"
        );
    }

    #[test]
    fn nothing_to_count_writes_nothing() {
        assert_eq!(statistics(&[], ""), "");
    }
}
