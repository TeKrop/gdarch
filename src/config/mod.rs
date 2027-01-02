//! Reads `gdarch.toml` and writes the starter file `init` creates.
#![expect(
    clippy::disallowed_methods,
    reason = "config reads and writes gdarch.toml"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::Deserialize;
use toml::Spanned;
use toml::de::DeTable;

use crate::model::{Error, Level, Position, Warning, is_name_char};

mod companion;
mod forbid;
mod init;
mod require;

pub(crate) use companion::Companion;
pub(crate) use forbid::Forbid;
#[cfg(test)]
pub(crate) use init::STARTER;
pub(crate) use init::init;
pub(crate) use require::{Require, When};

const FILE_NAME: &str = "gdarch.toml";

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
    /// Class names a `GDExtension` library registers, which gdarch resolves as
    /// engine classes it knows no members of. The `class` entries of `[[forbid]]`
    /// match a listed class in scripts and scenes, and any other extension class
    /// in scenes only.
    #[serde(default, rename = "extension-classes")]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    extension_classes: Vec<Spanned<String>>,
    /// Project-relative globs of the scripts that create the project's objects and
    /// pass them to the code that uses them. `port-only-use` lets them name
    /// adapters, except as the type of a member variable, a parameter, a return
    /// value or an existing value, and `overloaded-script` doesn't flag them.
    #[serde(default, rename = "wiring-scripts")]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    wiring_scripts: Vec<Spanned<String>>,
    /// Project-relative globs of the test files, such as test suites and their
    /// helpers. They stay in the project. `unused-file` doesn't count them as
    /// users. `foreign-node-access`, `long-node-path`, `node-search`,
    /// `overloaded-script`, `port-only-use`, `private-member-access`,
    /// `public-interface` and `unused-file` don't flag them. `member-by-name`
    /// doesn't flag a name that starts with `_` in them. Every other rule
    /// treats them like any project file.
    #[serde(default, rename = "test-files")]
    #[cfg_attr(test, schemars(with = "Vec<String>"))]
    test_files: Vec<Spanned<String>>,
    /// Custom presets: an optional `extends` and rule entries like `[rules]`.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "BTreeMap<String, schema::CustomPreset>"))]
    presets: BTreeMap<Spanned<String>, RuleTable>,
    /// Rule entries keyed by rule ID.
    #[serde(default)]
    #[cfg_attr(test, schemars(with = "BTreeMap<String, schema::RuleEntry>"))]
    rules: RuleTable,
    /// Project rules: calls the scripts they cover must not make, listed in
    /// `call`, class names they must not write and node types their scenes
    /// must not hold, listed in `class`, signals they must not emit, listed
    /// in `emit`, scene properties they must not set, listed in
    /// `scene_property`, fields they must not write, listed in `write`,
    /// methods they must not declare, listed in `func`, member variables
    /// they must not declare without `@export`, listed in `var`, and files
    /// they must not load, listed in `load`.
    #[serde(default)]
    forbid: Vec<Forbid>,
    /// Project rules: a call that each script which declares a method or makes
    /// another call must also make.
    #[serde(default)]
    require: Vec<Require>,
    /// Project rules: a companion file or folder each source file needs.
    #[serde(default)]
    companion: Vec<Companion>,
}

/// Rule entries keyed by rule ID, as `[rules]` and each custom preset hold them.
type RuleTable = BTreeMap<Spanned<String>, Spanned<toml::Value>>;

/// A built-in preset. gdarch runs `recommended` with no `preset` key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(test, derive(schemars::JsonSchema), schemars(rename_all = "lowercase"))]
pub(crate) enum Preset {
    Recommended,
    Strict,
}

impl Preset {
    pub(crate) const ALL: [Self; 2] = [Self::Recommended, Self::Strict];

    /// The name `gdarch.toml` writes in `preset`.
    pub(crate) const fn name(self) -> &'static str {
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
    name: Spanned<String>,
    extends: Option<Spanned<String>>,
    rules: Vec<RuleEntry>,
}

/// A rule's level as `[rules]` or a custom preset sets it.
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

/// One `--error`, `--warn` or `--ignore` flag of `gdarch check`, which sets
/// a rule's level after every config entry (SPEC.md §7.5).
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct LevelFlag {
    /// The level the flag sets, `None` for `--ignore`.
    pub level: Option<Level>,
    /// A built-in or project rule ID, or `all` for every rule, off ones too.
    pub rule: String,
}

