//! A baseline entry: how many violations of one rule and key the baseline
//! accepts (SPEC.md §9).
use serde::Serialize;

/// The rule ID a stale baseline entry reports under. No rule has a page or
/// a check under it, and no project rule may take it.
pub(crate) const STALE_RULE: &str = "stale-baseline-entry";

/// One entry of `gdarch-baseline.json`, also the record of a stale entry in
/// the `json` document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(deny_unknown_fields))]
pub(crate) struct BaselineEntry {
    pub(crate) rule: String,
    pub(crate) path: String,
    pub(crate) key: String,
    #[serde(flatten)]
    pub(crate) allows: Amount,
}

/// What an entry accepts, or what a run found for one rule, path and key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(
    test,
    derive(schemars::JsonSchema),
    schemars(rename_all = "snake_case")
)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Amount {
    /// How many violations hold the key.
    Count(usize),
    /// The measured value of a threshold rule (SPEC.md §9.3).
    Value(usize),
}

impl Amount {
    /// Whether an entry that allows `self` accepts `found`: the same kind,
    /// and no more.
    pub(crate) const fn accepts(self, found: Self) -> bool {
        match (self, found) {
            (Self::Count(allowed), Self::Count(found))
            | (Self::Value(allowed), Self::Value(found)) => found <= allowed,
            _ => false,
        }
    }
}

impl Amount {
    /// The count or the value.
    pub(crate) const fn number(self) -> usize {
        match self {
            Self::Count(number) | Self::Value(number) => number,
        }
    }

    /// What a run found, as `found 2` or `measured 53` for a threshold.
    pub(crate) fn found(self) -> String {
        match self {
            Self::Count(count) => format!("found {count}"),
            Self::Value(value) => format!("measured {value}"),
        }
    }
}

/// `baseline allows 2, found 1`, the one wording for a stale entry and a
/// violation that grew past its entry.
pub(crate) fn allows_found(allows: Amount, found: Amount) -> String {
    format!("baseline allows {}, {}", allows.number(), found.found())
}

/// An entry that matches nothing, or allows more than the run found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StaleEntry {
    pub(crate) entry: BaselineEntry,
    /// What the run found for the entry's rule, path and key, if anything.
    pub(crate) found: Option<Amount>,
}

impl StaleEntry {
    /// The entry's rule and key, the key left out when it is the rule ID,
    /// then why the entry is stale. The summary says how to fix it.
    pub(crate) fn message(&self) -> String {
        let BaselineEntry {
            rule, key, allows, ..
        } = &self.entry;
        let found = mismatch(*allows, self.found);
        if key == rule.as_str() {
            return format!("`{rule}`: {found}");
        }
        format!("`{rule}` `{key}`: {found}")
    }
}

/// How what a run `found` differs from what an entry `allows`.
fn mismatch(allows: Amount, found: Option<Amount>) -> String {
    match found {
        None => "matches no violation".to_string(),
        Some(found) if allows.accepts(found) => allows_found(allows, found),
        Some(_) => "doesn't fit the rule's violation".to_string(),
    }
}
