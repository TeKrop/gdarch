//! The `Rule` trait, `declare_rule!`, the registry and one file per built-in.
use std::collections::BTreeSet;
use std::mem;
use std::ops::Range;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use toml::Spanned;
use toml::de::{DeTable, DeValue, ValueDeserializer};

use crate::config::{Config, LevelFlag, Preset};
pub(crate) use crate::model::Family;
use crate::model::{
    Error, Level, ListedFiles, NodeAccess, Project, RuleInfo, RuleOrigin, STALE_RULE, ScriptFacts,
    Span, Violation, Warning,
};

mod allowed_autoloads;
mod call_entry;
mod class_ref_cycle;
mod companion;
mod dependency_cycle;
mod dropped_scene_child;
mod editable_children;
mod entries;
mod folder_cycle;
mod forbid;
mod forbidden_use;
mod foreign_node_access;
mod glob;
mod layer_dependency;
mod local_bus_signal;
mod long_node_path;
mod member_by_name;
mod missing_resource_path;
mod node_path_leaves_scene;
mod node_search;
mod overloaded_script;
mod port_only_use;
mod private_member_access;
mod protected_use;
mod public_interface;
mod require;
mod root_attach;
mod root_node_access;
mod scene_inheritance_depth;
mod script_inheritance_depth;
mod signal_bubbling;
mod signal_by_name;
mod static_var;
mod unused_file;
mod upward_node_access;

pub(crate) use folder_cycle::tangle_files;
use glob::{ALL_READ_TYPES, ExcludeEntries, PathMatcher, ReadFiles, unread_reason};
pub(crate) use glob::{Exempt, Glob, all_script_files};

pub(crate) trait Rule {
    fn id(&self) -> &str;
    fn check(&self, project: &Project, out: &mut Vec<Violation>);

    /// The config warnings the rule's settings give on `project`, or the
    /// config error when they don't fit its files. `check` runs only after
    /// this passes.
    fn review(&self, _project: &Project) -> Result<Vec<Note>, Note> {
        Ok(Vec::new())
    }
}

/// A config warning or error from a rule's `review`, at the setting it names.
#[derive(Debug)]
pub(crate) struct Note {
    message: String,
    /// Where the setting sits in the config. `None` puts the note at the
    /// rule's entry.
    span: Option<Range<usize>>,
}

impl Note {
    /// The note `message` at `span` in the config.
    pub(crate) const fn at(span: Range<usize>, message: String) -> Self {
        Self {
            message,
            span: Some(span),
        }
    }

    /// The note `message` at the rule's entry, for one that names no setting.
    pub(crate) const fn at_entry(message: String) -> Self {
        Self {
            message,
            span: None,
        }
    }
}

/// What the registry and the docs generator know about a built-in.
pub(crate) struct Meta {
    pub(crate) id: &'static str,
    /// What the rule flags, as a phrase under 60 characters with no full stop,
    /// for `gdarch rule`'s list and the tables of the rules index, the family
    /// pages and the presets page.
    pub(crate) summary: &'static str,
    /// What is wrong and what it costs the reader, as one or two sentences of
    /// at most 160 characters, which the rule's page shows under its title.
    pub(crate) problem: &'static str,
    /// How to fix a violation, as an imperative phrase under 80 characters
    /// with no full stop, which `full` and `json` print with each violation.
    pub(crate) help: &'static str,
    pub(crate) family: Family,
    pub(crate) scope: Scope,
    /// Each preset the rule is in, with its level there.
    pub(crate) presets: &'static [(Preset, Level)],
    /// The rule's settings besides `level`, as its page lists them.
    pub(crate) settings: &'static [Setting],
    /// Which baseline entries a violation needs, as one or two sentences.
    pub(crate) baseline: &'static str,
    /// What Godot does or doesn't prevent, what the sources mean for a Godot
    /// project, and gdarch's opinion. The page shows it as `## Why` after the prose.
    pub(crate) why: &'static str,
    /// Mermaid source the site page draws under `## Diagram`, after the prose. `gdarch rule` leaves it out.
    pub(crate) diagram: Option<&'static str>,
    /// One config per use of the rule's settings, which the page shows under `## Examples`.
    pub(crate) examples: &'static [Example],
    /// How to fix the rule's violations.
    pub(crate) fix: Fix,
    /// The gdarch version that added the rule, such as `0.1.0`.
    pub(crate) since: &'static str,
    pub(crate) sources: &'static [Source],
}

/// Where a rule's violations sit, which decides what can suppress them
/// (SPEC.md §8.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// A line: an allow on that line or on its own line above it.
    Line,
    /// A whole file: an allow in the file's header.
    File,
    /// A tangle, which has no line: only `exclude` hides it.
    Tangle,
}

/// What the docs generator, which runs as a test, knows about a family.
#[cfg(test)]
impl Family {
    /// Every family, in the order the docs list them.
    pub(crate) const ALL: [Self; 4] = [
        Self::Coupling,
        Self::Boundaries,
        Self::NodeAccess,
        Self::Signals,
    ];

    /// The family's name with a capital, for the docs headings.
    pub(crate) const fn title(self) -> &'static str {
        match self {
            Self::Coupling => "Coupling",
            Self::Boundaries => "Boundaries",
            Self::NodeAccess => "Node access",
            Self::Signals => "Signals",
        }
    }

    /// The Lucide icon of the family page's title, its sidebar entry and its
    /// section heading on the rules index, as `link` for `lucide/link`.
    pub(crate) const fn icon(self) -> &'static str {
        match self {
            Self::Coupling => "link",
            Self::Boundaries => "brick-wall",
            Self::NodeAccess => "list-tree",
            Self::Signals => "radio",
        }
    }

    /// The family page's file name under `docs/src/rules/`, without `.md`.
    pub(crate) const fn slug(self) -> &'static str {
        match self {
            Self::Coupling => "coupling",
            Self::Boundaries => "boundaries",
            Self::NodeAccess => "node-access",
            Self::Signals => "signals",
        }
    }

    /// What the family's rules check, as one sentence for its docs section.
    pub(crate) const fn summary(self) -> &'static str {
        match self {
            Self::Coupling => {
                "How files depend on each other: cycles, large scripts that use many files, global state and deep inheritance."
            }
            Self::Boundaries => {
                "Which files may use which: layers, ports and their adapters, protected files, forbidden uses and private members."
            }
            Self::NodeAccess => {
                "How a script reaches other nodes, and how much of the scene tree's shape it then depends on."
            }
            Self::Signals => "How scripts connect and emit signals.",
        }
    }
}

/// One file of a fix's fixture project, which the rule's page quotes.
pub(crate) struct FixtureFile {
    /// The path inside the fixture project.
    pub(crate) path: &'static str,
    pub(crate) text: &'static str,
}

/// How to fix a built-in's violation, with code that fails the rule and the same code fixed.
pub(crate) struct Fix {
    /// Markdown that names the Godot feature the fix uses and links its Godot 4.7 docs page.
    pub(crate) prose: &'static str,
    /// Files of `tests/fixtures/<id>-fix/before/`, which the rule flags.
    pub(crate) before: &'static [FixtureFile],
    /// Files of `tests/fixtures/<id>-fix/after/`, which the rule passes.
    pub(crate) after: &'static [FixtureFile],
}

