//! The string a constant names, for a `load()` or `preload()` of it.
use std::collections::HashMap;

use super::{Declared, Resolution, Resolver, ScriptClass, enclosing_classes};
use crate::model::{Declaration, Reference, ScriptFacts};

impl<'f> Resolver<'f> {
    /// What a `load()` or `preload()` of the constant `name` in `reference`
    /// in the file `from` points to: its string, resolved from `base` like
    /// the same literal, nothing when a broken script may declare it, else
    /// unresolved.
    pub(super) fn resolve_constant(
        &self,
        from: &str,
        base: &str,
        reference: &Reference,
        name: &str,
    ) -> Resolution {
        match self.constant(from, reference, name) {
            Constant::Found(value) => self.resolve_written_path(base, value, reference.mechanism),
            Constant::Missing => Resolution::Unresolved,
            Constant::Unknown => Resolution::Ignored,
        }
    }

    /// The string the constant `name` in `reference` in the file `from`
    /// holds, when one string literal sets it.
    pub(super) fn constant_string(
        &self,
        from: &str,
        reference: &Reference,
        name: &str,
    ) -> Option<&'f str> {
        match self.constant(from, reference, name) {
            Constant::Found(value) => Some(value),
            Constant::Missing | Constant::Unknown => None,
        }
    }

    /// The string the constant `name` holds. `Class.NAME` looks in a project
    /// class or a singleton autoload's script, a bare `NAME` in the class
    /// `reference` sits in, then each class around it. Each look walks up
    /// the `extends` chain. `Missing` when no class declares the name, or
    /// when the first that does gives it no recorded string.
    fn constant(&self, from: &str, reference: &Reference, name: &str) -> Constant<'f> {
        let Some((class, constant)) = name.split_once('.') else {
            return self.declared_string(from, &enclosing_classes(reference), name);
        };
        if let Some(path) = self.classes.get(class) {
            return self.declared_string(path, &[None], constant);
        }
        match self.autoload(class) {
            Some(path) => self.declared_string(&path, &[None], constant),
            None => Constant::Missing,
        }
    }

    /// The recorded string of `name` in the first class that declares it,
    /// walking up the `extends` chain from each of `classes` of the script
    /// `path` in turn. `Unknown` when the walk meets a script that failed to
    /// parse first, since that class may declare the name (SPEC.md §4.4).
    fn declared_string(&self, path: &str, classes: &[Option<&str>], name: &str) -> Constant<'f> {
        let chains = classes.iter().filter_map(|&class| self.chain(path, class));
        let stop = chains
            .flatten()
            .find(|&class| self.is_broken(class) || self.declares(class, name));
        let Some(declarer) = stop else {
            return Constant::Missing;
        };
        if self.is_broken(declarer) {
            return Constant::Unknown;
        }
        let key = (declarer.path, declarer.class, name);
        self.constants
            .get(&key)
            .map_or(Constant::Missing, |&value| Constant::Found(value))
    }

    /// Whether the script of `class` failed to parse.
    fn is_broken(&self, class: ScriptClass<'_>) -> bool {
        self.scripts
            .get(class.path)
            .is_some_and(|script| script.parse_error.is_some())
    }

    /// Whether `class` declares a member `name`.
    fn declares(&self, class: ScriptClass<'_>, name: &str) -> bool {
        self.declared.contains_key(&(class.path, class.class, name))
    }
}

/// What a walk up an inheritance chain finds for a constant.
enum Constant<'f> {
    /// The string the first declaration sets.
    Found(&'f str),
    /// No class declares it, or the first that does sets no string.
    Missing,
    /// A class on the way may declare it, but its script failed to parse.
    Unknown,
}

/// The string of every `const` of `scripts` that one string literal
/// sets.
pub(in crate::graph) fn constants(scripts: &[ScriptFacts]) -> HashMap<Declared<'_>, &str> {
    let constants = scripts.iter().flat_map(|script| {
        let path = script.path.as_str();
        script
            .declarations
            .iter()
            .filter_map(move |declaration| constant_literal(path, declaration))
    });
    constants.collect()
}

/// The key and string of `declaration` in the script `path` when it is a
/// `const` that one string literal sets.
fn constant_literal<'f>(
    path: &'f str,
    declaration: &'f Declaration,
) -> Option<(Declared<'f>, &'f str)> {
    let literal = declaration.literal.as_deref()?;
    let key = (
        path,
        declaration.class.as_deref(),
        declaration.name.as_str(),
    );
    Some((key, literal))
}
