//! Reads `gdarch.toml` and writes the starter file `init` creates.
#![expect(
    clippy::disallowed_methods,
    reason = "config reads and writes gdarch.toml"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Deserialize;
use toml::Spanned;

use crate::model::{Error, Level, Position, Warning};

const FILE_NAME: &str = "gdarch.toml";

const STARTER: &str = "\
# The gdarch config. Every key is listed at https://tekrop.github.io/gdarch/config.html
preset = \"recommended\"
";

/// The gdarch config file.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(title = "gdarch.toml"))]
struct Raw {
    /// The preset to start from: `recommended`, `strict` or a `[presets]` name.
    #[serde(default)]
    #[cfg_attr(
        test,
        schemars(with = "schema::PresetName", extend("default" = "recommended"))
    )]
    preset: Option<Spanned<String>>,
    /// Gitignore patterns, relative to the project root, for files gdarch leaves out.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    exclude: Vec<Spanned<String>>,
    /// Custom presets: an optional `extends` and rule entries like `[rules]`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "BTreeMap<String, schema::CustomPreset>"))]
    presets: BTreeMap<Spanned<String>, BTreeMap<Spanned<String>, Spanned<toml::Value>>>,
    /// Rule entries keyed by rule ID.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "BTreeMap<String, schema::RuleEntry>"))]
    rules: BTreeMap<Spanned<String>, Spanned<toml::Value>>,
}

/// A built-in preset. gdarch runs `recommended` with no `preset` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(rename_all = "lowercase"))]
pub(crate) enum Preset {
    Recommended,
    Strict,
}

impl Preset {
    const ALL: [Self; 2] = [Self::Recommended, Self::Strict];

    /// The name `gdarch.toml` writes in `preset`.
    const fn name(self) -> &'static str {
        match self {
            Self::Recommended => "recommended",
            Self::Strict => "strict",
        }
    }

    /// The built-in preset called `name`, if there is one.
    fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|preset| preset.name() == name)
    }
}

/// One `[presets.<name>]` table.
#[derive(Debug)]
struct CustomPreset {
    extends: Option<Spanned<String>>,
    rules: Vec<RuleEntry>,
}

/// A rule's level as `[rules]` sets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(schemars::JsonSchema))]
pub(crate) enum RuleLevel {
    Off,
    Warn,
    Error,
}

impl RuleLevel {
    /// The level the rule runs at, or `None` when it's off.
    pub(crate) const fn to_level(self) -> Option<Level> {
        match self {
            Self::Off => None,
            Self::Warn => Some(Level::Warn),
            Self::Error => Some(Level::Error),
        }
    }
}

/// One `[rules]` entry: a level string, or a table of `level` and settings.
#[derive(Debug)]
pub(crate) struct RuleEntry {
    pub(crate) id: Spanned<String>,
    pub(crate) level: Option<RuleLevel>,
    /// The table without `level`, for the rule to deserialize.
    pub(crate) settings: toml::Table,
    /// Where the entry's value sits, for errors about its settings.
    pub(crate) span: Range<usize>,
}

/// The config file's path and text, which turn byte spans into positions.
#[derive(Debug)]
struct ConfigFile {
    path: PathBuf,
    text: String,
}

impl ConfigFile {
    /// The 1-based line and column where `span` starts.
    fn position(&self, span: &Range<usize>) -> (usize, usize) {
        let before = self.text.get(..span.start).unwrap_or(&self.text);
        let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
        let column = before[line_start..].chars().count() + 1;
        (before.matches('\n').count() + 1, column)
    }

    fn error(&self, span: &Range<usize>, message: impl Into<String>) -> Error {
        let (line, column) = self.position(span);
        Error::Config {
            file: self.path.clone(),
            line,
            column,
            message: message.into(),
        }
    }
}

