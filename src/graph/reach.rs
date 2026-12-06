//! Finds the roots and uses that `unused-file` walks (SPEC.md §5.3).
use std::collections::{BTreeMap, BTreeSet};

use super::resolver::Resolver;
use crate::model::{Dependency, ProjectSettings, Reach, SceneFacts, ScriptFacts, is_external};

/// What `unused-file` walks in the project of `files`, whose files use
/// what `uses` holds.
pub(super) fn reach(
    files: &[String],
    settings: &ProjectSettings,
    import_paths: &[String],
    uses: BTreeMap<String, BTreeSet<String>>,
    resolver: &Resolver<'_>,
) -> Reach {
    let main_scene = settings.main_scene.as_ref();
    Reach {
        main_scene: main_scene.and_then(|path| resolver.resolve_path("", &path.path)),
        roots: roots(files, settings, import_paths, resolver),
        uses,
    }
}

/// The project files Godot loads with no project file using them: the
/// autoloads, every path `project.godot` or an `.import` file writes, which
/// covers the main scene, and every external file, since Godot finds editor
/// plugins only under `res://addons/` (`editor/plugins/editor_plugin_settings.cpp`,
/// 4.7-stable and build commit 5ba7e0ac, lines 76 and 207).
fn roots(
    files: &[String],
    settings: &ProjectSettings,
    import_paths: &[String],
    resolver: &Resolver<'_>,
) -> BTreeSet<String> {
    let autoloads = settings.autoloads.iter().map(|autoload| &autoload.path);
    let paths = autoloads
        .chain(&settings.resource_paths)
        .chain(import_paths);
    let resolved = paths.filter_map(|path| resolver.resolve_path("", path));
    let external = files.iter().filter(|file| is_external(file)).cloned();
    resolved.chain(external).collect()
}

/// The project files each project file uses: its `dependencies`, which
/// hold the ones the scene factory drop removed, every `ext_resource` of a
/// scene or resource, which Godot loads with it, and every `res://` or
/// `uid://` path it writes.
pub(super) fn uses<'d>(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    dependencies: impl IntoIterator<Item = &'d Dependency>,
    resolver: &Resolver<'_>,
) -> BTreeMap<String, BTreeSet<String>> {
    let mut uses: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for dependency in dependencies {
        add(&mut uses, &dependency.from, [dependency.to.clone()]);
    }
    for scene in scenes {
        let entries = scene.ext_resources.iter();
        let loaded = entries.filter_map(|entry| resolver.resolve_ext(scene, &entry.id));
        let written = scene.resource_paths.iter();
        let named = written.filter_map(|path| resolver.resolve_path("", &path.path));
        add(&mut uses, &scene.path, loaded.chain(named));
    }
    for script in scripts {
        let written = script.resource_paths.iter();
        let named = written.filter_map(|path| resolver.resolve_path("", &path.path));
        add(&mut uses, &script.path, named);
    }
    uses
}

/// Adds each of `targets` but `from` itself to the uses of `from`.
fn add(
    uses: &mut BTreeMap<String, BTreeSet<String>>,
    from: &str,
    targets: impl IntoIterator<Item = String>,
) {
    for target in targets.into_iter().filter(|target| target != from) {
        uses.entry(from.to_string()).or_default().insert(target);
    }
}
