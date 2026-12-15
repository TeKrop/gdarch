//! Runs a check on files held in memory, for unit tests: the same pipeline
//! as [`check`](crate::check) after the disk reads, with no baseline and
//! the whole project in focus.
use std::collections::BTreeSet;

use crate::discover::Discovered;
use crate::engine::GodotVersion;
use crate::model::{
    self, Error, FileKind, OnDisk, PROJECT_GODOT, ProjectSettings, SourceFile, Warning,
};
use crate::{config, project};

/// What a check on files in memory finds.
pub(crate) struct Checked {
    pub(crate) project: model::Project,
    /// Every violation that no inline allow hides, in report order.
    pub(crate) violations: Vec<model::Violation>,
    /// The config warnings, then the unused suppressions.
    pub(crate) warnings: Vec<Warning>,
}

/// Checks the project of `files`, path and text pairs, as the Godot version
/// `godot` under the `gdarch.toml` text `config`. Each path exists,
/// nothing is hidden and no `exclude` pattern removes a file.
/// `project.godot`, when given, sets the project settings.
///
/// # Errors
///
/// The config error [`check`](crate::check) would return for `config`.
pub(crate) fn check(
    godot: GodotVersion,
    files: &[(&str, &str)],
    config: &str,
) -> Result<Checked, Error> {
    let config = config::from_text(config)?;
    let settings = files
        .iter()
        .find(|(path, _)| *path == PROJECT_GODOT)
        .map_or_else(ProjectSettings::default, |(_, text)| {
            project::extract(text.as_bytes())
        });
    let analyzed = crate::analyze_files(&config, discovered(files), &settings, godot, &[])?;
    Ok(Checked {
        project: analyzed.project,
        violations: analyzed.violations,
        warnings: analyzed.warnings,
    })
}

/// The project of empty files at `paths`, under the `recommended` preset.
pub(crate) fn project(paths: &[&str]) -> model::Project {
    let files: Vec<(&str, &str)> = paths.iter().map(|path| (*path, "")).collect();
    project_of(&files)
}

/// The project of `files`, path and text pairs, as Godot 4.7 under the
/// `recommended` preset.
pub(crate) fn project_of(files: &[(&str, &str)]) -> model::Project {
    project_with(GodotVersion::V4_7, files, "")
}

/// The project of `files`, path and text pairs, as the Godot version `godot`
/// under the `gdarch.toml` text `config`.
///
/// # Panics
///
/// If `config` is not a valid config.
pub(crate) fn project_with(
    godot: GodotVersion,
    files: &[(&str, &str)],
    config: &str,
) -> model::Project {
    check(godot, files, config)
        .expect("the test config is valid")
        .project
}

/// What a walk of a disk holding just `files` would find, sorted by path as
/// discovery sorts them.
fn discovered(files: &[(&str, &str)]) -> Discovered {
    let mut source_files: Vec<SourceFile> = files
        .iter()
        .filter_map(|(path, text)| source_file(path, text))
        .collect();
    source_files.sort_by(|a, b| a.path.cmp(&b.path));
    Discovered {
        files: source_files,
        used_excludes: BTreeSet::new(),
        on_disk: on_disk(files),
    }
}

/// The file at `path` holding `text`, or `None` for a kind gdarch doesn't read.
fn source_file(path: &str, text: &str) -> Option<SourceFile> {
    Some(SourceFile {
        path: path.to_string(),
        kind: FileKind::of(path)?,
        bytes: text.as_bytes().to_vec(),
    })
}

/// A disk with `files` and every folder above them, the root included.
fn on_disk(files: &[(&str, &str)]) -> OnDisk {
    let paths: BTreeSet<String> = files.iter().map(|(path, _)| path.to_string()).collect();
    let folders = paths.iter().flat_map(|path| {
        path.match_indices('/')
            .map(|(end, _)| path[..end].to_string())
    });
    let mut existing: BTreeSet<String> = folders.chain([String::new()]).collect();
    existing.extend(paths.iter().cloned());
    OnDisk {
        existing,
        hidden: BTreeSet::new(),
        files: paths,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disk_holds_each_file_and_every_folder_above_it() {
        let disk = on_disk(&[("app/ui/hud.gd", ""), ("icon.png", "")]);
        let existing: Vec<&str> = disk.existing.iter().map(String::as_str).collect();
        assert_eq!(existing, ["", "app", "app/ui", "app/ui/hud.gd", "icon.png"]);
        assert_eq!(disk.files.len(), 2);
    }

    #[test]
    fn project_godot_sets_the_settings() {
        let files = [
            (PROJECT_GODOT, "[autoload]\nEvents=\"*res://events.gd\"\n"),
            ("events.gd", "extends Node\n"),
        ];
        let checked = check(GodotVersion::V4_7, &files, "").expect("valid config");
        assert_eq!(checked.project.autoloads[0].name, "Events");
        assert_eq!(checked.project.files, ["events.gd"]);
    }

    #[test]
    fn a_bad_config_is_an_error() {
        assert!(check(GodotVersion::V4_7, &[("a.gd", "")], "preset = 1").is_err());
    }

    #[test]
    fn an_exclude_entry_removes_no_file_in_memory() {
        let checked = check(GodotVersion::V4_7, &[("a.gd", "")], "exclude = [\"a.gd\"]");
        let warnings = checked.expect("valid config").warnings;
        let messages: Vec<&str> = warnings.iter().map(|w| w.message.as_str()).collect();
        assert_eq!(messages, ["exclude entry `a.gd` removes no file"]);
    }
}
