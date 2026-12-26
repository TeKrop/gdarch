//! The baseline, `gdarch-baseline.json`: reading it, matching a run's
//! violations against it, and writing it back (SPEC.md §9).
#![expect(
    clippy::disallowed_methods,
    reason = "the baseline module reads and writes gdarch-baseline.json"
)]
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};

use crate::model::{Amount, BaselineEntry, Error, StaleEntry, Violation, Warning, allows_found};

/// The baseline file's name, which no config key changes.
const FILE_NAME: &str = "gdarch-baseline.json";

/// The only `baseline_version` this gdarch reads and writes.
const VERSION: u32 = 1;

/// How `update_baseline` changed the baseline file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BaselineChange {
    /// Entries written that the file didn't hold before, and with
    /// [`BaselineUpdate::Add`] entries raised to what the run found.
    pub added: usize,
    /// Entries dropped because nothing matches them anymore.
    pub removed: usize,
    /// Entries whose count or value went down to what the run found.
    pub lowered: usize,
    /// Violations the new file still doesn't accept, because
    /// [`BaselineUpdate::Rewrite`] never adds one.
    pub not_added: usize,
    /// The warnings of the run, the ones `check` prints too, such as a bad
    /// `gdarch:allow` that hides nothing and so leaves its violation to record.
    pub warnings: Vec<Warning>,
    /// The project root as seen from the cwd, for [`warning_line`](crate::warning_line).
    pub root_from_cwd: String,
}

/// What `update_baseline` does with violations the baseline doesn't hold yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BaselineUpdate {
    /// Drop stale entries and lower the others, and leave new violations
    /// out. With no file yet, write every violation.
    Rewrite,
    /// Drop stale entries, and add or raise an entry for every new violation.
    Add,
}

/// The file as it is read: `deny_unknown_fields` turns any other field into
/// a config error.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileIn {
    #[serde(rename = "tool", deserialize_with = "tool")]
    _tool: (),
    #[serde(rename = "baseline_version", deserialize_with = "version")]
    _version: (),
    entries: Vec<EntryIn>,
}

/// An entry as it is read, with either a `count` or a `value`.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, try_from = "RawEntry")]
struct EntryIn(BaselineEntry);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    rule: String,
    path: String,
    key: String,
    count: Option<usize>,
    value: Option<usize>,
}

impl TryFrom<RawEntry> for EntryIn {
    type Error = String;

    fn try_from(raw: RawEntry) -> Result<Self, Self::Error> {
        let allows = match (raw.count, raw.value) {
            (Some(count), None) => Amount::Count(count),
            (None, Some(value)) => Amount::Value(value),
            _ => return Err("an entry needs either `count` or `value`".to_string()),
        };
        Ok(Self(BaselineEntry {
            rule: raw.rule,
            path: raw.path,
            key: raw.key,
            allows,
        }))
    }
}

/// Checks that `tool` is `gdarch`.
fn tool<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    let tool = String::deserialize(deserializer)?;
    if tool == env!("CARGO_PKG_NAME") {
        Ok(())
    } else {
        Err(de::Error::custom(format!(
            "`tool` is `{tool}`, not `gdarch`"
        )))
    }
}

/// Checks that `baseline_version` is one this gdarch reads.
fn version<'de, D: Deserializer<'de>>(deserializer: D) -> Result<(), D::Error> {
    let version = u32::deserialize(deserializer)?;
    if version == VERSION {
        Ok(())
    } else {
        Err(de::Error::custom(format!(
            "unknown `baseline_version` {version}, this gdarch reads {VERSION}"
        )))
    }
}

/// The file as it is written.
#[derive(Serialize)]
struct FileOut<'a> {
    tool: &'static str,
    baseline_version: u32,
    entries: &'a [BaselineEntry],
}

/// Where the baseline sits: next to the `config` file given, or in `root`,
/// next to `project.godot` and the default `gdarch.toml`.
pub(crate) fn path(root: &Path, config: Option<&Path>) -> PathBuf {
    config
        .and_then(Path::parent)
        .unwrap_or(root)
        .join(FILE_NAME)
}

