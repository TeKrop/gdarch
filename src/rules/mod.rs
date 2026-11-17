//! The `Rule` trait, `declare_rule!`, the registry and one file per built-in.
use crate::model::{Project, Violation};

mod dependency_cycle;

pub(crate) trait Rule {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "config finds rules by ID (#46)")
    )]
    fn id(&self) -> &str;
    fn check(&self, project: &Project, out: &mut Vec<Violation>);
}

/// What the registry and the docs generator know about a built-in.
pub(crate) struct Meta {
    pub(crate) id: &'static str,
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
/// comment into `DOCS`. A built-in with no source fails to compile.
macro_rules! declare_rule {
    (
        $(#[doc = $doc:literal])*
        pub(crate) struct $name:ident { $($fields:tt)* }
        meta: $meta:expr
    ) => {
        $(#[doc = $doc])*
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

/// Every built-in rule.
// shortcut: this is also `recommended`, at error, until config collects presets from each META (#46).
pub(crate) fn registry() -> Vec<Box<dyn Rule>> {
    vec![Box::new(dependency_cycle::DependencyCycle {})]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_file_is_registered_once_with_a_kebab_case_id() {
        #[expect(clippy::disallowed_methods, reason = "the test lists the rule files")]
        let entries = std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src/rules")).unwrap();
        let mut files: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != "mod.rs" && name != "forbid.rs")
            .collect();
        files.sort();
        let rules = registry();
        let mut ids: Vec<&str> = rules.iter().map(|rule| rule.id()).collect();
        for id in &ids {
            let kebab = id.split('-').all(|part| {
                !part.is_empty()
                    && part
                        .chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
            });
            assert!(kebab, "{id} is not kebab-case");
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
