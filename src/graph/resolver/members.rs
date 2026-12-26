//! The members and signals a script declares along its `extends` chain.
use std::iter;

use super::{Parent, Resolver, ScriptClass, split_outer};
use crate::model::{DeclarationKind, Object, Origin, ScriptFacts, Start};

impl<'f> Resolver<'f> {
    /// The script on the `extends` chain of the script at `path` that
    /// declares the signal `name`. `None` for an engine signal, and for a
    /// chain through a class gdarch can't follow.
    pub(in crate::graph) fn signal_declarer(&self, path: &str, name: &str) -> Option<&'f str> {
        let declarer = self.chain(path, None)?.find(|class| {
            self.declared.get(&(class.path, class.class, name)) == Some(&DeclarationKind::Signal)
        })?;
        Some(declarer.path)
    }

    /// The member `name` of the class `class` of the script at `path`, or of
    /// a project class it extends. `None` when no project class on the chain
    /// declares it.
    pub(in crate::graph) fn member(
        &self,
        path: &str,
        class: Option<&str>,
        name: &str,
    ) -> Option<Member<'f>> {
        let mut chain = self.chain(path, class)?;
        let declarer =
            chain.find(|class| self.declared.contains_key(&(class.path, class.class, name)))?;
        let facts = self.scripts.get(declarer.path)?;
        let mut types = facts.member_types.iter();
        let typed =
            types.rfind(|member| member.class.as_deref() == declarer.class && member.name == name);
        Some(Member {
            declarer: declarer.path,
            origin: typed.map(|member| &member.origin),
        })
    }

    /// What `object`, named in the script at `path`, holds, read one member
    /// at a time through what each declaration says. `None` when a
    /// declaration doesn't say, or when a step before the last holds
    /// anything but an object of a project class. `Lookups::start` in
    /// `node_paths/signals.rs` starts the same walk for a connection's
    /// receiver, and gives scripts where this gives a type.
    pub(in crate::graph) fn held_origin(&self, path: &str, object: &Object) -> Option<Origin> {
        let (origin, members) = match (&object.start, object.members.split_first()) {
            (Start::Held(origin), _) => (origin.clone(), object.members.as_slice()),
            (Start::Own { class }, Some((first, rest))) => {
                (self.own_origin(path, class.as_deref(), first)?, rest)
            }
            (Start::Own { .. }, None) => return None,
        };
        let mut members = members.iter();
        members.try_fold(origin, |origin, name| self.member_origin(&origin, name))
    }

    /// What the member `name` of an object of the type `origin` holds.
    fn member_origin(&self, origin: &Origin, name: &str) -> Option<Origin> {
        let Origin::Class(class) = origin else {
            return None;
        };
        let Parent::Script(class) = self.class_parent(class) else {
            return None;
        };
        self.member(class.path, class.class, name)?.origin.cloned()
    }

    /// What the name `name` holds in the class `class` of the script at
    /// `path`: a member on its `extends` chain, else an autoload, whose name
    /// is also a type. `None` when a class around it declares `name`, which
    /// hides the autoload.
    fn own_origin(&self, path: &str, class: Option<&str>, name: &str) -> Option<Origin> {
        match self.member(path, class, name) {
            Some(member) => member.origin.cloned(),
            None if self.outer_declares(path, class, name) => None,
            None => self.autoload(name).map(|_| Origin::Class(name.to_string())),
        }
    }

    /// Whether a class around the class `class` of the script at `path`, the
    /// file's included, declares `name`.
    fn outer_declares(&self, path: &str, class: Option<&str>, name: &str) -> bool {
        let mut outward = iter::successors(class, |class| {
            class.rsplit_once('.').map(|(outer, _)| outer)
        });
        let declares = |class| self.declared.contains_key(&(path, class, name));
        declares(None) || outward.any(|class| declares(Some(class)))
    }

    /// The facts of the script at `path`, then of each project script it
    /// extends, whose code runs on the same node.
    pub(in crate::graph) fn lineage(&self, path: &str) -> impl Iterator<Item = &'f ScriptFacts> {
        let chain = self.chain(path, None).into_iter().flatten();
        let files = chain.filter(|class| class.class.is_none());
        files.filter_map(|class| self.scripts.get(class.path).copied())
    }

    /// The class `class` of the script at `path`, `None` for the file, then
    /// each project class it extends.
    pub(super) fn chain(
        &self,
        path: &str,
        class: Option<&str>,
    ) -> Option<impl Iterator<Item = ScriptClass<'f>>> {
        let (&path, _) = self.scripts.get_key_value(path)?;
        let class = match class {
            Some(class) => Some(self.class_key(path, class)?),
            None => None,
        };
        let first = ScriptClass { path, class };
        let chain = iter::successors(Some(first), |&class| self.parent_class(class));
        // More steps than scripts means the chain loops, which Godot rejects.
        Some(chain.take(self.scripts.len() + 1))
    }

    /// The inner class `class` of the script at `path`, borrowed from the
    /// facts of a member or the `extends` it has. `None` when it has neither,
    /// so no member to find.
    fn class_key(&self, path: &str, class: &str) -> Option<&'f str> {
        let facts = self.scripts.get(path)?;
        let declared = facts.declarations.iter().filter_map(|d| d.class.as_deref());
        let extending = facts.references.iter().filter_map(|r| r.class.as_deref());
        declared.chain(extending).find(|found| *found == class)
    }

    /// The project script that declares the class `name`, `Foo` or
    /// `Foo.Inner`, if one does.
    // shortcut: an inner class counts as its file, so a member is looked up
    // at file level. Upgrade if a corpus reads members through inner classes.
    pub(in crate::graph) fn class_script(&self, name: &str) -> Option<&'f str> {
        self.classes.get(split_outer(name).0).copied()
    }
}

/// A member a class declares, found on its `extends` chain.
#[derive(Debug, Clone, Copy)]
pub(in crate::graph) struct Member<'f> {
    /// The script whose class declares it.
    pub(in crate::graph) declarer: &'f str,
    /// What it holds, when its declaration says.
    pub(in crate::graph) origin: Option<&'f Origin>,
}