impl LevelFlag {
    /// The rule ID a level flag takes to set every rule, off ones too. No
    /// project rule may take it as its ID.
    pub(crate) const ALL: &str = "all";

    /// A flag that sets the rule `rule`, or every rule for `all`, to
    /// `level`, or turns it off for `None`.
    #[must_use]
    pub const fn new(level: Option<Level>, rule: String) -> Self {
        Self { level, rule }
    }

    /// The flag as the command line writes it, as in `--ignore overloaded-script`.
    pub(crate) fn command_line(&self) -> String {
        let flag = self.level.map_or("ignore", Level::name);
        format!("--{flag} {}", self.rule)
    }

    /// Whether the flag sets the rule `id`.
    pub(crate) fn targets(&self, id: &str) -> bool {
        self.rule == Self::ALL || self.rule == id
    }
}

/// One rule entry in `[rules]` or a custom preset: a level string, or a table
/// of `level` and settings.
#[derive(Debug)]
pub(crate) struct RuleEntry {
    pub(crate) id: Spanned<String>,
    pub(crate) level: Option<RuleLevel>,
    /// The custom preset that holds the entry, or `None` in `[rules]`.
    preset: Option<String>,
    /// Where the entry's value sits, for errors about its settings.
    pub(crate) span: Range<usize>,
}

impl RuleEntry {
    /// The entry's settings in `document`, the config's spanned table, without `level`.
    pub(crate) fn settings<'d>(&self, document: &DeTable<'d>) -> DeTable<'d> {
        let id = self.id.get_ref().as_str();
        let value = match &self.preset {
            Some(preset) => document
                .get("presets")
                .and_then(|presets| presets.get_ref().get(preset.as_str())),
            None => document.get("rules"),
        };
        let entry = value.and_then(|table| table.get_ref().get(id));
        let mut settings = entry
            .and_then(|entry| entry.get_ref().as_table())
            .cloned()
            .unwrap_or_default();
        settings.remove("level");
        settings
    }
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

    fn warning(&self, span: &Range<usize>, message: String) -> Warning {
        let (line, column) = self.position(span);
        Warning {
            path: self.path.clone(),
            is_project_path: false,
            position: Some(Position { line, column }),
            message,
        }
    }
}

/// A loaded config. With no file, it's empty and gdarch runs `recommended`.
#[derive(Debug)]
pub(crate) struct Config {
    file: ConfigFile,
    /// The built-in preset at the root of the chosen preset's `extends` chain.
    built_in: Option<Preset>,
    /// The entries of each custom preset on the chain from its root to the
    /// chosen preset, then `[rules]`. A later entry wins.
    entries: Vec<RuleEntry>,
    /// The entries of the custom presets off the chain, which only get checked.
    // shortcut: only rule IDs and levels get checked here, not settings, because a
    // preset may leave a required setting to its parent. Build each unchosen chain
    // once a rule has a required setting.
    unchosen_entries: Vec<RuleEntry>,
    exclude_entries: Vec<Spanned<String>>,
    exclude: Gitignore,
    extension_classes: BTreeSet<String>,
    wiring_scripts: Vec<Spanned<String>>,
    test_files: Vec<Spanned<String>>,
    forbid: Vec<Forbid>,
    require: Vec<Require>,
    companion: Vec<Companion>,
    /// The level flags of the command line, in their order. A later one wins.
    flags: Vec<LevelFlag>,
}

impl Config {
    /// The `[[forbid]]` tables, in file order.
    pub(crate) fn forbid(&self) -> &[Forbid] {
        &self.forbid
    }

    /// The `[[require]]` tables, in file order.
    pub(crate) fn require(&self) -> &[Require] {
        &self.require
    }

    /// The `[[companion]]` tables, in file order.
    pub(crate) fn companion(&self) -> &[Companion] {
        &self.companion
    }

    /// The IDs of the `[[forbid]]`, the `[[require]]` then the `[[companion]]`
    /// tables, each in file order.
    pub(crate) fn project_ids(&self) -> impl Iterator<Item = &Spanned<String>> {
        let forbid = self.forbid.iter().map(|table| &table.id);
        let require = self.require.iter().map(|table| &table.id);
        let companion = self.companion.iter().map(|table| &table.id);
        forbid.chain(require).chain(companion)
    }