/// One setting of a built-in, as its `[rules]` entry spells it.
pub(crate) struct Setting {
    /// The kebab-case key, such as `max-methods`.
    pub(crate) name: &'static str,
    /// The default as TOML, such as `10` or `[]`.
    pub(crate) default: &'static str,
    pub(crate) doc: &'static str,
    /// The fields of each table in a setting that is a list of tables, such as `layers`.
    pub(crate) fields: &'static [Field],
}

/// One field of the tables in a setting, as its table spells it.
pub(crate) struct Field {
    pub(crate) name: &'static str,
    /// The default as TOML, or `None` when the field is required.
    pub(crate) default: Option<&'static str>,
    pub(crate) doc: &'static str,
}

/// One use of a built-in's settings, as its page shows it.
pub(crate) struct Example {
    pub(crate) title: &'static str,
    /// Markdown on what the config does.
    pub(crate) prose: &'static str,
    /// The rule's `[rules]` entry as TOML, which a test loads.
    pub(crate) config: &'static str,
    /// Mermaid source of what passes and what is flagged. `gdarch rule` leaves it out.
    pub(crate) diagram: &'static str,
}

/// A published reference a built-in rests on.
pub(crate) struct Source {
    /// Who published the source, such as `Godot` or `GDQuest`. The sources page groups by it.
    pub(crate) publisher: &'static str,
    /// The page or work, without the publisher.
    pub(crate) title: &'static str,
    pub(crate) url: &'static str,
    pub(crate) quote: &'static str,
    pub(crate) strength: Strength,
    /// What the reader should know about how the source backs the rule, such as "no number".
    pub(crate) note: Option<&'static str>,
}

/// How closely a source backs a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Strength {
    Verified,
    Loose,
}

impl Strength {
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Verified => "Verified",
            Self::Loose => "Loose",
        }
    }
}

/// A built-in rule: what `declare_rule!` adds to the rule's struct.
pub(crate) trait Builtin: Rule + DeserializeOwned + 'static {
    const META: Meta;
    /// The struct's `///` comment, the prose of the rule's page.
    const DOCS: &'static str;

    /// The settings schema `schema/config-v4.json` gives the rule's `[rules]` entry.
    #[cfg(test)]
    fn settings_schema() -> schemars::Schema;
}

