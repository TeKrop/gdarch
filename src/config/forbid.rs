//! The `[[forbid]]` tables of project rules (SPEC.md §6.4).
use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

use super::{ConfigFile, path_error, validate_message, validate_paths};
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
    /// Calls the files must not make, each a dotted chain written the way
    /// the code is: `print`, `Time.get_*`, `get_tree().create_timer`,
    /// `*.change_scene_to_file`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<Vec<String>>"))]
    pub(crate) call: Option<Spanned<Vec<Spanned<String>>>>,
    /// Class names the files must not write, engine or project, each a
    /// dotted chain the way the code writes it: `Timer`, `GameLog.Entry`,
    /// `GameLog.*`, `*Server2D`. A declaration never matches.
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
    /// What the pattern sees of each line.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Scan"))]
    pub(crate) scan: Option<Spanned<Scan>>,
    /// A `fancy-regex` pattern, flags inline, matched against each line.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Option<String>"))]
    pub(crate) pattern: Option<Spanned<String>>,
    /// `GDScript` sources the pattern must flag, each judged as a small file.
    /// None when left out.
    #[serde(rename = "match", default)]
    #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
    pub(crate) matches: Option<Vec<Spanned<String>>>,
    /// Near-miss `GDScript` sources the pattern must pass. None when left out.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
    pub(crate) no_match: Option<Vec<Spanned<String>>>,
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
    validate_paths(file, &forbid.id, paths.chain(&forbid.exclude))?;
    validate_model(file, forbid)
}

/// The config error when `forbid` mixes a matcher with the regex keys: one
/// table uses one model.
fn validate_model(file: &ConfigFile, forbid: &Forbid) -> Result<(), Error> {
    let id = forbid.id.get_ref();
    let regex_key = [
        ("pattern", forbid.pattern.is_some()),
        ("scan", forbid.scan.is_some()),
        ("match", forbid.matches.is_some()),
        ("no_match", forbid.no_match.is_some()),
    ];
    let regex_key = regex_key
        .into_iter()
        .find_map(|(key, set)| set.then_some(key));
    let matcher = [
        ("call", &forbid.call),
        ("class", &forbid.class),
        ("emit", &forbid.emit),
        ("scene_property", &forbid.scene_property),
    ];
    let matcher = matcher
        .into_iter()
        .find_map(|(field, list)| Some((field, list.as_ref()?)));
    match (matcher, regex_key) {
        (Some((field, list)), Some(key)) => {
            let message = format!(
                "{id}: `{field}` and `{key}` can't share a table, one table uses one model: \
                 move the regex to its own table"
            );
            Err(file.error(&list.span(), message))
        }
        _ => Ok(()),
    }
}