/// The entries of the baseline at `path`, or `None` when there is no file.
///
/// # Errors
///
/// A config error when the file is malformed, holds an unknown field or an
/// unknown `baseline_version`, and an I/O error when it can't be read.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<BaselineEntry>>, Error> {
    let path_buf = || path.to_path_buf();
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => {
            return Err(Error::Io {
                path: path_buf(),
                source,
            });
        }
    };
    let file: FileIn = serde_json::from_str(&text).map_err(|error| config_error(path, &error))?;
    let entries = file.entries.into_iter().map(|EntryIn(entry)| entry);
    Ok(Some(entries.collect()))
}

/// The config error at the line and column where `serde_json` stopped.
fn config_error(path: &Path, error: &serde_json::Error) -> Error {
    let message = error.to_string();
    // The message of `serde_json` ends with the position, which `Error::Config` prints first.
    let at = format!(" at line {} column {}", error.line(), error.column());
    Error::Config {
        file: path.to_path_buf(),
        line: error.line(),
        column: error.column(),
        message: message.strip_suffix(&at).unwrap_or(&message).to_string(),
    }
}

/// Writes `entries`, sorted, pretty-printed and ending with a newline, so
/// the same entries always give the same bytes. It writes a temporary file
/// next to `path`, then renames it over `path`.
///
/// # Errors
///
/// An I/O error when the file can't be written.
pub(crate) fn write(path: &Path, mut entries: Vec<BaselineEntry>) -> Result<(), Error> {
    entries.sort();
    let file = FileOut {
        tool: env!("CARGO_PKG_NAME"),
        baseline_version: VERSION,
        entries: &entries,
    };
    let text = serde_json::to_string_pretty(&file).map_err(io::Error::from);
    // A rename replaces the file whole, so a crash mid-write leaves the old one.
    let temporary = path.with_extension("json.tmp");
    let written = text.and_then(|text| std::fs::write(&temporary, format!("{text}\n")));
    written
        .and_then(|()| std::fs::rename(&temporary, path))
        .map_err(|source| Error::Io {
            path: path.to_path_buf(),
            source,
        })
}

/// A rule, path and key: the place a baseline entry stands for.
type Place<'a> = (&'a str, &'a str, &'a str);

/// The places `violation` needs an entry at: one per `(path, key)` pair.
fn places(violation: &Violation) -> impl Iterator<Item = Place<'_>> {
    let rule = violation.rule.as_ref();
    let pairs = violation.key.iter();
    pairs.map(move |(path, key)| (rule, path.as_str(), key.as_str()))
}

/// The place `entry` stands for.
fn place(entry: &BaselineEntry) -> Place<'_> {
    (&entry.rule, &entry.path, &entry.key)
}

/// What a run found at each place, next to what the baseline allows there.
/// `found` holds every place of the violations it was built from, so
/// indexing it with one of their places can't panic.
struct Tally<'a> {
    /// How many violations need each place, or for a threshold rule the
    /// highest measured value.
    found: BTreeMap<Place<'a>, Amount>,
    allowed: BTreeMap<Place<'a>, Amount>,
}

impl<'a> Tally<'a> {
    fn new(violations: &'a [Violation], entries: &'a [BaselineEntry]) -> Self {
        let allowed = entries.iter().map(|entry| (place(entry), entry.allows));
        Self {
            found: found(violations),
            allowed: allowed.collect(),
        }
    }

    /// Whether an entry accepts what the run found at every place of
    /// `violation`. One with no place has no entry to match.
    fn accepts(&self, violation: &Violation) -> bool {
        let mut places = places(violation);
        !violation.key.is_empty()
            && places.all(|place| {
                let allows = self.allowed.get(&place);
                allows.is_some_and(|allows| allows.accepts(self.found[&place]))
            })
    }

    /// What the baseline makes of `violation`.
    fn verdict(&self, violation: &Violation) -> Verdict {
        if self.accepts(violation) {
            return Verdict::Accepted;
        }
        let mut places = places(violation);
        let grown = places.find_map(|place| excess(*self.allowed.get(&place)?, self.found[&place]));
        grown.map_or(Verdict::New, Verdict::Grown)
    }

    /// `entry` as a stale entry when the run found nothing at its place, less
    /// than it allows, or the other kind of amount (SPEC.md §9.4).
    fn stale(&self, entry: &BaselineEntry) -> Option<StaleEntry> {
        let found = self.found.get(&place(entry)).copied();
        // At least what the entry allows: an equal amount, or too many found, which fail instead.
        let fits = found.is_some_and(|found| found.accepts(entry.allows));
        (!fits).then(|| StaleEntry {
            entry: entry.clone(),
            found,
        })
    }