/// Wraps a built-in's struct and implements [`Builtin`] with its `META`,
/// copying the struct's `///` comment into `DOCS`. The struct's fields are
/// its settings, deserialized from its `[rules]` entry. A built-in with no
/// source, no `problem`, no `help`, no `why` or no fix fails to compile.
macro_rules! declare_rule {
    (
        $(#[doc = $doc:literal])*
        pub(crate) struct $name:ident { $($fields:tt)* }
        meta: $meta:expr
    ) => {
        $(#[doc = $doc])*
        #[derive(serde::Deserialize)]
        #[cfg_attr(test, derive(schemars::JsonSchema))]
        #[serde(deny_unknown_fields, rename_all = "kebab-case")]
        pub(crate) struct $name { $($fields)* }

        impl $crate::rules::Builtin for $name {
            const META: $crate::rules::Meta = $meta;
            const DOCS: &str = concat!($($doc, "\n"),*);

            #[cfg(test)]
            fn settings_schema() -> schemars::Schema {
                schemars::schema_for!($name)
            }
        }

        const _: () = assert!(
            !<$name as $crate::rules::Builtin>::META.sources.is_empty(),
            "a built-in rule cites at least one source"
        );
        const _: () = assert!(
            !<$name as $crate::rules::Builtin>::META.problem.is_empty(),
            "a built-in rule says what is wrong"
        );
        const _: () = assert!(
            !<$name as $crate::rules::Builtin>::META.help.is_empty(),
            "a built-in rule says how to fix a violation in one line"
        );
        const _: () = assert!(
            !<$name as $crate::rules::Builtin>::META.why.is_empty(),
            "a built-in rule says why it exists"
        );
        const _: () = {
            let fix = &<$name as $crate::rules::Builtin>::META.fix;
            assert!(
                !fix.prose.is_empty() && !fix.before.is_empty() && !fix.after.is_empty(),
                "a built-in rule shows how to fix it"
            );
        };
    };
}
use declare_rule;

/// The three answers to a wrong-way dependency, the warning against hiding it
/// and the rules that flag a hidden one, which the fix prose of each cycle rule quotes. It's a macro because
/// `concat!` takes no `const`. `gdarch rule` joins list items that no blank
/// line separates into one paragraph, and doesn't render a list in a callout.
macro_rules! cut_dependency {
    // With how to find the dependency to cut, for the rules about file cycles.
    (from_owner) => {
        concat!(
            "Find the dependency that points the wrong way. It is often the one from a \
             child back to its owner, the script that creates or holds it. Then take \
             the first answer that fits:\n\n",
            cut_dependency!()
        )
    };
    () => {
        "1. Do both sides use the same type or the same code? Move it into its own \
         file, which both use.\n\n\
         2. Does the child only read values from its owner? Pass it the values, not \
         the owner, as in `show_health(health: int)` instead of \
         `show_health(player: Player)`.\n\n\
         3. Does the child tell its owner that something happened? Give the child a \
         [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) \
         to emit, and let the owner connect to it.\n\n\
         > [!WARNING]\n\
         > Don't hide the cycle behind an untyped variable, a call by name or \
         `get_parent()`. The child still needs its owner, even when gdarch no longer \
         sees the dependency.\n\n\
         Other rules flag some of these:\n\n\
         - `upward-node-access`, in `recommended` and `strict`, flags a script that \
         calls its own `get_parent()`.\n\
         - `member-by-name`, in `strict`, flags a call by name such as \
         `level.call(\"add_score\", 1)`. It misses some calls, such as one whose \
         name isn't a literal, or `get()` and `set()` on an untyped variable.\n\
         - No rule flags a public member used on an untyped variable, as in \
         `level.add_score(1)`."
    };
}
use cut_dependency;

/// Builds a built-in from the settings its config entries merge to, with
/// the span of each value.
type Build = fn(Spanned<DeValue<'_>>) -> Result<Box<dyn Rule>, toml::de::Error>;

fn build<R: Rule + DeserializeOwned + 'static>(
    settings: Spanned<DeValue<'_>>,
) -> Result<Box<dyn Rule>, toml::de::Error> {
    Ok(Box::new(R::deserialize(ValueDeserializer::from(settings))?))
}

/// One built-in in the registry: its `META`, its docs and its builder.
pub(crate) struct Registered {
    pub(crate) meta: Meta,
    pub(crate) docs: &'static str,
    build: Build,
    #[cfg(test)]
    pub(crate) settings_schema: fn() -> schemars::Schema,
}

fn registered<R: Builtin>() -> Registered {
    Registered {
        meta: R::META,
        docs: R::DOCS,
        build: build::<R>,
        #[cfg(test)]
        settings_schema: R::settings_schema,
    }
}

/// Every built-in rule, in ID order.
pub(crate) fn builtins() -> Vec<Registered> {
    vec![
        registered::<allowed_autoloads::AllowedAutoloads>(),
        registered::<class_ref_cycle::ClassRefCycle>(),
        registered::<dependency_cycle::DependencyCycle>(),
        registered::<dropped_scene_child::DroppedSceneChild>(),
        registered::<editable_children::EditableChildren>(),
        registered::<folder_cycle::FolderCycle>(),
        registered::<forbidden_use::ForbiddenUse>(),
        registered::<foreign_node_access::ForeignNodeAccess>(),
        registered::<layer_dependency::LayerDependency>(),
        registered::<local_bus_signal::LocalBusSignal>(),
        registered::<long_node_path::LongNodePath>(),
        registered::<member_by_name::MemberByName>(),
        registered::<missing_resource_path::MissingResourcePath>(),
        registered::<node_path_leaves_scene::NodePathLeavesScene>(),
        registered::<node_search::NodeSearch>(),
        registered::<overloaded_script::OverloadedScript>(),
        registered::<port_only_use::PortOnlyUse>(),
        registered::<private_member_access::PrivateMemberAccess>(),
        registered::<protected_use::ProtectedUse>(),
        registered::<public_interface::PublicInterface>(),
        registered::<root_attach::RootAttach>(),
        registered::<root_node_access::RootNodeAccess>(),
        registered::<scene_inheritance_depth::SceneInheritanceDepth>(),
        registered::<script_inheritance_depth::ScriptInheritanceDepth>(),
        registered::<signal_bubbling::SignalBubbling>(),
        registered::<signal_by_name::SignalByName>(),
        registered::<static_var::StaticVar>(),
        registered::<unused_file::UnusedFile>(),
        registered::<upward_node_access::UpwardNodeAccess>(),
    ]
}

/// A rule that runs, at the level config resolved for it.
pub(crate) struct Enabled {
    pub(crate) rule: Box<dyn Rule>,
    pub(crate) level: Level,
    /// Where the rule's settings sit in the config, for what `review` finds.
    span: Range<usize>,
    pub(crate) exclude: Exclude,
    /// Where the rule's violations sit. A project rule's are on lines.
    pub(crate) scope: Scope,
    /// A built-in, with the part of its `Meta` the reporters read, or a project rule.
    pub(crate) origin: RuleOrigin,
}

/// A rule's `exclude` (SPEC.md §8.2).
#[derive(Debug, Default)]
pub(crate) struct Exclude {
    pub(crate) globs: Vec<Glob>,
}

/// The config warnings every rule's `review` gives on `project`, each at the
/// setting it names in `config`, else at its rule's settings.
pub(crate) fn review(
    rules: &[Enabled],
    project: &Project,
    config: &Config,
) -> Result<Vec<Warning>, Error> {
    let mut warnings = Vec::new();
    for enabled in rules {
        let id = enabled.rule.id();
        let span = |note: &Note| note.span.clone().unwrap_or_else(|| enabled.span.clone());
        let found = enabled
            .rule
            .review(project)
            .map_err(|note| config.error(&span(&note), format!("{id}: {}", note.message)))?;
        let found = found.into_iter();
        warnings.extend(
            found.map(|note| config.warning(&span(&note), format!("{id}: {}", note.message))),
        );
    }
    Ok(warnings)
}

/// The project `files` that each top-level file list of the config matches, or
/// the config error at the first wrong entry.
pub(crate) fn listed_files(config: &Config, files: &[String]) -> Result<ListedFiles, Error> {
    Ok(ListedFiles {
        wiring_scripts: wiring_files(config, files)?,
        test_files: test_files(config, files)?,
    })
}

/// The project `files` that the config's `wiring-scripts` match, or the config
/// error at the first entry that is no glob, matches no file or a file that is
/// no script.
fn wiring_files(config: &Config, files: &[String]) -> Result<BTreeSet<String>, Error> {
    let globs = top_level_globs(config, config.wiring_scripts())?;
    let matched = all_script_files("wiring-scripts", &globs, files)
        .map_err(|(index, message)| config.error(&globs[index].span, message))?;
    Ok(matched.into_iter().map(str::to_owned).collect())
}

/// The project `files` that the config's `test-files` match, or the config
/// error at the first entry that is no glob or matches no file.
fn test_files(config: &Config, files: &[String]) -> Result<BTreeSet<String>, Error> {
    let mut matched = BTreeSet::new();
    for glob in top_level_globs(config, config.test_files())? {
        let mut found = glob.files(files).map(str::to_owned).peekable();
        if found.peek().is_none() {
            let message = format!("test-files `{}` matches no project file", glob.text);
            return Err(config.error(&glob.span, message));
        }
        matched.extend(found);
    }
    Ok(matched)
}

/// The globs of `entries`, a top-level key of `config`, or the config error at
/// the first entry that is no glob.
fn top_level_globs(config: &Config, entries: &[Spanned<String>]) -> Result<Vec<Glob>, Error> {
    let globs = entries
        .iter()
        .map(|entry| Glob::new(entry).map_err(|message| config.error(&entry.span(), message)));
    globs.collect()
}

/// The rules that run under `config`, what [`registry`] returns.
pub(crate) struct Registry {
    /// Each rule that runs, at its resolved level and settings.
    pub(crate) enabled: Vec<Enabled>,
    /// A warning per entry that sets settings on a rule that config turns off.
    pub(crate) warnings: Vec<Warning>,
    /// The IDs of the rules that are off only because of a level flag.
    pub(crate) flagged_off: BTreeSet<String>,
}

impl Registry {
    /// Adds the rule `id`, `enabled` when it runs, else the warnings on its
    /// settings. Records `id` in [`Registry::flagged_off`] when only a level
    /// flag turned it off.
    fn add(
        &mut self,
        id: &str,
        enabled: Option<Enabled>,
        resolved: &Resolved<'_>,
        config: &Config,
    ) {
        if resolved.off_by_flag {
            self.flagged_off.insert(id.to_string());
        }
        match enabled {
            Some(enabled) => self.enabled.push(enabled),
            None => self.warnings.extend(off_warnings(id, resolved, config)),
        }
    }
}

/// The rules that run under `config`, its level flags applied last.
pub(crate) fn registry(config: &Config) -> Result<Registry, Error> {
    enable(&builtins(), config)
}

/// The registry over `builtins`, which tests swap for stand-in rules.
fn enable(builtins: &[Registered], config: &Config) -> Result<Registry, Error> {
    let projects = project_rules(builtins, config)?;
    check_ids(builtins, &projects, config)?;
    let document = config.document()?;
    let mut registry = Registry {
        enabled: Vec::new(),
        warnings: Vec::new(),
        flagged_off: BTreeSet::new(),
    };
    for Registered { meta, build, .. } in builtins {
        let mut resolved = resolve(meta.id, preset_level(meta, config), config, &document);
        let exclude = take_exclude(meta.id, &mut resolved, config)?;
        // The last entry with settings is the likeliest culprit, else the rule's last entry.
        let culprit = resolved
            .setting_spans
            .last()
            .or(resolved.last_entry.as_ref());
        let span = culprit.cloned().unwrap_or_default();
        let settings = DeValue::Table(mem::take(&mut resolved.settings));
        let rule = build(Spanned::new(span.clone(), settings))
            .map_err(|error| config.error(&span, format!("{}: {}", meta.id, error.message())))?;
        let enabled = resolved.level.map(|level| Enabled {
            rule,
            level,
            span,
            exclude,
            scope: meta.scope,
            origin: RuleOrigin::BuiltIn(RuleInfo {
                summary: meta.summary,
                problem: meta.problem,
                help: meta.help,
                family: meta.family,
            }),
        });
        registry.add(meta.id, enabled, &resolved, config);
    }
    for project in projects {
        enable_project_rule(project, config, &document, &mut registry)?;
    }
    Ok(registry)
}

/// Fails on the first config entry, then the first level flag, whose rule
/// ID is none of `builtins` and `projects`.
fn check_ids(
    builtins: &[Registered],
    projects: &[BuiltProject],
    config: &Config,
) -> Result<(), Error> {
    let is_known = |id: &str| {
        is_builtin(builtins, id) || projects.iter().any(|project| project.rule.id() == id)
    };
    for entry in config.all_entries() {
        let id = entry.id.get_ref();
        if !is_known(id) {
            return Err(config.error(&entry.id.span(), format!("unknown rule `{id}`")));
        }
    }
    let mut flags = config
        .flags()
        .iter()
        .filter(|flag| flag.rule != LevelFlag::ALL);
    match flags.find(|flag| !is_known(&flag.rule)) {
        Some(flag) => Err(Error::UnknownRuleFlag {
            flag: flag.command_line(),
        }),
        None => Ok(()),
    }
}

/// Adds the project rule `project` to `registry` at the level `config`
/// resolves for it. A project rule starts at `error` whatever the preset
/// (SPEC.md §6.5), and its `[rules]` and preset entries set only its level
/// and `exclude`.
fn enable_project_rule(
    BuiltProject { rule, span, kind }: BuiltProject,
    config: &Config,
    document: &DeTable<'_>,
    registry: &mut Registry,
) -> Result<(), Error> {
    let id = rule.id().to_string();
    let mut resolved = resolve(&id, Some(Level::Error), config, document);
    let exclude = take_exclude(&id, &mut resolved, config)?;
    if let Some(setting) = resolved
        .setting_spans
        .last()
        .filter(|_| !resolved.settings.is_empty())
    {
        let table = kind.table();
        let message = format!(
            "{id}: a project rule takes only a level here, set the rest in its `{table}` table"
        );
        return Err(config.error(setting, message));
    }
    let enabled = resolved.level.map(|level| Enabled {
        rule,
        level,
        span,
        exclude,
        scope: kind.scope(),
        origin: RuleOrigin::Project,
    });
    registry.add(&id, enabled, &resolved, config);
    Ok(())
}

/// A warning at each entry that sets settings on the rule `id`, which is
/// off, unless only a level flag turned it off for this run.
fn off_warnings(id: &str, resolved: &Resolved<'_>, config: &Config) -> Vec<Warning> {
    if resolved.off_by_flag {
        return Vec::new();
    }
    resolved
        .setting_spans
        .iter()
        .map(|span| config.warning(span, format!("`{id}` is off, so its settings do nothing")))
        .collect()
}

/// Takes the `exclude` list out of `resolved`'s settings, every rule's own
/// setting (SPEC.md §8.2), so the rule's struct never sees it.
fn take_exclude(id: &str, resolved: &mut Resolved<'_>, config: &Config) -> Result<Exclude, Error> {
    let Some(exclude) = resolved.settings.remove("exclude") else {
        return Ok(Exclude::default());
    };
    let span = resolved.exclude_span.clone().unwrap_or_default();
    let globs = Vec::deserialize(ValueDeserializer::from(exclude))
        .map_err(|error| config.error(&span, format!("{id}: exclude: {}", error.message())))?;
    Ok(Exclude { globs })
}

/// The kind of table a project rule comes from.
#[derive(Debug, Clone, Copy)]
enum ProjectKind {
    Forbid,
    Require,
    Companion,
}

impl ProjectKind {
    /// The table as `gdarch.toml` writes it.
    const fn table(self) -> &'static str {
        match self {
            Self::Forbid => "[[forbid]]",
            Self::Require => "[[require]]",
            Self::Companion => "[[companion]]",
        }
    }

    /// Where the rule's violations sit: a `[[companion]]` rule flags a whole file.
    const fn scope(self) -> Scope {
        match self {
            Self::Forbid | Self::Require => Scope::Line,
            Self::Companion => Scope::File,
        }
    }
}

/// A project rule built from its table.
struct BuiltProject {
    rule: Box<dyn Rule>,
    /// Where its ID sits.
    span: Range<usize>,
    kind: ProjectKind,
}

/// The project rules of `config`, `[[forbid]]`, `[[require]]` then
/// `[[companion]]`. An ID must be kebab-case, unique across the kinds and no built-in's.
fn project_rules(builtins: &[Registered], config: &Config) -> Result<Vec<BuiltProject>, Error> {
    let mut seen = BTreeSet::new();
    for id in config.project_ids() {
        if let Some(message) = id_error(builtins, &seen, id.get_ref()) {
            return Err(config.error(&id.span(), message));
        }
        seen.insert(id.get_ref().as_str());
    }
    let mut rules = Vec::new();
    for table in config.forbid() {
        rules.push(BuiltProject {
            rule: Box::new(forbid::build(config, table)?),
            span: table.id.span(),
            kind: ProjectKind::Forbid,
        });
    }
    for table in config.require() {
        rules.push(BuiltProject {
            rule: Box::new(require::build(config, table)?),
            span: table.id.span(),
            kind: ProjectKind::Require,
        });
    }
    for table in config.companion() {
        rules.push(BuiltProject {
            rule: Box::new(companion::build(config, table)?),
            span: table.id.span(),
            kind: ProjectKind::Companion,
        });
    }
    Ok(rules)
}

/// Why `id` can't be a project rule's ID, when it isn't kebab-case, is `all`,
/// [`STALE_RULE`] or a built-in's, or is in `seen`, the IDs of the project
/// rules before it.
fn id_error(builtins: &[Registered], seen: &BTreeSet<&str>, id: &str) -> Option<String> {
    if !is_kebab_case(id) {
        Some(format!("project rule ID `{id}` is not kebab-case"))
    } else if id == LevelFlag::ALL {
        Some(format!(
            "`{id}` stands for every rule on the command line, give the project rule another ID"
        ))
    } else if id == STALE_RULE {
        Some(format!(
            "`{id}` names stale baseline entries, give the project rule another ID"
        ))
    } else if is_builtin(builtins, id) {
        Some(format!(
            "`{id}` is a built-in rule, give the project rule another ID"
        ))
    } else if seen.contains(id) {
        Some(format!("another project rule already has the ID `{id}`"))
    } else {
        None
    }
}

/// The IDs of every built-in and every project rule of `config`, on or off.
pub(crate) fn known_ids(config: &Config) -> BTreeSet<String> {
    let builtins = builtins()
        .into_iter()
        .map(|builtin| builtin.meta.id.to_string());
    let projects = config.project_ids().map(|id| id.get_ref().clone());
    builtins.chain(projects).collect()
}

/// Whether `id` is the ID of one of `builtins`.
fn is_builtin(builtins: &[Registered], id: &str) -> bool {
    builtins.iter().any(|builtin| builtin.meta.id == id)
}

/// The level the built-in preset at the root of `config`'s chain gives
/// `meta`'s rule, or `None` when it leaves the rule out or there is no such preset.
fn preset_level(meta: &Meta, config: &Config) -> Option<Level> {
    config.built_in().and_then(|preset| meta.level_in(preset))
}

/// One rule's level and settings after every config entry applied.
#[derive(Debug)]
struct Resolved<'d> {
    /// `None` when the rule is off.
    level: Option<Level>,
    /// The settings, with the spans of the config's document.
    settings: DeTable<'d>,
    /// Where each entry that set settings sits, in the order they applied.
    setting_spans: Vec<Range<usize>>,
    /// Where the rule's last entry sits, if config has one.
    last_entry: Option<Range<usize>>,
    /// Where the last entry that sets `exclude` sits.
    exclude_span: Option<Range<usize>>,
    /// Whether config turns the rule on and a level flag turns it off.
    off_by_flag: bool,
}

