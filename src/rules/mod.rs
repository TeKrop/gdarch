//! The `Rule` trait, `declare_rule!`, the registry and one file per built-in.
use std::collections::BTreeMap;

use serde::de::DeserializeOwned;

use crate::config::{Config, RuleEntry};
use crate::model::{Error, Level, Project, Violation};

mod dependency_cycle;

pub(crate) trait Rule {
    #[expect(dead_code, reason = "per-rule exclude finds rules by ID (#65)")]
    fn id(&self) -> &str;
    fn check(&self, project: &Project, out: &mut Vec<Violation>);
}

/// What the registry and the docs generator know about a built-in.
pub(crate) struct Meta {
    pub(crate) id: &'static str,
    /// Each preset the rule is in, with its level there.
    pub(crate) presets: &'static [(Preset, Level)],
    pub(crate) sources: &'static [Source],
}

/// A published reference a built-in rests on.
#[expect(dead_code, reason = "the docs generator reads sources (#51)")]
pub(crate) struct Source {
    pub(crate) title: &'static str,
    pub(crate) url: &'static str,
    pub(crate) quote: &'static str,
    pub(crate) strength: Strength,
}

pub(crate) enum Strength {
    Verified,
}

/// Wraps a built-in's struct and its `META`, and copies the struct's `///`
/// comment into `DOCS`. The struct's fields are its settings, deserialized
/// from its `[rules]` entry. A built-in with no source fails to compile.
macro_rules! declare_rule {
    (
        $(#[doc = $doc:literal])*
        pub(crate) struct $name:ident { $($fields:tt)* }
        meta: $meta:expr
    ) => {
        $(#[doc = $doc])*
        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "kebab-case")]
        pub(crate) struct $name { $($fields)* }

        impl $name {
            pub(crate) const META: $crate::rules::Meta = $meta;
            #[expect(dead_code, reason = "the docs generator reads DOCS (#51)")]
            pub(crate) const DOCS: &str = concat!($($doc, "\n"),*);
        }

        const _: () = assert!(
            !$name::META.sources.is_empty(),
            "a built-in rule cites at least one source"
        );
    };
}
use declare_rule;

/// Builds a built-in from the settings in its `[rules]` entry.
type Build = fn(toml::Table) -> Result<Box<dyn Rule>, toml::de::Error>;

fn build<R: Rule + DeserializeOwned + 'static>(
    settings: toml::Table,
) -> Result<Box<dyn Rule>, toml::de::Error> {
    Ok(Box::new(toml::Value::Table(settings).try_into::<R>()?))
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
}

/// Every built-in rule's `META` and its builder.
fn builtins() -> Vec<(&'static Meta, Build)> {
    use dependency_cycle::DependencyCycle;

    vec![(&DependencyCycle::META, build::<DependencyCycle>)]
}

/// A rule that runs, at the level config resolved for it.
pub(crate) struct Enabled {
    pub(crate) rule: Box<dyn Rule>,
    pub(crate) level: Level,
}

/// The rules that run under `config`: the chosen preset's rules at their
/// preset level, with each `[rules]` entry's level and settings on top.
pub(crate) fn registry(config: &Config) -> Result<Vec<Enabled>, Error> {
    let builtins = builtins();
    let preset = preset(config)?;
    let mut entries: BTreeMap<&str, &RuleEntry> = config
        .rules()
        .iter()
        .map(|entry| (entry.id.get_ref().as_str(), entry))
        .collect();
    let mut enabled = Vec::new();
    for (meta, build) in builtins {
        let entry = entries.remove(meta.id);
        let rule =
            build(entry.map_or_default(|entry| entry.settings.clone())).map_err(|error| {
                let span = entry.map_or_default(|entry| entry.span.clone());
                config.error(&span, format!("{}: {}", meta.id, error.message()))
            })?;
        let level = match entry.and_then(|entry| entry.level) {
            Some(level) => level.to_level(),
            None => meta
                .presets
                .iter()
                .find(|(name, _)| *name == preset)
                .map(|&(_, level)| level),
        };
        if let Some(level) = level {
            enabled.push(Enabled { rule, level });
        }
    }
    // Every built-in took its entry, so what is left names no rule.
    if let Some(entry) = entries.into_values().next() {
        let message = format!("unknown rule `{}`", entry.id.get_ref());
        return Err(config.error(&entry.id.span(), message));
    }
    Ok(enabled)
}

/// The preset `config` names, or `recommended` when it names none.
fn preset(config: &Config) -> Result<Preset, Error> {
    let Some(name) = config.preset() else {
        return Ok(Preset::Recommended);
    };
    if let Some(preset) = Preset::ALL
        .into_iter()
        .find(|preset| preset.name() == name.get_ref())
    {
        return Ok(preset);
    }
    let known: Vec<String> = Preset::ALL
        .iter()
        .map(|preset| format!("`{}`", preset.name()))
        .collect();
    let message = format!(
        "unknown preset `{}`, expected one of {}",
        name.get_ref(),
        known.join(", ")
    );
    Err(config.error(&name.span(), message))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One `-`-separated part of a kebab-case ID: lowercase letters and digits.
    fn is_kebab_part(part: &str) -> bool {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
    }

    #[test]
    fn every_rule_file_is_registered_once_with_a_kebab_case_id() {
        #[expect(clippy::disallowed_methods, reason = "the test lists the rule files")]
        let entries = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/rules")).unwrap();
        let mut files: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "mod.rs" && name != "forbid.rs")
            .collect();
        files.sort();
        let mut ids: Vec<&str> = builtins().iter().map(|(meta, _)| meta.id).collect();
        for id in &ids {
            assert!(id.split('-').all(is_kebab_part), "{id} is not kebab-case");
        }
        ids.sort_unstable();
        let unique = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), unique, "duplicate rule IDs");
        let expected: Vec<String> = ids
            .iter()
            .map(|id| format!("{}.rs", id.replace('-', "_")))
            .collect();
        assert_eq!(files, expected);
    }
}
