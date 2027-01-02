//! Finds the file each load names, for the `load` matcher (SPEC.md §6.1).
use std::collections::BTreeMap;

use super::resolver::Resolver;
use crate::model::{Load, SceneFacts, ScriptFacts};

/// The files that each of `scripts` and `scenes` loads, by its path.
pub(super) fn loads(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<String, Vec<Load>> {
    let scripts = scripts
        .iter()
        .map(|script| (script.path.clone(), script_loads(script, resolver)));
    let scenes = scenes
        .iter()
        .map(|scene| (scene.path.clone(), scene_loads(scene, resolver)));
    let loads = scripts.chain(scenes);
    loads.filter(|(_, loads)| !loads.is_empty()).collect()
}

/// The file of each `preload()` and `load()` of `script` that names one with a
/// string literal or a constant.
fn script_loads(script: &ScriptFacts, resolver: &Resolver<'_>) -> Vec<Load> {
    let loads = script.references.iter().filter_map(|reference| {
        let path = resolver.loaded_path(&script.path, reference)?;
        let span = reference.span;
        Some(Load { path, span })
    });
    loads.collect()
}

/// The file of each `[ext_resource]` of `scene`, used or not: Godot loads
/// every entry (`ResourceLoaderText::load`,
/// `scene/resources/resource_format_text.cpp`, 4.7-stable, lines 452-520;
/// 4.8-stable, lines 443-508).
fn scene_loads(scene: &SceneFacts, resolver: &Resolver<'_>) -> Vec<Load> {
    let loads = scene.ext_resources.iter().filter_map(|entry| {
        let path = resolver.entry_path(&scene.path, entry.uid.as_deref(), &entry.path)?;
        let span = entry.span;
        Some(Load { path, span })
    });
    loads.collect()
}
