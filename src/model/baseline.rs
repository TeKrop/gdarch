//! A baseline entry: how many violations of one rule and key the baseline
//! accepts (SPEC.md §9).
use serde::Serialize;

/// One entry of `gdarch-baseline.json`, also the record of a stale entry in
/// the `json` document.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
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

/// An entry that matches nothing, or allows more than the run found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StaleEntry {
    pub(crate) entry: BaselineEntry,
    /// What the run found for the entry's rule, path and key, if anything.
    pub(crate) found: Option<Amount>,
}

impl StaleEntry {
    /// Why the entry is stale, ending with how to fix it.
    pub(crate) fn message(&self) -> String {
        let BaselineEntry {
            rule, key, allows, ..
        } = &self.entry;
        let found = mismatch(*allows, self.found);
        format!(
            "baseline entry `{rule}` `{key}` {found}, run `gdarch baseline` to update the baseline"
        )
    }
}

/// How what a run `found` differs from what an entry `allows`.
fn mismatch(allows: Amount, found: Option<Amount>) -> String {
    match (allows, found) {
        (_, None) => "matches no violation".to_string(),
        (Amount::Count(allowed), Some(Amount::Count(found))) => {
            format!("allows {allowed}, {found} found")
        }
        (Amount::Value(allowed), Some(Amount::Value(found))) => {
            format!("allows a value of {allowed}, {found} measured")
        }
        (_, Some(_)) => "doesn't fit the rule's violation".to_string(),
    }
}
