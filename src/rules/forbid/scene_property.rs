//! The grammar of a `scene_property` entry of `[[forbid]]`, and how it
//! flags property lines (SPEC.md §6.2, §6.3).
use super::ProjectRule;
use super::entries::{Entries, glob};
use crate::model::{Project, SceneProperty, Violation};

/// Checks the `scene_property` entry `text`: any character but whitespace,
/// with `*` the only special one (SPEC.md §6.2).
pub(super) fn parse(text: &str) -> Result<(), String> {
    if text.contains(char::is_whitespace) {
        return Err("holds whitespace, which an entry can't hold".to_string());
    }
    Ok(())
}

impl ProjectRule {
    /// Adds a violation for each property line of a scene or resource the
    /// rule reads whose key one of `entries` matches, naming the first in
    /// config order: over the property, keyed by its key (SPEC.md §6.3).
    pub(super) fn check_scene_properties(
        &self,
        project: &Project,
        entries: &Entries<()>,
        out: &mut Vec<Violation>,
    ) {
        let properties = self.read_scene_properties(project);
        out.extend(
            properties.filter_map(|(file, property)| {
                self.scene_property_violation(file, property, entries)
            }),
        );
    }

    /// The violation at `property` in `file`, when one of `entries` matches
    /// its key, naming the first in config order.
    fn scene_property_violation(
        &self,
        file: &str,
        property: &SceneProperty,
        entries: &Entries<()>,
    ) -> Option<Violation> {
        let mut parsed = entries.parsed.iter();
        let entry = parsed.find(|entry| glob(&entry.text, &property.key))?;
        let message = self.matched_message(&entry.text);
        Some(self.violation_at(file, property.span, message, property.key.clone()))
    }

    /// Each property line of a scene or resource the rule reads, with the
    /// file's path.
    fn read_scene_properties<'p>(
        &self,
        project: &'p Project,
    ) -> impl Iterator<Item = (&'p String, &'p SceneProperty)> {
        let scenes = self.read_files(project);
        let scenes = scenes.filter_map(|file| Some((file, project.scenes.get(file)?)));
        scenes.flat_map(|(file, scene)| {
            scene
                .properties
                .iter()
                .map(move |property| (file, property))
        })
    }
}
