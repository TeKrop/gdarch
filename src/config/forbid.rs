//! The `[[forbid]]` tables of project rules (SPEC.md §6.4).
use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use toml::Spanned;

use super::{ConfigFile, res_path_error};
use crate::model::{Error, Scan};

/// One `[[forbid]]` table: a project rule.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Forbid {
    /// The rule's kebab-case ID, which `[rules]` and custom presets name.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) id: Spanned<String>,
    /// What the violation says, on one line.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) message: Spanned<String>,
    /// The files the rule reads, as globs relative to the project root.
    /// Every project file when left out.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) paths: Option<Spanned<Vec<Spanned<String>>>>,
    /// Gitignore patterns for files of `paths` the rule doesn't read.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) exclude: Vec<Spanned<String>>,
    /// What the pattern sees of each line.
    #[serde(default)]
    pub(crate) scan: Scan,
    /// A `fancy-regex` pattern, flags inline, matched against each line.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) pattern: Spanned<String>,
    /// `GDScript` sources the pattern must flag, each judged as a small file.
    /// None when left out.
    #[serde(rename = "match", default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) matches: Vec<Spanned<String>>,
    /// Near-miss `GDScript` sources the pattern must pass. None when left out.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    pub(crate) no_match: Vec<Spanned<String>>,
}

/// One `[vars.<name>]` table: what `<<name>>` stands for in a pattern.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) struct Var {
    /// The files the regex reads, as a glob relative to the project root.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) glob: Spanned<String>,
    /// A `fancy-regex` matched against each raw line of those files. The
    /// first group of each match is one capture.
    #[cfg_attr(test, schemars(with = "String"))]
    pub(crate) regex: Spanned<String>,
}

/// The config error of the first `[[forbid]]` field of `forbids` that SPEC.md
/// §6.4 rejects without reading the project, then of the first glob of `vars`.
/// A variable's regex compiles when gdarch reads the variable's files.
pub(super) fn validate(
    file: &ConfigFile,
    forbids: &[Forbid],
    vars: &BTreeMap<Spanned<String>, Var>,
) -> Result<(), Error> {
    for forbid in forbids {
        validate_forbid(file, forbid)?;
    }
    for (name, var) in vars {
        if let Some(message) = path_error(var.glob.get_ref()) {
            let message = format!("vars.{}: {message}", name.get_ref());
            return Err(file.error(&var.glob.span(), message));
        }
    }
    Ok(())
}

/// The config error of the first field of `forbid` that SPEC.md §6.4 rejects
/// without reading the project.
fn validate_forbid(file: &ConfigFile, forbid: &Forbid) -> Result<(), Error> {
    let id = forbid.id.get_ref();
    validate_message(file, &forbid.id, &forbid.message)?;
    if let Some(paths) = &forbid.paths
        && paths.get_ref().is_empty()
    {
        let message = format!("{id}: `paths` is empty, leave it out to read every project file");
        return Err(file.error(&paths.span(), message));
    }
    let paths = forbid.paths.iter().flat_map(Spanned::get_ref);
    validate_paths(file, &forbid.id, paths.chain(&forbid.exclude))
}

/// The config error when `message`, the message of the project rule `id`,
/// isn't one line of text.
pub(super) fn validate_message(
    file: &ConfigFile,
    id: &Spanned<String>,
    message: &Spanned<String>,
) -> Result<(), Error> {
    let text = message.get_ref();
    if text.trim().is_empty() || text.contains('\n') {
        let text = format!("{}: `message` must be one line of text", id.get_ref());
        return Err(file.error(&message.span(), text));
    }
    Ok(())
}

/// The config error of the first of `paths`, paths of the project rule `id`,
/// that can't name project files.
pub(super) fn validate_paths<'a>(
    file: &ConfigFile,
    id: &Spanned<String>,
    paths: impl IntoIterator<Item = &'a Spanned<String>>,
) -> Result<(), Error> {
    for entry in paths {
        if let Some(message) = path_error(entry.get_ref()) {
            let message = format!("{}: {message}", id.get_ref());
            return Err(file.error(&entry.span(), message));
        }
    }
    Ok(())
}

/// Why the project rule glob `pattern` can't name project files, if it can't.
fn path_error(pattern: &str) -> Option<String> {
    if pattern.is_empty() {
        Some("a path can't be empty".to_string())
    } else if pattern.starts_with('/') || Path::new(pattern).is_absolute() {
        Some(format!(
            "`{pattern}` is absolute, write it relative to the project root"
        ))
    } else if pattern.split('/').any(|segment| segment == "..") {
        Some(format!("`{pattern}` leaves the project with `..`"))
    } else {
        res_path_error(pattern)
    }
}