/// A loaded config. With no file, it's empty and gdarch runs `recommended`.
#[derive(Debug)]
pub(crate) struct Config {
    file: ConfigFile,
    /// The built-in preset at the root of the chosen preset's `extends` chain.
    built_in: Option<Preset>,
    /// The custom presets' entries from the root of the chain to the chosen
    /// preset, then `[rules]`. A later layer wins.
    layers: Vec<Vec<RuleEntry>>,
    exclude_entries: Vec<Spanned<String>>,
    exclude: Gitignore,
}

impl Config {
    /// The top-level `exclude` patterns, rooted at the project root.
    pub(crate) const fn exclude(&self) -> &Gitignore {
        &self.exclude
    }

    /// The built-in preset the rule levels start from, or `None` when the
    /// chosen custom preset extends none.
    pub(crate) const fn built_in(&self) -> Option<Preset> {
        self.built_in
    }

    /// The rule entries, in the order they apply.
    pub(crate) fn layers(&self) -> &[Vec<RuleEntry>] {
        &self.layers
    }

    /// A config error at `span` in the file.
    pub(crate) fn error(&self, span: &Range<usize>, message: impl Into<String>) -> Error {
        self.file.error(span, message)
    }

    /// A config warning at `span` in the file.
    pub(crate) fn warning(&self, span: &Range<usize>, message: String) -> Warning {
        let (line, column) = self.file.position(span);
        Warning {
            path: self.file.path.clone(),
            position: Some(Position { line, column }),
            message,
        }
    }

    /// One warning per `exclude` entry whose pattern isn't in `used`.
    pub(crate) fn unused_excludes(&self, used: &BTreeSet<String>) -> Vec<Warning> {
        self.exclude_entries
            .iter()
            .filter(|entry| !used.contains(entry.get_ref()))
            .map(|entry| {
                let message = format!("exclude entry `{}` removes no file", entry.get_ref());
                self.warning(&entry.span(), message)
            })
            .collect()
    }
}

/// The config at `explicit`, or `gdarch.toml` next to `project.godot` in `root`.
/// A relative `explicit` path resolves from the current directory.
pub(crate) fn load(root: &Path, explicit: Option<&Path>) -> Result<Config, Error> {
    let path = explicit.map_or_else(|| root.join(FILE_NAME), Path::to_path_buf);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if explicit.is_none() && error.kind() == io::ErrorKind::NotFound => {
            String::new()
        }
        Err(source) => return Err(Error::Io { path, source }),
    };
    parse(root, ConfigFile { path, text })
}

fn parse(root: &Path, file: ConfigFile) -> Result<Config, Error> {
    let raw: Raw = toml::from_str(&file.text)
        .map_err(|error| file.error(&error.span().unwrap_or_default(), error.message()))?;
    let rules = rule_entries(&file, raw.rules)?;
    let presets = raw
        .presets
        .into_iter()
        .map(|(name, table)| custom_preset(&file, name, table))
        .collect::<Result<_, _>>()?;
    check_extends(&file, &presets)?;
    let (built_in, mut layers) = chain(&file, raw.preset.as_ref(), presets)?;
    layers.push(rules);
    let exclude = exclude_matcher(&file, root, &raw.exclude)?;
    Ok(Config {
        file,
        built_in,
        layers,
        exclude_entries: raw.exclude,
        exclude,
    })
}

fn rule_entries(
    file: &ConfigFile,
    table: BTreeMap<Spanned<String>, Spanned<toml::Value>>,
) -> Result<Vec<RuleEntry>, Error> {
    table
        .into_iter()
        .map(|(id, value)| rule_entry(file, id, value))
        .collect()
}

/// The `[presets.<name>]` table `table`, keyed by its name. A built-in name is
/// an error, because presets never merge.
fn custom_preset(
    file: &ConfigFile,
    name: Spanned<String>,
    mut table: BTreeMap<Spanned<String>, Spanned<toml::Value>>,
) -> Result<(String, CustomPreset), Error> {
    if Preset::from_name(name.get_ref()).is_some() {
        let message = format!(
            "`{}` is a built-in preset, pick another name",
            name.get_ref()
        );
        return Err(file.error(&name.span(), message));
    }
    let extends = table
        .remove("extends")
        .map(|value| parent_name(file, value));
    let preset = CustomPreset {
        extends: extends.transpose()?,
        rules: rule_entries(file, table)?,
    };
    Ok((name.into_inner(), preset))
}

