//! Finds the resource paths that name nothing on disk, for `missing-resource-path`.
use super::resolver::Resolver;
use crate::model::{
    ExtResource, MissingPath, PROJECT_GODOT, ProjectSettings, ResourcePath, SceneFacts, ScriptFacts,
};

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
        .flat_map(|script| written(&script.path, &script.resource_paths));
    let scene_paths = scenes
        .iter()
        .flat_map(|scene| written(&scene.path, &scene.resource_paths));
    let autoloads = settings.autoloads.iter().map(|autoload| MissingPath {
        from: PROJECT_GODOT.to_string(),
        span: autoload.span,
        path: autoload.path.clone(),
    });
    let main_scene = written(PROJECT_GODOT, settings.main_scene.as_slice());
    // Each of these starts with `res://` or `uid://`, so no folder is
    // needed to resolve it.
    let mut missing: Vec<MissingPath> = script_paths
        .chain(scene_paths)
        .chain(main_scene)
        .chain(autoloads)
        .filter(|missing| resolver.names_nothing("", &missing.path))
        .collect();
    let entries = scenes
        .iter()
        .flat_map(|scene| scene.ext_resources.iter().map(move |entry| (scene, entry)));
    missing
        .extend(entries.filter_map(|(scene, entry)| missing_entry(&scene.path, entry, resolver)));
    missing.sort();
    missing
}

/// Each of `paths`, written in the file `from`, as a path that may be missing.
fn written<'p>(from: &'p str, paths: &'p [ResourcePath]) -> impl Iterator<Item = MissingPath> {
    paths.iter().map(move |path| MissingPath {
        from: from.to_string(),
        span: path.span,
        path: path.path.clone(),
    })
}

/// The `ext_resource` `entry` of the scene `from` when it resolves to
/// nothing, named by its `uid` when it has one. Godot loads by a known uid
/// whatever the path says, and warns on an unknown uid before it falls back
/// to the path (`scene/resources/resource_format_text.cpp`, 4.7-stable,
/// lines 491-504; 4.8-stable, lines 479-492). It skips the warning in the editor when the file at the
/// path has that uid, which gdarch can't tell for a binary resource, whose
/// header holds the uid (`core/io/resource_format_binary.cpp`, 4.7-stable,
/// lines 978-986; 4.8-stable, lines 969-977). So such a file passes.
fn missing_entry(from: &str, entry: &ExtResource, resolver: &Resolver<'_>) -> Option<MissingPath> {
    let (path, missing) = match &entry.uid {
        Some(uid) => (uid, uid_missing(from, uid, &entry.path, resolver)),
        None => (&entry.path, resolver.names_nothing(from, &entry.path)),
    };
    missing.then(|| MissingPath {
        from: from.to_string(),
        span: entry.span,
        path: path.clone(),
    })
}

/// Whether the `ext_resource` `uid` of the scene `from` is missing: no file
/// has it, and `path` is not a file whose uid gdarch can't read.
fn uid_missing(from: &str, uid: &str, path: &str, resolver: &Resolver<'_>) -> bool {
    !resolver.is_known_uid(uid) && !resolver.has_unreadable_uid(from, path)
}
