//! The members and signals a script declares along its `extends` chain.
use std::iter;

use super::{Resolver, ScriptClass, split_outer};
use crate::model::{DeclarationKind, Origin};

impl<'f> Resolver<'f> {
    /// The script on the `extends` chain of the script at `path` that
    /// declares the signal `name`. `None` for an engine signal, and for a
    /// chain through a class gdarch can't follow.
    pub(in crate::graph) fn signal_declarer(&self, path: &str, name: &str) -> Option<&'f str> {
        let declarer = self.chain(path)?.find(|class| {
            self.declared.get(&(class.path, class.class, name)) == Some(&DeclarationKind::Signal)
        })?;
        Some(declarer.path)
    }

    /// The script on the `extends` chain of the script at `path` that
    /// declares the member `name`, and what the member holds when its
    /// declaration says. `None` when no project script on the chain
    /// declares it.
    pub(in crate::graph) fn member(
        &self,
        path: &str,
        name: &str,
    ) -> Option<(&'f str, Option<&'f Origin>)> {
        let mut chain = self.chain(path)?;
        let declarer =
            chain.find(|class| self.declared.contains_key(&(class.path, class.class, name)))?;
        let facts = self.scripts.get(declarer.path)?;
        let mut types = facts.member_types.iter();
        let typed =
            types.rfind(|member| member.class.as_deref() == declarer.class && member.name == name);
        Some((declarer.path, typed.map(|member| &member.origin)))
    }

    /// The file-level class of the script at `path`, then each project class
    /// it extends.
    fn chain(&self, path: &str) -> Option<impl Iterator<Item = ScriptClass<'f>>> {
        let (&path, _) = self.scripts.get_key_value(path)?;
        let file = ScriptClass { path, class: None };
        let chain = iter::successors(Some(file), |&class| self.parent_class(class));
        // More steps than scripts means the chain loops, which Godot rejects.
        Some(chain.take(self.scripts.len() + 1))
    }

    /// The project script that declares the class `name`, `Foo` or
    /// `Foo.Inner`, if one does.
    // shortcut: an inner class counts as its file, so a member is looked up
    // at file level. Upgrade if a corpus reads members through inner classes.
    pub(in crate::graph) fn class_script(&self, name: &str) -> Option<&'f str> {
        self.classes.get(split_outer(name).0).copied()
    }
}
