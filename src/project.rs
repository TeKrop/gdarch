//! Reads `project.godot`: the autoloads, the global groups, the main scene,
//! the script templates folder, the project data folder and the Godot
//! version, and resolves the target Godot version from it.
use std::path::{Path, PathBuf};

use crate::discover;
use crate::engine::GodotVersion;
use crate::model::{
    Autoload, Error, PROJECT_GODOT, ProjectSettings, ResourcePath, TargetGodot, Warning,
};
use crate::text;

/// The bus layout Godot loads, when it exists, while `project.godot` sets
/// no `audio/buses/default_bus_layout` (`core/config/project_settings.cpp`,
/// 4.7-stable, line 1753; build commit 5ba7e0ac, line 1801;
/// `servers/audio/audio_server.cpp`, 4.7-stable, lines 1642-1650; build
/// commit 5ba7e0ac, lines 1471-1479).
const DEFAULT_BUS_LAYOUT: &str = "res://default_bus_layout.tres";

/// What [`read`] finds in `root`'s `project.godot`.
pub(crate) struct ProjectRead {
    /// What `project.godot` declares.
    pub(crate) settings: ProjectSettings,
    /// The Godot version to check as.
    pub(crate) godot: TargetGodot,
    /// The warning on a declared version gdarch doesn't support.
    pub(crate) warning: Option<Warning>,
}

/// What `root`'s `project.godot` declares, the Godot version to check as,
/// `godot` when given, and the warning on a declared version gdarch doesn't
/// support.
///
/// # Errors
///
/// [`Error::Io`] when it can't be read, and [`Error::Godot3`] when it is a
/// Godot 3 project's.
pub(crate) fn read(root: &Path, godot: Option<GodotVersion>) -> Result<ProjectRead, Error> {
    let settings = extract(&discover::project_godot(root)?);
    if is_godot_3(&settings) {
        let from_cwd = discover::root_from_cwd(root);
        let path = PathBuf::from(format!("{from_cwd}{PROJECT_GODOT}"));
        return Err(Error::Godot3 { path });
    }
    let (godot, warning) = target_godot(&settings, godot);
    Ok(ProjectRead {
        settings,
        godot,
        warning,
    })
}

/// What the `project.godot` file holding `bytes` declares.
pub(crate) fn extract(bytes: &[u8]) -> ProjectSettings {
    let text = text::decode(bytes);
    let mut settings = ProjectSettings::default();
    // shortcut: a syntax error in project.godot is silent, since `unparsed`
    // counts project files. Warn on it if a broken autoload goes unnoticed.
    let parsed = text::parse(&text);
    // Godot 3 writes 4, Godot 4.0 and later 5 (`core/project_settings.h`,
    // 3.6-stable, line 150; `core/config/project_settings.h`, 4.7-stable, line 161; 4.8-rc2, line 164).
    settings.config_version = parsed
        .preamble
        .iter()
        .find(|property| property.key == "config_version")
        .and_then(|property| property.value.text()?.parse().ok());
    let sections = parsed.sections;
    let properties = sections.iter().flat_map(|section| {
        section
            .properties
            .iter()
            .map(move |property| (section.tag, property))
    });
    settings.resource_paths = resource_paths(properties.clone());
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
            // (`core/config/project_settings.cpp`, 4.7-stable, lines 885-886; 4.8-rc2,
            // lines 901-902).
            ("application", "config/use_hidden_project_data_directory") => {
                settings.visible_data_folder = property.value.text() == Some("false");
            }
            // The editor writes its own `major.minor` among the feature tags
            // on every save (`core/config/project_settings.cpp`, 4.7-stable,
            // lines 1222-1248; 4.8-rc2, lines 1238-1264).
            ("application", "config/features") => {
                (settings.declared_godot, settings.declared_godot_number) =
                    declared_godot(&property.value).unzip();
            }
            ("editor", "script/templates_search_path") => {
                settings.templates_search_path = property.value.text().map(str::to_string);
            }
            _ => {}
        }
    }
    settings
}

/// Every complete `res://` or `uid://` string of the `(section, property)`
/// pairs `properties`, then [`DEFAULT_BUS_LAYOUT`] when none of them sets the
/// bus layout.
fn resource_paths<'p>(
    properties: impl Iterator<Item = (&'p str, &'p text::Property<'p>)>,
) -> Vec<String> {
    let mut paths = Vec::new();
    let mut bus_layout_set = false;
    for (tag, property) in properties {
        paths.extend(property.value.resource_paths());
        bus_layout_set |= (tag, property.key.as_str()) == ("audio", "buses/default_bus_layout");
    }
    if !bus_layout_set {
        paths.push(DEFAULT_BUS_LAYOUT.to_string());
    }
    paths
}