    /// The `message` of each project rule, by rule ID.
    pub(crate) fn project_messages(&self) -> BTreeMap<String, String> {
        let forbid = self.forbid.iter().map(|table| (&table.id, &table.message));
        let require = self.require.iter().map(|table| (&table.id, &table.message));
        let companion = self
            .companion
            .iter()
            .map(|table| (&table.id, &table.message));
        forbid
            .chain(require)
            .chain(companion)
            .map(|(id, message)| (id.get_ref().clone(), message.get_ref().clone()))
            .collect()
    }

    /// The top-level `exclude` patterns, rooted at the project root.
    pub(crate) const fn exclude(&self) -> &Gitignore {
        &self.exclude
    }

    /// The `extension-classes` names.
    pub(crate) const fn extension_classes(&self) -> &BTreeSet<String> {
        &self.extension_classes
    }

    /// The `wiring-scripts` globs, in file order.
    pub(crate) fn wiring_scripts(&self) -> &[Spanned<String>] {
        &self.wiring_scripts
    }

    /// The `test-files` globs, in file order.
    pub(crate) fn test_files(&self) -> &[Spanned<String>] {
        &self.test_files
    }

    /// The built-in preset the rule levels start from, or `None` when the
    /// chosen custom preset extends none.
    pub(crate) const fn built_in(&self) -> Option<Preset> {
        self.built_in
    }

    /// The level flags of the command line, in their order.
    pub(crate) fn flags(&self) -> &[LevelFlag] {
        &self.flags
    }

    /// The config with the command line's level `flags`, which apply after
    /// every entry.
    pub(crate) fn with_flags(self, flags: &[LevelFlag]) -> Self {
        Self {
            flags: flags.to_vec(),
            ..self
        }
    }

    /// The rule entries that apply, in merge order.
    pub(crate) fn entries(&self) -> &[RuleEntry] {
        &self.entries
    }

    /// Every rule entry in the file, the ones that apply first.
    pub(crate) fn all_entries(&self) -> impl Iterator<Item = &RuleEntry> {
        self.entries.iter().chain(&self.unchosen_entries)
    }

    /// The file parsed again with the span of every value, for rule settings
    /// to keep the spans of their entries.
    pub(crate) fn document(&self) -> Result<DeTable<'_>, Error> {
        let document = DeTable::parse(&self.file.text).map_err(|error| {
            let span = error.span().unwrap_or_default();
            self.file.error(&span, error.message())
        })?;
        Ok(document.into_inner())
    }

    /// A config error at `span` in the file.
    pub(crate) fn error(&self, span: &Range<usize>, message: impl Into<String>) -> Error {
        self.file.error(span, message)
    }

    /// A config warning at `span` in the file.
    pub(crate) fn warning(&self, span: &Range<usize>, message: String) -> Warning {
        self.file.warning(span, message)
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
    let raw: Raw = toml::from_str(&file.text).map_err(|error| {
        let as_written = || file.error(&error.span().unwrap_or_default(), error.message());
        require::old_form_error(&file).unwrap_or_else(as_written)
    })?;
    let rules = rule_entries(&file, raw.rules, None)?;
    let mut presets = custom_presets(&file, raw.presets)?;
    let (chain, built_in) = match &raw.preset {
        Some(chosen) => ancestry(&file, chosen, &presets)?,
        None => (Vec::new(), Some(Preset::Recommended)),
    };
    let chain: Vec<String> = chain.into_iter().rev().map(str::to_owned).collect();
    let mut entries: Vec<RuleEntry> = chain
        .iter()
        .filter_map(|name| presets.remove(name))
        .flat_map(|preset| preset.rules)
        .collect();
    entries.extend(rules);
    let exclude = exclude_matcher(&file, root, &raw.exclude)?;
    let extension_classes = extension_classes(&file, raw.extension_classes)?;
    forbid::validate(&file, &raw.forbid)?;
    require::validate(&file, &raw.require)?;
    companion::validate(&file, &raw.companion)?;
    let unchosen_entries = presets.into_values().flat_map(|preset| preset.rules);
    Ok(Config {
        wiring_scripts: raw.wiring_scripts,
        test_files: raw.test_files,
        file,
        built_in,
        entries,
        unchosen_entries: unchosen_entries.collect(),
        exclude_entries: raw.exclude,
        exclude,
        extension_classes,
        forbid: raw.forbid,
        require: raw.require,
        companion: raw.companion,
        flags: Vec::new(),
    })
}

