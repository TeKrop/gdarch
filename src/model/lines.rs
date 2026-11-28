//! The text project rules match in each scan mode (SPEC.md §6.1).
use serde::Deserialize;

/// What a project rule reads of each line: `raw`, `code` or `identifiers`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) enum Scan {
    /// The line as written.
    Raw,
    /// The line without its comment.
    #[default]
    Code,
    /// The line without its comment, with every string literal blanked.
    Identifiers,
}

/// A script's text in each [`Scan`] mode. Every view keeps the raw text's
/// lines and the character columns of what it keeps.
#[derive(Debug, Default, Clone)]
pub(crate) struct LineViews {
    /// The source as written.
    pub(crate) raw: String,
    /// The source without its comments.
    pub(crate) code: String,
    /// The source without its comments, with every string literal blanked.
    pub(crate) identifiers: String,
}

impl Scan {
    /// The word `[[forbid]]` writes in `scan`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Raw => "raw",
            Self::Code => "code",
            Self::Identifiers => "identifiers",
        }
    }
}

impl LineViews {
    /// The text in the mode `scan`.
    pub(crate) fn get(&self, scan: Scan) -> &str {
        match scan {
            Scan::Raw => &self.raw,
            Scan::Code => &self.code,
            Scan::Identifiers => &self.identifiers,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scan_name_reads_back_as_its_mode() {
        for scan in [Scan::Raw, Scan::Code, Scan::Identifiers] {
            let read: Scan = toml::Value::String(scan.name().to_string())
                .try_into()
                .unwrap();
            assert_eq!(read, scan);
        }
    }
}
