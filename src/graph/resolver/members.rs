//! The members and signals a script declares along its `extends` chain.
use std::iter;

use super::{Parent, Resolver, ScriptClass, split_outer};
use crate::model::{DeclarationKind, Object, Origin, ScriptFacts, Start, Step};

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
        let (declarer, kind) = chain.find_map(|class| self.declaration_in(class, name))?;
        let facts = self.scripts.get(declarer.path)?;
        let mut types = facts.member_types.iter();
        let typed =
            types.rfind(|member| member.class.as_deref() == declarer.class && member.name == name);
        Some(Member {
            declarer: declarer.path,
            kind,
            origin: typed.map(|member| &member.origin),
        })
    }

    /// `class` and the kind of the member `name`, when its own body declares it.
    fn declaration_in(
        &self,
        class: ScriptClass<'f>,
        name: &str,
    ) -> Option<(ScriptClass<'f>, DeclarationKind)> {
        let kind = self.declared.get(&(class.path, class.class, name))?;
        Some((class, *kind))
    }

    /// What `object`, named in the script at `path`, holds, read one step
    /// at a time through what each declaration says. A method read as a value
    /// is a `Callable`. `None` when a declaration doesn't say, or when a
    /// step before the last holds anything but an object of a project class
    /// or a typed collection. `Lookups::start` in
    /// `node_paths/signals.rs` starts the same walk for a connection's
    /// receiver, and gives scripts where this gives a type.
    pub(in crate::graph) fn held_origin(&self, path: &str, object: &Object) -> Option<Origin> {
        let (origin, steps) = match (&object.start, object.steps.split_first()) {
            (Start::Held(origin), _) => (origin.clone(), object.steps.as_slice()),
            (Start::Own { class }, Some((Step::Member(first), rest))) => {
                (self.own_origin(path, class.as_deref(), first)?, rest)
            }
            (Start::Own { .. }, Some((Step::Element, _)) | None) => return None,
        };
        let mut steps = steps.iter();
        steps.try_fold(origin, |origin, step| self.step_origin(&origin, step))
    }

    /// What `step`, read on an object of the type `origin`, holds.
    fn step_origin(&self, origin: &Origin, step: &Step) -> Option<Origin> {
        match (origin, step) {
            (Origin::Class(class), Step::Member(name)) => self.member_origin(class, name),
            (Origin::Collection { element, .. }, Step::Element) => {
                Some(Origin::Class(element.clone()))
            }
            _ => None,
        }
    }

    /// What the member `name` of an object of the project class `class` holds.
    fn member_origin(&self, class: &str, name: &str) -> Option<Origin> {
        let Parent::Script(class) = self.class_parent(class) else {
            return None;
        };
        self.member(class.path, class.class, name)?.held()
    }

    /// A `Callable` when `object`, named in the script at `path`, is a method
    /// or a `Callable` variable read on the name of a project class, as in
    /// `Util.log_it`. gdarch resolves no other chain that starts at a class
    /// name.
    pub(in crate::graph) fn static_callable(&self, path: &str, object: &Object) -> Option<Origin> {
        let (Start::Own { class }, [Step::Member(owner), Step::Member(name)]) =
            (&object.start, object.steps.as_slice())
        else {
            return None;
        };
        let class = class.as_deref();
        let own = self.member(path, class, owner).map(|member| member.kind);
        let declared = own.or_else(|| self.outer_kind(path, class, owner));
        // Any other declaration hides the class.
        if declared.is_some_and(|kind| kind != DeclarationKind::ClassName) {
            return None;
        }
        let origin = self.member_origin(owner, name)?;
        (origin == Origin::callable()).then_some(origin)
    }

    /// What the name `name` holds in the class `class` of the script at
    /// `path`: a member on its `extends` chain, else an autoload, whose name
    /// is also a type. `None` when a class around it declares `name`, which
    /// hides the autoload.
    fn own_origin(&self, path: &str, class: Option<&str>, name: &str) -> Option<Origin> {
        match self.member(path, class, name) {
            Some(member) => member.held(),
            None if self.outer_kind(path, class, name).is_some() => None,
            None => self.autoload(name).map(|_| Origin::Class(name.to_string())),
        }
    }

    /// The kind of the nearest declaration of `name` in the class `class` of
    /// the script at `path` or a class around it, the file's included.
    fn outer_kind(&self, path: &str, class: Option<&str>, name: &str) -> Option<DeclarationKind> {
        let outward = iter::successors(class, |class| {
            class.rsplit_once('.').map(|(outer, _)| outer)
        });
        let mut outward = outward.map(Some).chain(iter::once(None));
        outward.find_map(|class| self.declared.get(&(path, class, name)).copied())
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
    /// What kind of declaration it is.
    kind: DeclarationKind,
    /// What it holds, when its declaration says.
    pub(in crate::graph) origin: Option<&'f Origin>,
}

impl Member<'_> {
    /// What reading it as a value gives: a `Callable` for a method, else
    /// what its declaration says it holds.
    fn held(&self) -> Option<Origin> {
        if self.kind.is_method() {
            return Some(Origin::callable());
        }
        self.origin.cloned()
    }
}
