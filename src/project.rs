//! Reads `project.godot`: the autoloads, the global groups and the main scene.
use crate::model::{Autoload, ProjectSettings};
use crate::scene::text;

/// What the `project.godot` file holding `bytes` declares.
pub(crate) fn extract(bytes: &[u8]) -> ProjectSettings {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = String::from_utf8_lossy(bytes);
    let mut settings = ProjectSettings::default();
    for section in text::parse(&text) {
        for property in &section.properties {
            match (section.tag, property.key.as_str()) {
                ("autoload", _) => settings.autoloads.extend(autoload(property)),
                ("global_group", name) => settings.global_groups.push(name.to_string()),
                ("application", "run/main_scene") => {
                    settings.main_scene = property.value.text().map(str::to_string);
                }
                _ => {}
            }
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
        line: property.line,
    })
}

#[cfg(test)]
mod tests {
    #![expect(clippy::disallowed_methods, reason = "the test reads its fixture")]

    use super::*;

    #[test]
    fn extract_reads_autoloads_global_groups_and_the_main_scene() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/facts/project.godot"
        );
        insta::assert_json_snapshot!(extract(&std::fs::read(path).unwrap()));
    }
}