/// The preset an `extends` value names. A list is an error, because a preset
/// extends at most one other.
fn parent_name(file: &ConfigFile, value: Spanned<toml::Value>) -> Result<Spanned<String>, Error> {
    let span = value.span();
    match value.into_inner() {
        toml::Value::String(parent) => Ok(Spanned::new(span, parent)),
        _ => Err(file.error(&span, "extends: expected one preset name")),
    }
}

/// Fails on an `extends` that names no preset, or that leads back to its own preset.
fn check_extends(file: &ConfigFile, presets: &BTreeMap<String, CustomPreset>) -> Result<(), Error> {
    for (name, preset) in presets {
        check_chain(file, name, preset, presets)?;
    }
    Ok(())
}

/// Walks the `extends` chain of the preset `name` up to a built-in, a preset
/// with no `extends`, or a preset it already passed.
fn check_chain(
    file: &ConfigFile,
    name: &str,
    preset: &CustomPreset,
    presets: &BTreeMap<String, CustomPreset>,
) -> Result<(), Error> {
    let mut seen = BTreeSet::from([name]);
    let mut next = preset.extends.as_ref();
    while let Some(parent) = next {
        let parent_name = parent.get_ref().as_str();
        if Preset::from_name(parent_name).is_some() {
            return Ok(());
        }
        let Some(custom) = presets.get(parent_name) else {
            return Err(unknown_preset(file, &parent.span(), parent_name, presets));
        };
        if parent_name == name {
            let span = preset.extends.as_ref().map_or_default(Spanned::span);
            let message = format!("preset `{name}` extends itself through its `extends` chain");
            return Err(file.error(&span, message));
        }
        // A loop that doesn't reach `name` fails when its own presets come up.
        if !seen.insert(parent_name) {
            return Ok(());
        }
        next = custom.extends.as_ref();
    }
    Ok(())
}

/// The built-in preset at the root of `chosen`'s chain, and the entries of each
/// custom preset on it from the root down. `check_extends` already ran, so only
/// `chosen` itself can name an unknown preset.
fn chain(
    file: &ConfigFile,
    chosen: Option<&Spanned<String>>,
    mut presets: BTreeMap<String, CustomPreset>,
) -> Result<(Option<Preset>, Vec<Vec<RuleEntry>>), Error> {
    let Some(chosen) = chosen else {
        return Ok((Some(Preset::Recommended), Vec::new()));
    };
    let mut layers = Vec::new();
    let mut next = Some(chosen.clone());
    let built_in = loop {
        let Some(name) = next else { break None };
        if let Some(preset) = Preset::from_name(name.get_ref()) {
            break Some(preset);
        }
        let Some(custom) = presets.remove(name.get_ref()) else {
            return Err(unknown_preset(file, &name.span(), name.get_ref(), &presets));
        };
        layers.push(custom.rules);
        next = custom.extends;
    };
    layers.reverse();
    Ok((built_in, layers))
}

/// The error for `name` at `span`, which is neither a built-in nor a custom preset.
fn unknown_preset(
    file: &ConfigFile,
    span: &Range<usize>,
    name: &str,
    presets: &BTreeMap<String, CustomPreset>,
) -> Error {
    let built_in = Preset::ALL.iter().map(|preset| preset.name());
    let known: Vec<String> = built_in
        .chain(presets.keys().map(String::as_str))
        .map(|known| format!("`{known}`"))
        .collect();
    let message = format!(
        "unknown preset `{name}`, expected one of {}",
        known.join(", ")
    );
    file.error(span, message)
}

fn rule_entry(
    file: &ConfigFile,
    id: Spanned<String>,
    value: Spanned<toml::Value>,
) -> Result<RuleEntry, Error> {
    let span = value.span();
    let (level, settings) = match value.into_inner() {
        toml::Value::Table(mut table) => {
            let level = table.remove("level");
            let level = level.map(|level| rule_level(file, level, &span));
            (level.transpose()?, table)
        }
        level => (Some(rule_level(file, level, &span)?), toml::Table::new()),
    };
    Ok(RuleEntry {
        id,
        level,
        settings,
        span,
    })
}