    /// How many of `violations` are new: those no entry accepts, less the
    /// occurrences an entry still allows at a place where the run found more.
    fn new_violations(&self, violations: &[Violation]) -> usize {
        let rejected = violations
            .iter()
            .filter(|violation| !self.accepts(violation))
            .count();
        let found = self.found.iter();
        let allowed =
            found.filter_map(|(place, &found)| still_allowed(self.allowed.get(place), found));
        rejected.saturating_sub(allowed.sum())
    }
}

/// How many of `violations` need each place, or for a threshold rule the
/// highest measured value.
fn found(violations: &[Violation]) -> BTreeMap<Place<'_>, Amount> {
    let mut found = BTreeMap::new();
    for violation in violations {
        for place in places(violation) {
            let amount = found.get(&place).copied();
            found.insert(place, tally(amount, violation.value));
        }
    }
    found
}

/// `amount` with one more violation, measured at `value` for a threshold rule.
fn tally(amount: Option<Amount>, value: Option<usize>) -> Amount {
    match (amount, value) {
        (Some(Amount::Value(highest)), Some(value)) => Amount::Value(highest.max(value)),
        (Some(Amount::Count(count)), None) => Amount::Count(count + 1),
        (_, Some(value)) => Amount::Value(value),
        (_, None) => Amount::Count(1),
    }
}

/// How the run `found` more than an entry `allows`, if it did.
fn excess(allows: Amount, found: Amount) -> Option<String> {
    let grown = found.accepts(allows) && found != allows;
    grown.then(|| allows_found(allows, found))
}

/// The occurrences an entry that `allows` a count still covers where the
/// run `found` more, so they aren't new.
const fn still_allowed(allows: Option<&Amount>, found: Amount) -> Option<usize> {
    match (allows, found) {
        (Some(&Amount::Count(allowed)), Amount::Count(found)) if found > allowed => Some(allowed),
        _ => None,
    }
}

/// What the baseline makes of one violation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// An entry accepts what the run found at each of the violation's places.
    Accepted,
    /// No entry holds one of its places, or holds the other kind of amount.
    New,
    /// The run found more than an entry allows at one of its places, so it
    /// fails with every other occurrence (SPEC.md §9.2). Holds how, as in
    /// `3 found, baseline allows 2`.
    Grown(String),
}

/// What the baseline makes of a run's violations.
pub(crate) struct Classified {
    /// One per violation, in order.
    pub(crate) verdicts: Vec<Verdict>,
    /// Sorted by rule, path and key.
    pub(crate) stale: Vec<StaleEntry>,
}

/// Matches `violations` against `entries`. The level plays no part (SPEC.md §9.5).
pub(crate) fn classify(violations: &[Violation], entries: &[BaselineEntry]) -> Classified {
    let tally = Tally::new(violations, entries);
    let mut stale: Vec<StaleEntry> = entries
        .iter()
        .filter_map(|entry| tally.stale(entry))
        .collect();
    stale.sort_by(|a, b| a.entry.cmp(&b.entry));
    let verdicts = violations.iter().map(|violation| tally.verdict(violation));
    Classified {
        verdicts: verdicts.collect(),
        stale,
    }
}

/// Ends the message of each grown violation with how it grew, as in
/// ` (3 found, baseline allows 2)` (SPEC.md §9.2).
pub(crate) fn explain(violations: &mut [Violation], verdicts: &[Verdict]) {
    for (violation, verdict) in violations.iter_mut().zip(verdicts) {
        if let Verdict::Grown(how) = verdict {
            violation.message = format!("{} ({how})", violation.message);
        }
    }
}

