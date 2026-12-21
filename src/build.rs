//! Builds the project graph from the discovered files.
use std::collections::BTreeSet;
use std::path::PathBuf;

use rayon::prelude::*;

use crate::engine::GodotVersion;
use crate::model::{self, Position, Warning};
use crate::{graph, scene, script};

/// What [`build_project`] makes of the project files.
pub(crate) struct Built {
    pub(crate) project: model::Project,
    /// The files that are vertices: all but the `.uid` and `.import` files.
    pub(crate) files: Vec<model::SourceFile>,
    /// One per file that failed to parse, by path.
    pub(crate) parse_warnings: Vec<Warning>,
}

/// The project graph built from every file in `files`, without the
/// unresolved items of external files. `on_disk` holds every file on disk,
/// which the project keeps for `[[require]]` rules, and `extension_classes`
/// the `GDExtension` class names the config lists. `godot` is the Godot
/// version to check against. `wiring_scripts` are the files its
/// `wiring-scripts` match, and `test_files` the files its `test-files` match.
pub(crate) fn build_project(
    files: Vec<model::SourceFile>,
    on_disk: model::OnDisk,
    settings: &model::ProjectSettings,
    extension_classes: &BTreeSet<String>,
    godot: GodotVersion,
    wiring_scripts: BTreeSet<String>,
    test_files: BTreeSet<String>,
) -> Built {
    let (facts, files) = extract_facts(files, godot);
    let script_errors = facts
        .scripts
        .iter()
        .map(|s| (s.path.as_str(), s.parse_error.as_ref()));
    let scene_errors = facts
        .scenes
        .iter()
        .map(|s| (s.path.as_str(), s.parse_error.as_ref()));
    let mut errors: Vec<_> = script_errors.chain(scene_errors).collect();
    errors.sort_by_key(|&(path, _)| path);
    let parse_warnings = errors.into_iter().filter_map(parse_warning).collect();
    let mut project = graph::build(
        files.iter().map(|file| file.path.clone()).collect(),
        on_disk,
        facts,
        settings,
        extension_classes,
        godot,
        wiring_scripts,
    );
    // Only the rules read it, so the graph build doesn't take it.
    project.test_files = test_files;
    // The user can't fix an addon's code, so its unresolved items don't count (§2.3).
    project
        .unresolved
        .retain(|unresolved| !model::is_external(&unresolved.from));
    Built {
        project,
        files,
        parse_warnings,
    }
}

/// The facts extracted from `files`, with scenes read as the Godot version
/// `godot`, and the files that are vertices, the same ones
/// [`project_paths`] picks.
fn extract_facts(
    files: Vec<model::SourceFile>,
    godot: GodotVersion,
) -> (model::Facts, Vec<model::SourceFile>) {
    let scripts: Vec<model::ScriptFacts> = files
        .par_iter()
        .filter(|file| file.kind == model::FileKind::Script)
        .map(|file| script::extract(&file.path, &file.bytes))
        .collect();
    let scenes: Vec<model::SceneFacts> = files
        .par_iter()
        .filter(|file| file.kind == model::FileKind::Scene)
        .map(|file| scene::extract(&file.path, &file.bytes, godot))
        .collect();
    // A `.uid` or `.import` file is no vertex: it only feeds the uid tables.
    let (uid_files, files): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|file| file.kind.gives_uid());
    let (uid_files, import_paths): (Vec<_>, Vec<_>) =
        uid_files.par_iter().map(scene::uid_and_paths).unzip();
    let facts = model::Facts {
        scripts,
        scenes,
        uid_files: uid_files.into_iter().flatten().collect(),
        import_paths: import_paths.into_iter().flatten().collect(),
    };
    (facts, files)
}

/// The paths of the files that are vertices: all but the `.uid` and `.import` files.
pub(crate) fn project_paths(files: &[model::SourceFile]) -> Vec<String> {
    let vertices = files.iter().filter(|file| !file.kind.gives_uid());
    vertices.map(|file| file.path.clone()).collect()
}

/// The warning for the file at `path`, at its first parse error, if it has one.
fn parse_warning((path, error): (&str, Option<&model::ParseError>)) -> Option<Warning> {
    let error = error?;
    Some(Warning {
        path: PathBuf::from(path),
        is_project_path: true,
        position: Some(Position {
            line: error.line,
            column: error.column,
        }),
        message: error.message.clone(),
    })
}