/// Resolves each field of the rule `id` on its own: the `start` level and the
/// rule's defaults, then each entry of `config` in merge order, then the last
/// level flag for the rule. An entry's setting replaces the earlier value,
/// lists included. The settings come from `document`, the config's spanned table.
fn resolve<'d>(
    id: &str,
    start: Option<Level>,
    config: &Config,
    document: &DeTable<'d>,
) -> Resolved<'d> {
    let mut resolved = Resolved {
        level: start,
        settings: DeTable::new(),
        setting_spans: Vec::new(),
        last_entry: None,
        exclude_span: None,
        off_by_flag: false,
    };
    let entries = config.entries().iter();
    for entry in entries.filter(|entry| entry.id.get_ref() == id) {
        resolved.last_entry = Some(entry.span.clone());
        if let Some(level) = entry.level {
            resolved.level = level.to_level();
        }
        let settings = entry.settings(document);
        if settings.contains_key("exclude") {
            resolved.exclude_span = Some(entry.span.clone());
        }
        if !settings.is_empty() {
            resolved.settings.extend(settings);
            resolved.setting_spans.push(entry.span.clone());
        }
    }
    if let Some(flag) = config.flags().iter().rev().find(|flag| flag.targets(id)) {
        resolved.off_by_flag = resolved.level.is_some() && flag.level.is_none();
        resolved.level = flag.level;
    }
    resolved
}

