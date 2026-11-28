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

impl Amount {
    /// The count or the value.
    pub(crate) const fn number(self) -> usize {
        match self {
            Self::Count(number) | Self::Value(number) => number,
        }
    }

    /// The number alone, or `a value of N` for a threshold.
    pub(crate) fn amount(self) -> String {
        match self {
            Self::Count(count) => count.to_string(),
            Self::Value(value) => format!("a value of {value}"),
        }
    }

    /// What a run found, as `2 found` or `53 measured` for a threshold.
    pub(crate) fn found(self) -> String {
        match self {
            Self::Count(count) => format!("{count} found"),
            Self::Value(value) => format!("{value} measured"),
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
    match found {
        None => "matches no violation".to_string(),
        Some(found) if allows.accepts(found) => {
            format!("allows {}, {}", allows.amount(), found.found())
        }
        Some(_) => "doesn't fit the rule's violation".to_string(),
    }
}