fn rule_level(
    file: &ConfigFile,
    value: toml::Value,
    span: &Range<usize>,
) -> Result<RuleLevel, Error> {
    value
        .try_into()
        .map_err(|error: toml::de::Error| file.error(span, format!("level: {}", error.message())))
}

/// The matcher for the top-level `exclude` patterns.
fn exclude_matcher(
    file: &ConfigFile,
    root: &Path,
    entries: &[Spanned<String>],
) -> Result<Gitignore, Error> {
    let mut builder = GitignoreBuilder::new(root);
    for entry in entries {
        let pattern = entry.get_ref();
        if pattern.contains("res://") {
            return Err(file.error(
                &entry.span(),
                format!("`{pattern}` is a res:// path, write it relative to the project root"),
            ));
        }
        builder
            .add_line(None, pattern)
            .map_err(|error| file.error(&entry.span(), error.to_string()))?;
    }
    builder
        .build()
        .map_err(|error| file.error(&(0..0), error.to_string()))
}

/// Writes the starter `gdarch.toml` in `root`, never over an existing one.
pub(crate) fn init(root: &Path) -> Result<(), Error> {
    let path = root.join(FILE_NAME);
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .and_then(|mut file| {
            file.write_all(STARTER.as_bytes()).inspect_err(|_| {
                // A partial file would make the next init refuse to run.
                let _ = std::fs::remove_file(&path);
            })
        });
    written.map_err(|source| init_error(path, source))
}

/// The error for a failed `init`, worded for a `gdarch.toml` that already exists.
fn init_error(path: PathBuf, source: io::Error) -> Error {
    let source = if source.kind() == io::ErrorKind::AlreadyExists {
        io::Error::new(
            source.kind(),
            "already exists, and init never overwrites it",
        )
    } else {
        source
    };
    Error::Io { path, source }
}

/// Types that only describe the config file to `schemars`.
#[cfg(test)]
#[expect(dead_code, reason = "only schemars reads these types")]
mod schema {
    use std::collections::BTreeMap;

    use super::{Preset, RuleLevel};

    /// A built-in preset, or the name of a custom one.
    #[derive(schemars::JsonSchema)]
    #[schemars(untagged)]
    pub(super) enum PresetName {
        BuiltIn(Preset),
        Custom(String),
    }

    /// A custom preset: the preset it extends, and rule entries keyed by rule ID.
    #[derive(schemars::JsonSchema)]
    pub(super) struct CustomPreset {
        extends: Option<PresetName>,
        #[schemars(flatten)]
        rules: BTreeMap<String, RuleEntry>,
    }

    /// A level string, or a table of `level` and the rule's settings.
    #[derive(schemars::JsonSchema)]
    #[schemars(untagged)]
    pub(super) enum RuleEntry {
        Level(RuleLevel),
        Table {
            level: Option<RuleLevel>,
            #[schemars(flatten)]
            settings: BTreeMap<String, serde_json::Value>,
        },
    }
}

/// The config in `text`, as if read from `gdarch.toml` in the current directory.
#[cfg(test)]
pub(crate) fn from_text(text: &str) -> Result<Config, Error> {
    let file = ConfigFile {
        path: PathBuf::from(FILE_NAME),
        text: text.to_string(),
    };
    parse(Path::new("."), file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_committed_schema_matches_the_config_types() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(Raw)).unwrap();
        let schema = format!("{schema}\n");
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/schema/config-v1.json");
        if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
            std::fs::create_dir_all(Path::new(path).parent().unwrap()).unwrap();
            std::fs::write(path, schema).unwrap();
        } else {
            let committed = std::fs::read_to_string(path).unwrap_or_default();
            assert_eq!(committed, schema, "run `just generate` to rewrite {path}");
        }
    }
}
