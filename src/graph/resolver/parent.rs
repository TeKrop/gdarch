//! The class a script's class extends.
use super::{Parent, Resolution, Resolver, ScriptClass, extends_of, split_outer};
use crate::model::{Mechanism, ScriptFacts, Target};

impl<'f> Resolver<'f> {
    /// What the class `class` of `script` extends. With no `extends`, it is
    /// `RefCounted`.
    pub(super) fn parent(&self, script: &'f ScriptFacts, class: Option<&str>) -> Parent<'f> {
        let extends = script.references.iter().find(|r| extends_of(r, class));
        let Some(extends) = extends else {
            return Parent::Engine("RefCounted");
        };
        let (written, inner) = match &extends.target {
            Target::Class(name) => return self.class_parent(name),
            Target::Path(written) => (written, None),
            Target::PathClass { path, class } => (path, Some(class.as_str())),
            _ => return Parent::Unknown,
        };
        match self.extends_script(&script.path, written) {
            Resolution::File(path, _) => self.script_class(&path, inner),
            Resolution::Ignored | Resolution::Unresolved => Parent::Unknown,
        }
    }

    /// The script an `extends` path names. A `uid://` path names none at a
    /// Godot version that refuses it, which makes no dependency and ends
    /// the class chain.
    pub(super) fn extends_script(&self, from: &str, path: &str) -> Resolution {
        if path.starts_with("uid://") && !self.godot.extends_takes_uid() {
            return Resolution::Ignored;
        }
        self.resolve_written_path(from, path, Mechanism::Extends)
    }

    /// The class `class` of the project script at `path`, `Unknown` when
    /// `path` is no script gdarch read. It borrows the scripts table's own
    /// key, so the walk doesn't copy it.
    pub(super) fn script_class(&self, path: &str, class: Option<&'f str>) -> Parent<'f> {
        let script = self.scripts.get_key_value(path);
        script.map_or(Parent::Unknown, |(&path, _)| {
            Parent::Script(ScriptClass { path, class })
        })
    }

    /// The class an `extends` names: a project class or one of its inner
    /// classes, as in `Outer.Inner`, a singleton autoload's script, or an
    /// engine class, in the order `resolve_class_inheritance` tries them
    /// (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 495-520; 4.8-stable, lines 504-529).
    pub(super) fn class_parent(&self, name: &'f str) -> Parent<'f> {
        let (outer, inner) = split_outer(name);
        if let Some(path) = self.classes.get(outer) {
            return Parent::Script(ScriptClass { path, class: inner });
        }
        if let Some(path) = self.autoload(outer) {
            return self.script_class(&path, inner);
        }
        if inner.is_none() && self.godot.is_class(outer) {
            return Parent::Engine(outer);
        }
        // A sibling inner class, a missing name, or a listed extension
        // class, whose members gdarch can't see.
        Parent::Unknown
    }
}