/// The entries to write for `violations`, starting from the file's
/// `entries`, if there is a file, and what changed (SPEC.md §9.6).
pub(crate) fn update(
    violations: &[Violation],
    entries: Option<Vec<BaselineEntry>>,
    update: BaselineUpdate,
) -> (Vec<BaselineEntry>, BaselineChange) {
    let found = found(violations);
    let mut change = BaselineChange::default();
    let (mut kept, update) = match entries {
        Some(entries) => (entries, update),
        // A first baseline records everything.
        None => (Vec::new(), BaselineUpdate::Add),
    };
    kept.retain_mut(|entry| {
        let found = found.get(&place(entry)).copied();
        revise(entry, found, update, &mut change)
    });
    if update == BaselineUpdate::Add {
        let known: BTreeSet<Place<'_>> = kept.iter().map(place).collect();
        let new: Vec<BaselineEntry> = found
            .iter()
            .filter(|(place, _)| !known.contains(place))
            .map(|(&(rule, path, key), &allows)| BaselineEntry {
                rule: rule.to_string(),
                path: path.to_string(),
                key: key.to_string(),
                allows,
            })
            .collect();
        change.added += new.len();
        kept.extend(new);
    }
    change.not_added = Tally::new(violations, &kept).new_violations(violations);
    kept.sort();
    (kept, change)
}

