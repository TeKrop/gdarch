//! Finds the resource paths that name nothing on disk, for `missing-resource-path`.
use super::resolver::Resolver;
use crate::model::{ExtResource, MissingPath, ProjectSettings, SceneFacts, ScriptFacts};

/// The file whose paths the main scene and the autoloads are.
const PROJECT_GODOT: &str = "project.godot";

/// Every path that resolves to nothing, sorted: the complete `res://` and
/// `uid://` strings of scripts, scenes and resources, every `ext_resource`,
/// and the main scene and autoloads of `project.godot` (SPEC.md §5.3).
pub(super) fn missing_paths(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    settings: &ProjectSettings,
    resolver: &Resolver<'_>,
) -> Vec<MissingPath> {
    let script_paths = scripts
        .iter()
        .flat_map(|script| script.resource_paths.iter().map(move |p| (&script.path, p)));
    let scene_paths = scenes
        .iter()
        .flat_map(|scene| scene.resource_paths.iter().map(move |p| (&scene.path, p)));
    let written = script_paths
        .chain(scene_paths)
        .map(|(from, path)| MissingPath {
            from: from.clone(),
            line: path.line,
            path: path.path.clone(),
        });
    let main_scene = settings.main_scene.iter().map(|scene| MissingPath {
        from: PROJECT_GODOT.to_string(),
        line: scene.line,
        path: scene.path.clone(),
    });
    let autoloads = settings.autoloads.iter().map(|autoload| MissingPath {
        from: PROJECT_GODOT.to_string(),
        line: autoload.line,
        path: autoload.path.clone(),
    });
    let mut missing: Vec<MissingPath> = written
        .chain(main_scene)
        .chain(autoloads)
        .filter(|missing| !resolver.exists("", &missing.path))
        .collect();
    let entries = scenes
        .iter()
        .flat_map(|scene| scene.ext_resources.iter().map(move |entry| (scene, entry)));
    missing
        .extend(entries.filter_map(|(scene, entry)| missing_entry(&scene.path, entry, resolver)));
    missing.sort();
    missing
}

/// The `ext_resource` `entry` of the scene `from` when it resolves to
/// nothing, named by its `uid` when it has one. Godot loads by a known uid
/// whatever the path says, and warns on an unknown uid before it falls back
/// to the path (`scene/resources/resource_format_text.cpp`, 4.7-stable,
/// lines 491-504).
fn missing_entry(from: &str, entry: &ExtResource, resolver: &Resolver<'_>) -> Option<MissingPath> {
    let (path, found) = match &entry.uid {
        Some(uid) => (uid, resolver.is_known_uid(uid)),
        None => (&entry.path, resolver.exists(from, &entry.path)),
    };
    (!found).then(|| MissingPath {
        from: from.to_string(),
        line: entry.line,
        path: path.clone(),
    })
}