/// The `[presets.<name>]` tables, keyed by name, once each one's `extends`
/// chain checks out.
fn custom_presets(
    file: &ConfigFile,
    tables: BTreeMap<Spanned<String>, RuleTable>,
) -> Result<BTreeMap<String, CustomPreset>, Error> {
    let presets: BTreeMap<String, CustomPreset> = tables
        .into_iter()
        .map(|(name, table)| custom_preset(file, name, table))
        .collect::<Result<_, _>>()?;
    for preset in presets.values() {
        ancestry(file, &preset.name, &presets)?;
    }
    Ok(presets)
}

/// The entries of `table`, the `[rules]` table or the custom preset `preset`'s.
fn rule_entries(
    file: &ConfigFile,
    table: RuleTable,
    preset: Option<&str>,
) -> Result<Vec<RuleEntry>, Error> {
    table
        .into_iter()
        .map(|(id, value)| rule_entry(file, id, value, preset))
        .collect()
}

/// The `[presets.<name>]` table `table`, keyed by its name. A built-in name is
/// an error, because presets never merge.
fn custom_preset(
    file: &ConfigFile,
    name: Spanned<String>,
    mut table: RuleTable,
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
        name: name.clone(),
        extends: extends.transpose()?,
        rules: rule_entries(file, table, Some(name.get_ref()))?,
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

/// The custom presets on the `extends` chain that starts at `start`, from
/// `start` up, and the built-in preset at its root. Fails on a name that is no
/// preset, and on a chain that comes back to a preset it passed.
fn ancestry<'p>(
    file: &ConfigFile,
    start: &'p Spanned<String>,
    presets: &'p BTreeMap<String, CustomPreset>,
) -> Result<(Vec<&'p str>, Option<Preset>), Error> {
    let mut chain = Vec::new();
    let mut next = Some(start);
    while let Some(name) = next {
        let key = name.get_ref().as_str();
        if let Some(preset) = Preset::from_name(key) {
            return Ok((chain, Some(preset)));
        }
        let Some(custom) = presets.get(key) else {
            return Err(unknown_preset(file, &name.span(), key, presets));
        };
        if chain.contains(&key) {
            let message = format!("preset `{key}` extends itself through its `extends` chain");
            return Err(file.error(&name.span(), message));
        }
        chain.push(key);
        next = custom.extends.as_ref();
    }
    Ok((chain, None))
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
    preset: Option<&str>,
) -> Result<RuleEntry, Error> {
    let span = value.span();
    let level = match value.into_inner() {
        toml::Value::Table(mut table) => {
            let level = table.remove("level");
            level
                .map(|level| rule_level(file, level, &span))
                .transpose()?
        }
        level => Some(rule_level(file, level, &span)?),
    };
    Ok(RuleEntry {
        id,
        level,
        preset: preset.map(str::to_owned),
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

/// The error for a glob written as a `res://` path, which config globs never are.
pub(crate) fn res_path_error(pattern: &str) -> Option<String> {
    res_path_problem(pattern).map(|problem| format!("`{pattern}` {problem}"))
}

/// What is wrong with a glob written as a `res://` path.
fn res_path_problem(pattern: &str) -> Option<&'static str> {
    pattern
        .contains("res://")
        .then_some("is a res:// path, write it relative to the project root")
}

/// The config error when `message`, the message of the project rule `id`,
/// isn't one line of text.
fn validate_message(
    file: &ConfigFile,
    id: &Spanned<String>,
    message: &Spanned<String>,
) -> Result<(), Error> {
    let text = message.get_ref();
    if text.trim().is_empty() || text.contains('\n') {
        let text = format!("{}: `message` must be one line of text", id.get_ref());
        return Err(file.error(&message.span(), text));
    }
    Ok(())
}

/// The config error of the first of `message`, `paths` and `exclude`, the
/// fields of the project rule `id` that say which files it reads, that
/// SPEC.md §6.4 rejects without reading the project.
fn validate_read_files(
    file: &ConfigFile,
    id: &Spanned<String>,
    message: &Spanned<String>,
    paths: Option<&Spanned<Vec<Spanned<String>>>>,
    exclude: &[Spanned<String>],
) -> Result<(), Error> {
    validate_message(file, id, message)?;
    if let Some(paths) = paths
        && paths.get_ref().is_empty()
    {
        let id = id.get_ref();
        let message = format!("{id}: `paths` is empty, leave it out to read the whole project");
        return Err(file.error(&paths.span(), message));
    }
    let paths = paths.into_iter().flat_map(Spanned::get_ref);
    validate_paths(file, id, paths.chain(exclude))
}

/// The config error of the first of `paths`, paths of the project rule `id`,
/// that can't name project files.
fn validate_paths<'a>(
    file: &ConfigFile,
    id: &Spanned<String>,
    paths: impl IntoIterator<Item = &'a Spanned<String>>,
) -> Result<(), Error> {
    for entry in paths {
        if let Some(message) = path_error(entry.get_ref()) {
            let message = format!("{}: {message}", id.get_ref());
            return Err(file.error(&entry.span(), message));
        }
    }
    Ok(())
}

/// Why the project rule glob `pattern` can't name project files, if it can't.
fn path_error(pattern: &str) -> Option<String> {
    if pattern.is_empty() {
        return Some("a path can't be empty".to_string());
    }
    path_problem(pattern).map(|problem| format!("`{pattern}` {problem}"))
}

/// What is wrong with the project rule glob `pattern`, which isn't empty, if
/// it can't name a file of the project.
pub(crate) fn path_problem(pattern: &str) -> Option<&'static str> {
    if pattern.starts_with('/') || Path::new(pattern).is_absolute() {
        Some("is absolute, write it relative to the project root")
    } else if pattern.split('/').any(|segment| segment == "..") {
        Some("leaves the project with `..`")
    } else {
        res_path_problem(pattern)
    }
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
        if let Some(message) = res_path_error(pattern) {
            return Err(file.error(&entry.span(), message));
        }
        builder
            .add_line(None, pattern)
            .map_err(|error| file.error(&entry.span(), error.to_string()))?;
    }
    builder
        .build()
        .map_err(|error| file.error(&(0..0), error.to_string()))
}