/// Every node lookup of `project`, with the path of the script it sits in.
fn node_accesses(project: &Project) -> impl Iterator<Item = (&str, &NodeAccess)> {
    per_script(project, |script| &script.node_accesses)
}

/// The [`node_accesses`] of `project` outside its test files.
fn non_test_node_accesses(project: &Project) -> impl Iterator<Item = (&str, &NodeAccess)> {
    node_accesses(project).filter(|(file, _)| !project.is_test(file))
}

/// Every entry of the list `pick` takes from each script of `project`,
/// with the path of the script it sits in.
fn per_script<'p, T: 'p>(
    project: &'p Project,
    pick: fn(&'p ScriptFacts) -> &'p [T],
) -> impl Iterator<Item = (&'p str, &'p T)> {
    let scripts = project.scripts.iter();
    scripts.flat_map(move |(file, script)| {
        pick(script).iter().map(move |entry| (file.as_str(), entry))
    })
}

/// The violation of `rule` at `span` of the script `file`, with its baseline `key`.
fn script_violation(
    rule: &'static str,
    file: &str,
    span: Span,
    message: String,
    key: &str,
) -> Violation {
    Violation {
        rule: rule.into(),
        path: file.to_string(),
        span: Some(span),
        message,
        key: vec![(file.to_string(), key.to_string())],
        ..Violation::default()
    }
}

/// How a file-level message names the class `class` of a script, the inner
/// class path or `None` for the file's class, and its baseline key for
/// `name`: `name`, or `Inner.name` for an inner class.
fn class_owner_key(class: Option<&str>, name: &str) -> (String, String) {
    match class {
        Some(class) => (format!("class `{class}`"), format!("{class}.{name}")),
        None => ("the script".to_string(), name.to_string()),
    }
}

/// Whether the receiver `receiver` is `self`, written out.
fn is_self(receiver: &str) -> bool {
    receiver == "self"
}

/// Whether the receiver `receiver` is a `get_viewport()` call, on `self` or
/// on another node, whatever spaces it has between its tokens.
fn is_viewport(receiver: &str) -> bool {
    let receiver: String = receiver.split_whitespace().collect();
    receiver == "get_viewport()" || receiver.ends_with(".get_viewport()")
}

/// The violation of `rule` at the lookup `access` in `file`, with its baseline `key`.
fn node_violation(
    rule: &'static str,
    file: &str,
    access: &NodeAccess,
    message: String,
    key: &str,
) -> Violation {
    script_violation(rule, file, access.span, message, key)
}
/// Whether `id` is kebab-case: `-`-separated parts of lowercase letters and digits.
pub(crate) fn is_kebab_case(id: &str) -> bool {
    id.split('-').all(is_kebab_part)
}

/// One `-`-separated part of a kebab-case ID: lowercase letters and digits.
fn is_kebab_part(part: &str) -> bool {
    !part.is_empty()
        && part
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
}

impl Meta {
    /// The rule's level in `preset`, or `None` when the preset leaves it out.
    pub(crate) fn level_in(&self, preset: Preset) -> Option<Level> {
        self.presets
            .iter()
            .find(|(name, _)| *name == preset)
            .map(|&(_, level)| level)
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::engine::GodotVersion;

    /// A stand-in for `overloaded-script`, which `strict` sets to `warn` (SPEC.md §7.5).
    const OVERLOADED: Meta = Meta {
        id: "overloaded-script",
        summary: "",
        problem: "",
        help: "",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[],
        baseline: "",
        why: "",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "",
            before: &[],
            after: &[],
        },
        since: "0.1.0",
        sources: &[],
    };

    /// The registry entry for `OVERLOADED`.
    fn overloaded_registered() -> Registered {
        Registered {
            meta: OVERLOADED,
            docs: "",
            build: build::<Overloaded>,
            settings_schema: || schemars::json_schema!({}),
        }
    }

    /// A resolved `overloaded-script` entry, with its settings as a plain table.
    #[derive(Debug, PartialEq)]
    struct Merged {
        level: Option<Level>,
        settings: toml::Table,
    }

    /// The `overloaded-script` entries of the config `text`, resolved.
    fn overloaded(text: &str) -> Merged {
        let config = crate::config::from_text(text).unwrap();
        let resolved = resolve(OVERLOADED.id, None, &config, &config.document().unwrap());
        let settings = Spanned::new(0..0, DeValue::Table(resolved.settings));
        let settings = toml::Table::deserialize(ValueDeserializer::from(settings)).unwrap();
        Merged {
            level: resolved.level,
            settings,
        }
    }

    #[test]
    fn every_example_config_loads_and_builds_its_rule() {
        let builtins = builtins();
        let examples = builtins
            .iter()
            .flat_map(|builtin| builtin.meta.examples.iter().map(|e| (builtin.meta.id, e)));
        for (id, example) in examples {
            let loaded =
                crate::config::from_text(example.config).and_then(|config| registry(&config));
            assert!(
                loaded.is_ok(),
                "{id}: example `{}` doesn't load: {:?}",
                example.title,
                loaded.err()
            );
        }
    }

    #[test]
    fn each_field_resolves_on_its_own_through_the_merge_order() {
        let resolved = overloaded(
            r#"
            preset = "mine"
            [presets.mine]
            extends = "strict"
            overloaded-script = { max-dependencies = 12 }
            [rules]
            overloaded-script = "error"
            "#,
        );
        let expected = Merged {
            level: Some(Level::Error),
            settings: toml::toml! { max-dependencies = 12 },
        };
        assert_eq!(resolved, expected);
    }

    #[test]
    fn the_parent_chain_applies_from_its_root_down() {
        let resolved = overloaded(
            r#"
            preset = "child"
            [presets.child]
            extends = "parent"
            overloaded-script = { exclude = ["c"] }
            [presets.parent]
            extends = "strict"
            overloaded-script = { level = "error", max-dependencies = 3, exclude = ["a", "b"] }
            "#,
        );
        let expected = Merged {
            level: Some(Level::Error),
            settings: toml::toml! { max-dependencies = 3 exclude = ["c"] },
        };
        assert_eq!(resolved, expected);
    }

    #[test]
    fn a_custom_preset_that_extends_nothing_leaves_unlisted_rules_off() {
        let resolved = overloaded("preset = \"mine\"\n[presets.mine]\n");
        assert_eq!(resolved.level, None);
    }

    /// The settings `OVERLOADED` takes.
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields, rename_all = "kebab-case")]
    struct Overloaded {
        #[expect(dead_code, reason = "the stand-in rule checks nothing")]
        max_dependencies: u32,
    }

    impl Rule for Overloaded {
        fn id(&self) -> &str {
            OVERLOADED.id
        }

        fn check(&self, _: &Project, _: &mut Vec<Violation>) {}
    }

    #[test]
    fn exclude_is_every_rules_setting_and_never_reaches_its_struct() {
        let text = "[rules]\noverloaded-script = { level = \"error\", max-dependencies = 3, exclude = [\"a\", \"b\"] }\n";
        let config = crate::config::from_text(text).unwrap();
        let Registry {
            enabled, warnings, ..
        } = enable(&[overloaded_registered()], &config).unwrap();
        assert_eq!(warnings, []);
        let globs: Vec<&str> = enabled[0]
            .exclude
            .globs
            .iter()
            .map(|glob| glob.text.as_str())
            .collect();
        assert_eq!(globs, ["a", "b"]);
    }

    #[test]
    fn a_setting_on_a_rule_that_resolves_to_off_is_a_config_warning() {
        let text = "[presets.unused]\noverloaded-script = \"error\"\n[rules]\noverloaded-script = { max-dependencies = 12 }\n";
        let config = crate::config::from_text(text).unwrap();
        let Registry {
            enabled, warnings, ..
        } = enable(&[overloaded_registered()], &config).unwrap();
        assert!(
            enabled.is_empty(),
            "recommended leaves overloaded-script out"
        );
        let [warning] = warnings.as_slice() else {
            panic!("expected one warning, got {warnings:?}")
        };
        assert_eq!(
            warning.message,
            "`overloaded-script` is off, so its settings do nothing"
        );
        assert_eq!(warning.position.as_ref().map(|at| at.line), Some(4));
    }

    #[test]
    fn a_missing_setting_points_at_the_rule_entry() {
        let config = crate::config::from_text("[rules]\noverloaded-script = \"warn\"\n").unwrap();
        let error = enable(&[overloaded_registered()], &config).err().unwrap();
        assert!(error.to_string().contains("gdarch.toml:2:21"), "{error}");
    }

    #[test]
    fn a_project_rule_cant_take_the_id_all() {
        let error = id_error(&[], &BTreeSet::new(), "all");
        assert!(error.is_some_and(|message| message.starts_with("`all`")));
    }

    #[test]
    fn a_preset_nobody_chose_still_names_known_rules() {
        let config = crate::config::from_text("[presets.unused]\nno-such-rule = \"warn\"\n");
        let error = enable(&[], &config.unwrap()).err().unwrap();
        assert!(
            error.to_string().contains("unknown rule `no-such-rule`"),
            "{error}"
        );
    }

    fn glob(text: &str) -> Glob {
        Glob::new(&Spanned::new(0..0, text.to_string())).unwrap()
    }

    #[test]
    fn a_glob_finds_the_deepest_prefix_it_matches() {
        assert_eq!(
            glob("app/ui").matched_prefix("app/ui/hud/hud.gd"),
            Some("app/ui")
        );
        assert_eq!(
            glob("app/features/*/").matched_prefix("app/features/map/deep/map.gd"),
            Some("app/features/map")
        );
        assert_eq!(
            glob("app/features/*/").matched_prefix("app/features/loose.gd"),
            None
        );
        assert_eq!(
            glob("app/features/*").matched_prefix("app/features/loose.gd"),
            Some("app/features/loose.gd")
        );
        assert_eq!(glob("log.gd").matched_prefix("log.gd"), Some("log.gd"));
        assert_eq!(glob("app/").matched_prefix("app/ui/hud.gd"), Some("app"));
        assert!(!glob("app/ui").matches("app/uix/a.gd"));
        assert!(
            !glob("log.gd").matches("app/log.gd"),
            "a glob is anchored at the root"
        );
        assert!(!glob("ui/").matches("app/ui/hud.gd"));
        assert!(!glob("*.gd").matches("app/a.gd"));
    }

    #[test]
    fn a_glob_lists_the_project_files_it_matches() {
        let project = crate::in_memory::project(&["app/ui/hud.gd", "app/log.gd"]);
        let files: Vec<&str> = glob("app/ui").files(&project.files).collect();
        assert_eq!(files, ["app/ui/hud.gd"]);
        assert!(!glob("app/ui").matches_no_file(&project));
        assert!(glob("ui").matches_no_file(&project));
    }

    /// The message and position of the config error that `wiring-scripts = [{entries}]`
    /// gives over a project of `main.gd` and `icon.png`.
    fn wiring_error(entries: &str) -> (String, usize, usize) {
        let config = crate::config::from_text(&format!("wiring-scripts = [{entries}]")).unwrap();
        let files = ["icon.png".to_string(), "main.gd".to_string()];
        message_at(wiring_files(&config, &files).unwrap_err())
    }

    /// The message, line and column of the config error `error`.
    fn message_at(error: Error) -> (String, usize, usize) {
        match error {
            Error::Config {
                line,
                column,
                message,
                ..
            } => (message, line, column),
            other => panic!("not a config error: {other}"),
        }
    }

    #[test]
    fn a_wiring_script_that_is_a_res_path_is_an_error_at_its_entry() {
        let (message, line, column) = wiring_error(r#""main.gd", "res://main.gd""#);
        assert!(message.contains("res:// path"), "{message}");
        assert_eq!((line, column), (1, 30));
    }

    #[test]
    fn a_wiring_script_that_matches_no_file_is_an_error_at_its_entry() {
        let (message, line, column) = wiring_error(r#""main.gd", "boot.gd""#);
        assert_eq!(message, "wiring-scripts `boot.gd` matches no project file");
        assert_eq!((line, column), (1, 30));
    }

    #[test]
    fn a_wiring_script_that_matches_a_non_script_is_an_error_at_its_entry() {
        let (message, line, column) = wiring_error(r#""main.gd", "*.png""#);
        assert_eq!(
            message,
            "wiring-scripts `*.png` matches `icon.png`, which is no script"
        );
        assert_eq!((line, column), (1, 30));
    }

    /// The files of `files` that the rule `id` flags under the config `text`.
    pub(super) fn flagged_paths(files: &[(&str, &str)], text: &str, id: &str) -> Vec<String> {
        let checked = crate::in_memory::check(GodotVersion::V4_7, files, text);
        let violations = checked.expect("valid config").violations;
        let of_rule = violations.into_iter().filter(|v| v.rule == id);
        of_rule.map(|violation| violation.path).collect()
    }

    /// Asserts that the rule `id`, set to `entry`, flags `source` in both
    /// `app/a.gd` and `tests/a.gd`, and only in `app/a.gd` once `test-files`
    /// lists `tests`.
    fn assert_skips_test_files(id: &str, entry: &str, source: &str) {
        let files = [
            ("app/a.gd", source),
            ("app/file.gd", "extends \"res://app/port.gd\"\n"),
            ("app/port.gd", ""),
            ("tests/a.gd", source),
        ];
        let rules = format!("[rules]\n{id} = {entry}\n");
        assert_eq!(
            flagged_paths(&files, &rules, id),
            ["app/a.gd", "tests/a.gd"],
            "{id} with no test-files"
        );
        let text = format!("test-files = [\"tests\"]\n{rules}");
        assert_eq!(flagged_paths(&files, &text, id), ["app/a.gd"], "{id}");
    }

    #[test]
    fn rules_that_do_not_suit_a_test_skip_test_files() {
        let names_adapter = "const File = preload(\"res://app/file.gd\")\n";
        let lookup = "func f():\n\t$A.get_node(\"B\")\n";
        let search = "func f():\n\tfind_child(\"B\")\n";
        let path = "func f():\n\t$A/B/C.show()\n";
        for (id, entry, source) in [
            (
                "overloaded-script",
                r#"{ level = "warn", max-dependencies = 0, min-lines = 0, exempt = ["port.gd"] }"#,
                names_adapter,
            ),
            ("foreign-node-access", r#""warn""#, lookup),
            ("long-node-path", r#""warn""#, path),
            ("node-search", r#""warn""#, search),
            (
                "port-only-use",
                r#"{ ports = ["app/port.gd"] }"#,
                names_adapter,
            ),
            (
                "public-interface",
                r#"{ level = "warn", max-signals = 0 }"#,
                "signal a\n",
            ),
            (
                "private-member-access",
                r#""warn""#,
                "func f(b):\n\tb._x()\n",
            ),
        ] {
            assert_skips_test_files(id, entry, source);
        }
    }

    #[test]
    fn other_rules_still_flag_test_files() {
        let files = [(
            "tests/a.gd",
            "const X = preload(\"res://gone.gd\")\nstatic var best := 0\nfunc f():\n\tprint(1)\n",
        )];
        let text = "test-files = [\"tests\"]\npreset = \"strict\"\n\n[[forbid]]\nid = \"no-print\"\nmessage = \"No print.\"\npaths = [\"tests/\"]\ncall = [\"print\"]\n";
        for id in ["missing-resource-path", "static-var", "no-print"] {
            assert_eq!(flagged_paths(&files, text, id), ["tests/a.gd"], "{id}");
        }
    }

    #[test]
    fn member_by_name_skips_only_private_names_in_test_files() {
        let private = "func f():\n\t$A.get(\"_x\")\n";
        let public = "func f():\n\t$A.set(\"x\", 1)\n";
        let text = "test-files = [\"tests\"]\n[rules]\nmember-by-name = \"warn\"\n";
        let flagged = |tested| {
            let files = [("app/a.gd", private), ("tests/a.gd", tested)];
            flagged_paths(&files, text, "member-by-name")
        };
        assert_eq!(flagged(private), ["app/a.gd"]);
        assert_eq!(flagged(public), ["app/a.gd", "tests/a.gd"]);
    }

    #[test]
    fn a_test_file_glob_that_matches_no_file_is_an_error_at_its_entry() {
        let text = r#"test-files = ["tests", "test"]"#;
        let checked = crate::in_memory::check(GodotVersion::V4_7, &[("tests/a.tscn", "")], text);
        let (message, line, column) = message_at(checked.err().expect("a config error"));
        assert_eq!(message, "test-files `test` matches no project file");
        assert_eq!((line, column), (1, 24));
    }

    #[test]
    fn a_glob_rejects_a_res_path() {
        let glob = Glob::new(&Spanned::new(0..0, "res://a.gd".to_string()));
        assert!(glob.err().unwrap().contains("res:// path"));
    }

    /// The level `config` resolves for the built-in `id`.
    fn level_of(id: &str, config: &str) -> Option<Level> {
        let builtins = builtins();
        let meta = &builtins
            .iter()
            .find(|builtin| builtin.meta.id == id)
            .unwrap()
            .meta;
        let config = crate::config::from_text(config).unwrap();
        let document = config.document().unwrap();
        resolve(id, preset_level(meta, &config), &config, &document).level
    }

    #[test]
    fn presets_hold_overloaded_script_and_allowed_autoloads_in_strict_only() {
        let strict = "preset = \"strict\"\n";
        for id in ["overloaded-script", "allowed-autoloads"] {
            assert_eq!(level_of(id, ""), None, "recommended leaves {id} off");
            assert_eq!(level_of(id, strict), Some(Level::Warn), "{id}");
        }
        let on = "[rules]\nallowed-autoloads = \"error\"\n";
        assert_eq!(level_of("allowed-autoloads", on), Some(Level::Error));
        let strict_on = format!("{strict}{on}");
        assert_eq!(
            level_of("allowed-autoloads", &strict_on),
            Some(Level::Error)
        );
    }

    /// What `src/rules` holds next to the built-in rules: what rules share,
    /// and the project rules.
    const NOT_BUILT_IN: [&str; 7] = [
        "mod.rs",
        "glob.rs",
        "entries.rs",
        "call_entry.rs",
        "forbid",
        "require.rs",
        "companion.rs",
    ];

    #[test]
    fn every_rule_file_is_registered_once_with_a_kebab_case_id() {
        #[expect(clippy::disallowed_methods, reason = "the test lists the rule files")]
        let entries = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/rules")).unwrap();
        // A rule is a file `x.rs`, or a folder `x` when it has submodules.
        let mut files: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| !NOT_BUILT_IN.contains(&name.as_str()))
            .map(|name| name.trim_end_matches(".rs").to_string())
            .collect();
        files.sort();
        let builtins = builtins();
        let mut ids: Vec<&str> = builtins.iter().map(|builtin| builtin.meta.id).collect();
        for id in &ids {
            assert!(is_kebab_case(id), "{id} is not kebab-case");
        }
        ids.sort_unstable();
        let unique = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), unique, "duplicate rule IDs");
        let expected: Vec<String> = ids.iter().map(|id| id.replace('-', "_")).collect();
        assert_eq!(files, expected);
    }

    #[test]
    fn every_summary_is_a_short_phrase() {
        for builtin in builtins() {
            let Meta { id, summary, .. } = builtin.meta;
            let length = summary.chars().count();
            assert!(
                (1..60).contains(&length) && !summary.ends_with('.'),
                "{id}: summary {summary:?} must be 1 to 59 characters with no full stop"
            );
        }
    }

    #[test]
    fn every_help_is_a_short_phrase() {
        for builtin in builtins() {
            let Meta { id, help, .. } = builtin.meta;
            let length = help.chars().count();
            let capital = help.starts_with(|first: char| first.is_ascii_uppercase());
            assert!(
                length < 80,
                "{id}: help {help:?} has {length} characters, the limit is 79"
            );
            assert!(capital, "{id}: help {help:?} must start with a capital");
            assert!(
                !help.ends_with('.'),
                "{id}: help {help:?} must have no full stop"
            );
        }
    }

    #[test]
    fn every_problem_is_short_and_ends_with_a_full_stop() {
        for builtin in builtins() {
            let Meta { id, problem, .. } = builtin.meta;
            let length = problem.chars().count();
            assert!(
                length <= 160,
                "{id}: problem {problem:?} has {length} characters, the limit is 160"
            );
            assert!(
                problem.ends_with('.'),
                "{id}: problem {problem:?} must end with a full stop"
            );
        }
    }

    /// The words of gdarch's own vocabulary that SPEC.md §12.3 keeps out of the rule texts.
    const GLOSSARY_WORDS: [&str; 6] = [
        "tangle",
        "folder group",
        "class-ref",
        "subscene",
        "cycle",
        "link",
    ];

    /// Fails when `text`, a text of the rule `id`, uses a glossary word or markup besides backticks.
    fn assert_plain_words(id: &str, text: &str) {
        let lower = text.to_lowercase();
        let word = GLOSSARY_WORDS.iter().find(|word| lower.contains(**word));
        assert_eq!(word, None, "{id}: {text:?} uses a word of the glossary");
        assert!(
            text.matches('`').count().is_multiple_of(2),
            "{id}: {text:?} leaves a backtick open"
        );
        let has_markup = text
            .split('`')
            .step_by(2)
            .any(|plain| plain.contains(['*', '_', '[', ']', '<', '>', '#', '\n']));
        assert!(!has_markup, "{id}: {text:?} has markup besides backticks");
    }

    #[test]
    fn every_rule_text_is_in_plain_words_with_backticks_as_the_only_markup() {
        for builtin in builtins() {
            let meta = builtin.meta;
            assert_plain_words(meta.id, meta.summary);
            assert_plain_words(meta.id, meta.problem);
            assert_plain_words(meta.id, meta.help);
        }
    }

    #[test]
    fn every_family_is_listed_and_no_rule_id_takes_its_page() {
        for builtin in builtins() {
            let Meta { id, family, .. } = builtin.meta;
            assert!(
                Family::ALL.contains(&family),
                "{id}: {family:?} is missing from Family::ALL"
            );
            // A family page shares `docs/src/rules/` with the rule pages.
            assert!(
                Family::ALL.iter().all(|other| other.slug() != id),
                "{id}: a family page already uses `docs/src/rules/{id}.md`"
            );
        }
    }

    /// How many violations of the rule `id` `check` reports on the fixture project `dir`.
    fn violations_of(id: &str, dir: &str) -> usize {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(dir);
        let outcome = crate::check(&root, &crate::CheckOptions::default())
            .unwrap_or_else(|error| panic!("{dir}: {error}"));
        let violations = outcome.report.violations.iter();
        violations.filter(|violation| violation.rule == id).count()
    }

    /// Asserts that each of `files` holds the text of its path in the fixture project `dir`.
    fn assert_quotes(dir: &str, files: &[FixtureFile]) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(dir);
        for file in files {
            #[expect(
                clippy::disallowed_methods,
                reason = "the test reads the quoted fixture"
            )]
            let text = std::fs::read_to_string(root.join(file.path));
            let text = text.unwrap_or_else(|error| panic!("{dir}/{}: {error}", file.path));
            assert_eq!(file.text, text, "{dir}/{} isn't the quoted file", file.path);
        }
    }

    /// The scripts of the `gdscript` blocks in a rule's `DOCS`, with whether
    /// each is marked `# flagged` rather than `# passes`. A block whose first
    /// line is only the marker is one script. Any other block gives one
    /// script per line, each line the body of a function and marked at its end.
    fn doc_examples(id: &str, docs: &str) -> Vec<(bool, String)> {
        let prose = crate::docs::prose(docs);
        let blocks = prose.split("```gdscript\n").skip(1);
        let blocks = blocks.map(|rest| rest.split_once("```").map_or(rest, |(block, _)| block));
        blocks.flat_map(|block| block_examples(id, block)).collect()
    }

    /// The scripts of one doc example block of the rule `id`, as [`doc_examples`] reads it.
    fn block_examples(id: &str, block: &str) -> Vec<(bool, String)> {
        let (first, rest) = block.split_once('\n').unwrap_or((block, ""));
        match first.strip_prefix("# ").map(|comment| flagged(id, comment)) {
            Some(flagged) => vec![(flagged, format!("extends Node\n\n\n{rest}"))],
            None => block.lines().map(|line| marked(id, line)).collect(),
        }
    }

    /// Whether the doc example `line` of the rule `id` is flagged, by its
    /// comment, and the line as the body of a function.
    fn marked(id: &str, line: &str) -> (bool, String) {
        let (_, comment) = line
            .rsplit_once("  # ")
            .unwrap_or_else(|| panic!("{id}: the doc example `{line}` has no marker"));
        (
            flagged(id, comment),
            format!("extends Node\n\n\nfunc f() -> void:\n\t{line}\n"),
        )
    }

    /// Whether the marker comment `comment` of a doc example of the rule `id`
    /// says flagged rather than passes. Anything after a comma explains it.
    fn flagged(id: &str, comment: &str) -> bool {
        match comment.split(',').next() {
            Some("flagged") => true,
            Some("passes") => false,
            _ => panic!("{id}: the doc example comment `{comment}` has no marker"),
        }
    }

    /// How many violations `builtin`, at its defaults, reports on `source` as
    /// `example.gd`, in a project with one autoload, `Events`, at `events.gd`.
    fn violations_in(builtin: &Registered, source: &str) -> usize {
        let project = crate::in_memory::project_of(&[
            ("example.gd", source),
            ("events.gd", ""),
            (
                crate::model::PROJECT_GODOT,
                "[autoload]\nEvents=\"*res://events.gd\"\n",
            ),
        ]);
        let rule = (builtin.build)(Spanned::new(0..0, DeValue::Table(DeTable::new())))
            .expect("the defaults build the rule");
        let mut violations = Vec::new();
        rule.check(&project, &mut violations);
        // `events.gd` is no example.
        violations.iter().filter(|v| v.path == "example.gd").count()
    }

    #[test]
    fn each_doc_example_is_flagged_or_passes_as_it_says() {
        for builtin in builtins() {
            assert_doc_examples(&builtin);
        }
    }

    /// Asserts that each doc example line of `builtin` gets a violation when
    /// it's marked flagged and none when it's marked passing, and that a
    /// script rule has both.
    fn assert_doc_examples(builtin: &Registered) {
        let id = builtin.meta.id;
        let examples = doc_examples(id, builtin.docs);
        let has = |flagged: bool| examples.iter().any(|example| example.0 == flagged);
        // A rule with any doc example reads scripts, and so does every node
        // access rule but those whose examples are scene text.
        let scene_rule = builtin.docs.contains("```ini");
        let script_rule =
            (builtin.meta.family == Family::NodeAccess && !scene_rule) || !examples.is_empty();
        assert!(
            !script_rule || (has(true) && has(false)),
            "{id}: a script rule needs a flagged and a passing doc example"
        );
        for (flagged, source) in &examples {
            let found = violations_in(builtin, source);
            assert_eq!(found > 0, *flagged, "{id}: {found} violations on\n{source}");
        }
    }

    #[test]
    fn each_rule_flags_the_fix_before_and_passes_it_after_as_its_page_quotes() {
        for builtin in builtins() {
            let (id, fix) = (builtin.meta.id, &builtin.meta.fix);
            let before = format!("{id}-fix/before");
            assert_ne!(violations_of(id, &before), 0, "{before} passes {id}");
            assert_quotes(&before, fix.before);
            let after = format!("{id}-fix/after");
            assert_eq!(violations_of(id, &after), 0, "{after} fails {id}");
            assert_quotes(&after, fix.after);
        }
    }

    #[test]
    fn passing_the_value_cuts_the_class_ref_cycle() {
        let id = "class-ref-cycle";
        assert_eq!(violations_of(id, "class-ref-cycle-value-fix/before"), 1);
        assert_eq!(violations_of(id, "class-ref-cycle-value-fix/after"), 0);
    }
}
