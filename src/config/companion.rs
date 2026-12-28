//! The `[[companion]]` tables of project rules (SPEC.md §6.8).
use serde::Deserialize;
use toml::Spanned;

use super::{ConfigFile, validate_message, validate_paths};
use crate::model::Error;

/// One `[[companion]]` table: a project rule that gives each source file a
/// companion file or folder.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[expect(
    clippy::struct_field_names,
    reason = "the fields are the keys of the table"
)]
pub(crate) struct Companion {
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

/// The config error of the first `[[companion]]` field of `companions` that
/// SPEC.md §6.8 rejects without reading the project.
pub(super) fn validate(file: &ConfigFile, companions: &[Companion]) -> Result<(), Error> {
    for table in companions {
        validate_message(file, &table.id, &table.message)?;
        let paths = [&table.glob, &table.companion];
        validate_paths(file, &table.id, paths.into_iter().chain(&table.exclude))?;
    }
    Ok(())
}
