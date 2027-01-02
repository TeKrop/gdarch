//! The `[[forbid]]` tables of project rules (SPEC.md §6.4).
use serde::Deserialize;
use toml::Spanned;

use super::{ConfigFile, validate_read_files};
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
    /// Fields the files must not write, each a dotted chain that ends with
    /// the field, without indexes: `board.piles` flags
    /// `board.piles[1][0] = c`, `board.piles.append(c)` and
    /// `board.set("piles", c)`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) write: Option<Spanned<Vec<Spanned<String>>>>,
    /// Methods the files must not declare, each a name: `_input`,
    /// `_*process`. A `func` or `static func` counts, in an inner class too.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) func: Option<Spanned<Vec<Spanned<String>>>>,
    /// Member variables the files must not declare without `@export`, each a
    /// name: `state`, `_cached_*`, or `*` for every one. A local variable
    /// never matches.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) var: Option<Spanned<Vec<Spanned<String>>>>,
    /// Files the files must not load, each a glob relative to the project
    /// root: `app/**/*.png`, or `art/` for every file below it. A `load()` or
    /// `preload()` in a script and an `[ext_resource]` in a scene count.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) load: Option<Spanned<Vec<Spanned<String>>>>,
}

/// The config error of the first `[[forbid]]` field of `forbids` that SPEC.md
/// §6.4 rejects without reading the project.
pub(super) fn validate(file: &ConfigFile, forbids: &[Forbid]) -> Result<(), Error> {
    forbids.iter().try_for_each(|table| {
        let paths = table.paths.as_ref();
        validate_read_files(file, &table.id, &table.message, paths, &table.exclude)
    })
}