/// The `extension-classes` names, or an error at the first one that isn't
/// an identifier.
fn extension_classes(
    file: &ConfigFile,
    entries: Vec<Spanned<String>>,
) -> Result<BTreeSet<String>, Error> {
    entries
        .into_iter()
        .map(|entry| extension_class(file, entry))
        .collect()
}

/// The name in `entry`, or an error at it when it isn't a `GDScript` identifier.
fn extension_class(file: &ConfigFile, entry: Spanned<String>) -> Result<String, Error> {
    if is_identifier(entry.get_ref()) {
        return Ok(entry.into_inner());
    }
    let message = format!("`{}` is no GDScript identifier", entry.get_ref());
    Err(file.error(&entry.span(), message))
}

/// Whether `name` is a `GDScript` identifier: a letter or `_`, then letters,
/// digits or `_`. Godot accepts Unicode letters and digits.
fn is_identifier(name: &str) -> bool {
    // shortcut: Unicode letter and digit classes, not Godot's XID_Start and
    // XID_Continue, so rare marks are judged differently. Switch if a user hits one.
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|first| first == '_' || first.is_alphabetic())
        && chars.all(is_name_char)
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

/// The schema of `gdarch.toml`, before the docs tests add each built-in's settings.
#[cfg(test)]
pub(crate) fn schema() -> schemars::Schema {
    schemars::schema_for!(Raw)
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
    fn extension_classes_take_gdscript_identifiers() {
        let config = from_text(r#"extension-classes = ["Video", "_Ä2", "FFmpeg"]"#).unwrap();
        let names: Vec<&str> = config
            .extension_classes()
            .iter()
            .map(String::as_str)
            .collect();
        assert_eq!(names, ["FFmpeg", "Video", "_Ä2"]);
        for bad in ["", "9Video", "Audio Stream", "Outer.Inner"] {
            let text = format!("extension-classes = [{bad:?}]");
            assert!(from_text(&text).is_err(), "{bad:?} passed");
        }
    }

    #[test]
    fn wiring_scripts_take_project_relative_globs() {
        let config = from_text(r#"wiring-scripts = ["main.gd", "boot/*.gd"]"#).unwrap();
        let globs: Vec<&str> = config
            .wiring_scripts()
            .iter()
            .map(|entry| entry.get_ref().as_str())
            .collect();
        assert_eq!(globs, ["main.gd", "boot/*.gd"]);
    }
}
