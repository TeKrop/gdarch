//! The `[[forbid]]` tables of project rules (SPEC.md §6.4).
use serde::Deserialize;
use toml::Spanned;

use super::{ConfigFile, validate_message, validate_paths};
use crate::model::Error;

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
    /// Calls the files must not make, each a dotted chain written the way
    /// the code is: `print`, `Time.get_*`, `get_tree().create_timer`,
    /// `*.change_scene_to_file`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) call: Option<Spanned<Vec<Spanned<String>>>>,
    /// Class names the files must not write, engine or project, each a
    /// dotted chain the way the code writes it: `Timer`, `GameLog.Entry`,
    /// `GameLog.*`, `*Server2D`. A declaration never matches. In a scene,
    /// the type of each node the file writes one for.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) class: Option<Spanned<Vec<Spanned<String>>>>,
    /// Signals the files must not emit, each a dotted chain that ends with
    /// the signal: `*.finished` flags `tween.finished.emit()` and
    /// `tween.emit_signal("finished")`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) emit: Option<Spanned<Vec<Spanned<String>>>>,
    /// Scene and resource properties the files must not set, each a key as
    /// Godot stores it, with any quotes removed: `pivot_offset`,
    /// `theme_override_constants/separation`. `*` matches across `/`:
    /// `shader_parameter/*`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) scene_property: Option<Spanned<Vec<Spanned<String>>>>,
}

/// The config error of the first `[[forbid]]` field of `forbids` that SPEC.md
/// §6.4 rejects without reading the project.
pub(super) fn validate(file: &ConfigFile, forbids: &[Forbid]) -> Result<(), Error> {
    forbids
        .iter()
        .try_for_each(|forbid| validate_forbid(file, forbid))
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
