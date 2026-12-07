//! The `[[require]]` tables of project rules (SPEC.md §6.7).
use serde::Deserialize;
use toml::Spanned;

use super::ConfigFile;
use super::forbid::{validate_message, validate_paths};
use crate::model::Error;

/// One `[[require]]` table: a project rule that gives each source file a
/// companion file or folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Require {
    /// The rule's kebab-case ID, which `[rules]` and custom presets name.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) id: Spanned<String>,
    /// What the violation says, on one line, before ``Missing `<companion>`.``
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) message: Spanned<String>,
    /// The source files, as one glob relative to the project root: `*`
    /// matches within a path segment and `**` at any depth.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) glob: Spanned<String>,
    /// Gitignore patterns for files of `glob` that need no companion.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) exclude: Vec<Spanned<String>>,
    /// The path each source needs. `{n}` is the text the n-th wildcard of
    /// `glob` matched, and a trailing `/` means a folder.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) companion: Spanned<String>,
}

/// The config error of the first `[[require]]` field of `requires` that
/// SPEC.md §6.7 rejects without reading the project.
pub(super) fn validate(file: &ConfigFile, requires: &[Require]) -> Result<(), Error> {
    for require in requires {
        validate_message(file, &require.id, &require.message)?;
        let paths = [&require.glob, &require.companion];
        validate_paths(file, &require.id, paths.into_iter().chain(&require.exclude))?;
    }
    Ok(())
}
