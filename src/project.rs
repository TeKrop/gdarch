//! Reads `project.godot`: the autoloads, the global groups, the main scene,
//! the script templates folder and the project data folder.
use crate::model::{Autoload, ProjectSettings, ResourcePath};
use crate::text;

/// What the `project.godot` file holding `bytes` declares.
pub(crate) fn extract(bytes: &[u8]) -> ProjectSettings {
    let text = text::decode(bytes);
    let mut settings = ProjectSettings::default();
    // shortcut: a syntax error in project.godot is silent, since `unparsed`
    // counts project files. Warn on it if a broken autoload goes unnoticed.
    let sections = text::parse(&text).sections;
    let properties = sections.iter().flat_map(|section| {
        section
            .properties
            .iter()
            .map(move |property| (section.tag, property))
    });
    for (tag, property) in properties {
        match (tag, property.key.as_str()) {
            ("autoload", _) => settings.autoloads.extend(autoload(property)),
            ("global_group", name) => settings.global_groups.push(name.to_string()),
            ("application", "run/main_scene") => {
                settings.main_scene = property.value.text().map(|path| ResourcePath {
                    path: path.to_string(),
                    span: property.span,
                });
            }
            // Godot names the folder `godot` only for `false`
            // (`core/config/project_settings.cpp`, 4.7-stable, lines 885-886).
            ("application", "config/use_hidden_project_data_directory") => {
                settings.visible_data_folder = property.value.text() == Some("false");
            }
            ("editor", "script/templates_search_path") => {
                settings.templates_search_path = property.value.text().map(str::to_string);
            }
            _ => {}
        }
    }
    settings
}

/// The entry `Name="*res://x.gd"`, where `*` marks a singleton.
fn autoload(property: &text::Property<'_>) -> Option<Autoload> {
    let value = property.value.text()?;
    let path = value.strip_prefix('*');
    Some(Autoload {
        name: property.key.clone(),
        path: path.unwrap_or(value).to_string(),
        singleton: path.is_some(),
        span: property.span,
    })
}

#[cfg(test)]
mod tests {
    #![expect(clippy::disallowed_methods, reason = "the test reads its fixture")]

    use super::*;

    #[test]
    fn extract_reads_the_project_settings() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/facts/project.godot"
        );
        insta::assert_json_snapshot!(extract(&std::fs::read(path).unwrap()));
    }
}