/// Lowers `entry` to what the run `found`, or with [`BaselineUpdate::Add`]
/// raises it, counting it in `change`. False when the run found nothing at
/// its place or the other kind of amount, so the entry goes.
fn revise(
    entry: &mut BaselineEntry,
    found: Option<Amount>,
    update: BaselineUpdate,
    change: &mut BaselineChange,
) -> bool {
    let Some(found) = found else {
        change.removed += 1;
        return false;
    };
    if entry.allows.accepts(found) {
        if entry.allows != found {
            change.lowered += 1;
            entry.allows = found;
        }
    } else if found.accepts(entry.allows) {
        // Too many found: only `--add` takes them in.
        if update == BaselineUpdate::Add {
            change.added += 1;
            entry.allows = found;
        }
    } else {
        // A count where the rule now measures a value, or the reverse.
        change.removed += 1;
        return false;
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn violation(rule: &'static str, path: &str, key: &str, value: Option<usize>) -> Violation {
        Violation {
            rule: rule.into(),
            path: path.to_string(),
            key: vec![(path.to_string(), key.to_string())],
            value,
            ..Violation::default()
        }
    }

    fn entry(rule: &str, path: &str, key: &str, allows: Amount) -> BaselineEntry {
        BaselineEntry {
            rule: rule.to_string(),
            path: path.to_string(),
            key: key.to_string(),
            allows,
        }
    }

    fn are_accepted(verdicts: &[Verdict]) -> Vec<bool> {
        let accepted = verdicts.iter().map(|verdict| *verdict == Verdict::Accepted);
        accepted.collect()
    }

    fn get_node(key: &str) -> Violation {
        violation("node-search", "a.gd", key, None)
    }

    #[test]
    fn a_grown_count_fails_every_occurrence_of_its_key() {
        let mut violations = [get_node("x"), get_node("x"), get_node("x"), get_node("y")];
        let entries = [entry("node-search", "a.gd", "x", Amount::Count(2))];
        let Classified { verdicts, stale } = classify(&violations, &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!(accepted, [false, false, false, false]);
        assert_eq!(stale, []);
        explain(&mut violations, &verdicts);
        let messages: Vec<&str> = violations
            .iter()
            .map(|violation| violation.message.as_str())
            .collect();
        let note = " (baseline allows 2, found 3)";
        assert_eq!(messages, [note, note, note, ""], "a new key gets no note");
    }

    #[test]
    fn a_swap_fails_the_new_key_and_makes_the_old_entry_stale() {
        let violations = [get_node("new")];
        let entries = [entry("node-search", "a.gd", "old", Amount::Count(1))];
        let Classified { verdicts, stale } = classify(&violations, &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!(accepted, [false]);
        assert_eq!(stale.len(), 1);
        assert_eq!(stale[0].found, None);
    }

    #[test]
    fn a_lower_count_is_accepted_and_stale() {
        let violations = [get_node("x")];
        let entries = [entry("node-search", "a.gd", "x", Amount::Count(2))];
        let Classified { verdicts, stale } = classify(&violations, &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!(accepted, [true]);
        assert_eq!(stale[0].found, Some(Amount::Count(1)));
        assert_eq!(
            stale[0].message(),
            "`node-search` `x`: baseline allows 2, found 1"
        );
    }

    #[test]
    fn a_threshold_value_fails_only_when_it_goes_up() {
        let entries = [entry(
            "overloaded-script",
            "a.gd",
            "overloaded-script",
            Amount::Value(10),
        )];
        let at = |value| {
            [violation(
                "overloaded-script",
                "a.gd",
                "overloaded-script",
                Some(value),
            )]
        };
        let Classified { verdicts, stale } = classify(&at(10), &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!((accepted, stale), (vec![true], vec![]));
        let mut grown = at(11);
        let Classified { verdicts, stale } = classify(&grown, &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!((accepted, stale), (vec![false], vec![]));
        let verdicts = classify(&grown, &entries).verdicts;
        explain(&mut grown, &verdicts);
        assert_eq!(grown[0].message, " (baseline allows 10, measured 11)");
        let Classified { verdicts, stale } = classify(&at(9), &entries);
        let accepted = are_accepted(&verdicts);
        assert_eq!(accepted, [true]);
        assert_eq!(stale[0].found, Some(Amount::Value(9)));
        assert_eq!(
            stale[0].message(),
            "`overloaded-script`: baseline allows 10, measured 9"
        );
    }

    #[test]
    fn a_tangle_is_accepted_only_when_every_pair_is() {
        let tangle = Violation {
            rule: "dependency-cycle".into(),
            key: vec![
                ("a.gd".to_string(), "b.gd".to_string()),
                ("b.gd".to_string(), "a.gd".to_string()),
            ],
            ..Violation::default()
        };
        let one = [entry("dependency-cycle", "a.gd", "b.gd", Amount::Count(1))];
        assert_eq!(
            are_accepted(&classify(std::slice::from_ref(&tangle), &one).verdicts),
            [false]
        );
        let both = [
            one[0].clone(),
            entry("dependency-cycle", "b.gd", "a.gd", Amount::Count(1)),
        ];
        assert_eq!(are_accepted(&classify(&[tangle], &both).verdicts), [true]);
    }

    #[test]
    fn a_violation_with_no_key_is_never_accepted() {
        let keyless = Violation {
            rule: "node-search".into(),
            ..Violation::default()
        };
        assert_eq!(are_accepted(&classify(&[keyless], &[]).verdicts), [false]);
    }

    #[test]
    fn a_rewrite_lowers_and_drops_entries_and_counts_what_it_left_out() {
        // One more `y` than the entry allows is one new violation, not two.
        let violations = [
            get_node("x"),
            get_node("new"),
            get_node("new"),
            get_node("y"),
            get_node("y"),
        ];
        let entries = vec![
            entry("node-search", "a.gd", "x", Amount::Count(3)),
            entry("node-search", "a.gd", "gone", Amount::Count(1)),
            entry("node-search", "a.gd", "y", Amount::Count(1)),
        ];
        let (written, change) = update(&violations, Some(entries), BaselineUpdate::Rewrite);
        assert_eq!(
            written,
            [
                entry("node-search", "a.gd", "x", Amount::Count(1)),
                entry("node-search", "a.gd", "y", Amount::Count(1)),
            ]
        );
        let expected = BaselineChange {
            added: 0,
            removed: 1,
            lowered: 1,
            not_added: 3,
            ..BaselineChange::default()
        };
        assert_eq!(change, expected);
    }

    #[test]
    fn add_adds_new_keys_and_raises_grown_ones() {
        let violations = [get_node("x"), get_node("x"), get_node("new")];
        let entries = vec![entry("node-search", "a.gd", "x", Amount::Count(1))];
        let (written, change) = update(&violations, Some(entries), BaselineUpdate::Add);
        assert_eq!(
            written,
            [
                entry("node-search", "a.gd", "new", Amount::Count(1)),
                entry("node-search", "a.gd", "x", Amount::Count(2)),
            ]
        );
        assert_eq!((change.added, change.not_added), (2, 0));
    }

    #[test]
    fn with_no_file_a_rewrite_records_every_violation() {
        let violations = [
            get_node("x"),
            violation("overloaded-script", "a.gd", "overloaded-script", Some(7)),
        ];
        let (written, change) = update(&violations, None, BaselineUpdate::Rewrite);
        assert_eq!(
            written,
            [
                entry("node-search", "a.gd", "x", Amount::Count(1)),
                entry(
                    "overloaded-script",
                    "a.gd",
                    "overloaded-script",
                    Amount::Value(7)
                ),
            ]
        );
        assert_eq!(change.added, 2);
    }
}