/// The first entry of the `config/features` array `value` that is a
/// `<digits>.<digits>` version, skipping tags such as `"Forward Plus"`, as
/// written and parsed.
fn declared_godot(value: &text::Value<'_>) -> Option<(String, (u32, u32))> {
    let (text::Value::Call { args, .. } | text::Value::List(args)) = value else {
        return None;
    };
    let mut entries = args.iter().filter_map(text::Value::text);
    entries.find_map(|entry| Some((entry.to_string(), version_number(entry)?)))
}

/// The major and minor numbers of `<digits>.<digits>`, where a number too
/// big for `u32` saturates to `u32::MAX`. `None` for any other text, such
/// as `4.7.2`.
fn version_number(text: &str) -> Option<(u32, u32)> {
    let (major, minor) = text.split_once('.')?;
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !is_number(major) || !is_number(minor) {
        return None;
    }
    // All digits, so parsing fails only on overflow.
    let number = |part: &str| part.parse().unwrap_or(u32::MAX);
    Some((number(major), number(minor)))
}

/// Whether `settings` come from a Godot 3 project, whose `config_version`
/// is below 5.
fn is_godot_3(settings: &ProjectSettings) -> bool {
    settings.config_version.is_some_and(|version| version < 5)
}

/// The Godot version to check as: `flag` when given, then the version
/// `settings` declare, then the newest supported version. A declared version
/// outside the supported list checks as the nearest one, with a warning
/// that names both, unless `flag` is given.
fn target_godot(
    settings: &ProjectSettings,
    flag: Option<GodotVersion>,
) -> (TargetGodot, Option<Warning>) {
    let declared = settings.declared_godot.clone();
    let parsed = declared.as_deref().zip(settings.declared_godot_number);
    let (version, warning) = match (flag, parsed) {
        (Some(godot), _) => (godot, None),
        (None, Some((text, number))) => declared_target(text, number),
        (None, None) => (GodotVersion::newest(), None),
    };
    (TargetGodot { version, declared }, warning)
}

/// The supported version nearest to `declared`, written as `<digits>.<digits>`
/// and parsed as `number`, with a warning when `declared` isn't supported.
fn declared_target(declared: &str, number: (u32, u32)) -> (GodotVersion, Option<Warning>) {
    let oldest = GodotVersion::oldest();
    let newest = GodotVersion::newest();
    if number < oldest.number() {
        let message = format!(
            "targets Godot {declared}; gdarch supports {oldest} and later, so it checks as {oldest}"
        );
        return (oldest, Some(project_godot_warning(message)));
    }
    if number > newest.number() {
        let message = format!(
            "targets Godot {declared}; this gdarch knows up to {newest}, so it checks as {newest}. A newer gdarch may support it"
        );
        return (newest, Some(project_godot_warning(message)));
    }
    // A version between two supported ones checks as the older one.
    let godot = GodotVersion::ALL
        .iter()
        .copied()
        .rfind(|godot| godot.number() <= number);
    (godot.unwrap_or(oldest), None)
}

/// A warning on the root's `project.godot` as a whole, which reads
/// `project.godot <message>`.
fn project_godot_warning(message: String) -> Warning {
    Warning {
        path: PathBuf::from(PROJECT_GODOT),
        is_project_path: true,
        position: None,
        message,
    }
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

    #[test]
    fn a_set_bus_layout_replaces_the_default_one() {
        let text = b"[audio]\nbuses/default_bus_layout=\"res://audio/buses.tres\"\n\n\
                     [gui]\ntheme/custom=\"uid://theme\"\n";
        assert_eq!(
            extract(text).resource_paths,
            ["res://audio/buses.tres", "uid://theme"]
        );
    }

    #[test]
    fn a_declared_version_is_digits_dot_digits_compared_as_numbers() {
        assert_eq!(version_number("4.10"), Some((4, 10)));
        assert!(version_number("4.10") > version_number("4.7"));
        assert_eq!(version_number("4.99999999999"), Some((4, u32::MAX)));
        assert_eq!(version_number("99999999999.0"), Some((u32::MAX, 0)));
        for not_a_version in ["4.7.2", "4", "4.", ".7", "v4.7", "4.7-rc2", "Forward Plus"] {
            assert_eq!(version_number(not_a_version), None, "{not_a_version}");
        }
    }
}
