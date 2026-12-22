//! Resolves one reference through the class, autoload, uid and file tables.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter;
use std::ops::ControlFlow;

use crate::engine::GodotVersion;
use crate::model::{
    DeclarationKind, FileKind, Mechanism, Reference, SceneFacts, ScriptFacts, Target, class_path,
    is_external,
};

pub(super) mod constants;
mod disk;
mod members;
mod parent;
mod path;

use path::{is_user_path, relative_path};

/// The tables a reference resolves through.
pub(super) struct Resolver<'f> {
    /// Every script's facts, by path.
    pub(super) scripts: BTreeMap<&'f str, &'f ScriptFacts>,
    /// The kind of each declaration, by script path, class and name.
    pub(super) declared: HashMap<Declared<'f>, DeclarationKind>,
    /// The string of each `const` that one string literal sets, by
    /// script path, class and name.
    pub(super) constants: HashMap<Declared<'f>, &'f str>,
    pub(super) classes: BTreeMap<&'f str, &'f str>,
    pub(super) autoloads: BTreeMap<&'f str, &'f str>,
    pub(super) uids: BTreeMap<&'f str, &'f str>,
    /// The uids of files on disk that are no project files, such as a
    /// texture's in its `.import` file or a shader's in its `.uid` file.
    pub(super) asset_uids: BTreeSet<&'f str>,
    pub(super) files: BTreeSet<&'f str>,
    /// Every file and folder on disk the walk reached, project file or not,
    /// but not the hidden ones.
    pub(super) existing: &'f BTreeSet<String>,
    /// Every file and folder Godot's editor scan skips, such as one below a
    /// `.gdignore`. They are on disk but make no dependency.
    pub(super) hidden: &'f BTreeSet<String>,
    /// The `GDExtension` class names `gdarch.toml` lists.
    pub(super) extension_classes: &'f BTreeSet<String>,
    /// The Godot version whose engine names resolve.
    pub(super) godot: GodotVersion,
}

/// What a reference points to.
pub(super) enum Resolution {
    /// A project file, and the mechanism of the dependency it makes.
    File(String, Mechanism),
    /// Something gdarch doesn't follow: an engine or global name, an
    /// inherited member, a file that is no project file, or a name that a
    /// file gdarch can't read may declare.
    Ignored,
    /// A target gdarch can't find (SPEC.md §4.4).
    Unresolved,
}

impl<'f> Resolver<'f> {
    /// What `reference` in the file `from` points to.
    pub(super) fn resolve(&self, from: &str, reference: &Reference) -> Resolution {
        let mechanism = reference.mechanism;
        // Godot resolves a relative preload() against the script's folder,
        // and a relative load() against res://.
        let base = if mechanism == Mechanism::Load {
            ""
        } else {
            from
        };
        match &reference.target {
            Target::Class(name) => self.resolve_name(from, reference, name, Position::Type),
            Target::Value(name) => self.resolve_name(from, reference, name, Position::Value),
            Target::Path(path) | Target::PathClass { path, .. } => match mechanism {
                Mechanism::Extends => self.extends_script(from, path),
                _ => self.resolve_written_path(base, path, mechanism),
            },
            Target::Resource { uid, path } => {
                self.resolve_entry(from, uid.as_deref(), path, mechanism)
            }
            Target::Constant(name) => self.resolve_constant(from, base, reference, name),
            Target::Expression | Target::Undeclared(_) => Resolution::Unresolved,
        }
    }

    /// What an `ext_resource` points to, through [`Self::resolve_resource`].
    fn resolve_entry(
        &self,
        from: &str,
        uid: Option<&str>,
        path: &str,
        mechanism: Mechanism,
    ) -> Resolution {
        if let Some(found) = self.resolve_resource(from, uid, path) {
            return Resolution::File(found, mechanism);
        }
        if uid.is_some_and(|uid| self.is_known_uid(uid)) {
            return Resolution::Ignored;
        }
        self.resolve_written_path(from, path, mechanism)
    }

    /// A name through the class and autoload tables, then the engine,
    /// listed extension and global names, then the classes it may inherit
    /// (SPEC.md §4.4).
    /// `extends Outer.Inner` depends on `Outer`'s file.
    fn resolve_name(
        &self,
        from: &str,
        reference: &Reference,
        name: &str,
        position: Position,
    ) -> Resolution {
        let (outer, _) = split_outer(name);
        if let Some(found) = self.resolve_class(outer, reference.mechanism) {
            return found;
        }
        if self.godot.is_class(outer)
            || self.godot.is_singleton(outer)
            || self.extension_classes.contains(outer)
            || self.godot.is_global(outer)
        {
            return Resolution::Ignored;
        }
        let lookups = enclosing_classes(reference)
            .into_iter()
            .map(|class| self.inherited(ScriptClass { path: from, class }, outer, position));
        match first_found(lookups) {
            Lookup::Missing => Resolution::Unresolved,
            Lookup::Found | Lookup::Unknown => Resolution::Ignored,
        }
    }

    /// Whether `class`, or a class it inherits, declares `name`.
    fn inherited(&self, class: ScriptClass<'_>, name: &str, position: Position) -> Lookup {
        let mut current = Parent::Script(class);
        // More steps than scripts means the chain loops, which Godot rejects.
        let mut steps = 0..=self.scripts.len();
        while let Parent::Script(class) = current
            && steps.next().is_some()
        {
            current = match self.step(class, name, position) {
                ControlFlow::Continue(parent) => parent,
                ControlFlow::Break(found) => return found,
            };
        }
        match current {
            Parent::Engine(parent) if self.godot.has_member(parent, name) => Lookup::Found,
            Parent::Engine(_) => Lookup::Missing,
            Parent::Script(_) | Parent::Unknown => Lookup::Unknown,
        }
    }

    /// One step up a chain: the parent of `class`, or a break with what the
    /// walk found when `class` declares `name` or sits in a script gdarch
    /// can't read, missing or broken.
    fn step(
        &self,
        class: ScriptClass<'_>,
        name: &str,
        position: Position,
    ) -> ControlFlow<Lookup, Parent<'f>> {
        let readable = self
            .scripts
            .get(class.path)
            .filter(|script| script.parse_error.is_none());
        let Some(script) = readable else {
            return ControlFlow::Break(Lookup::Unknown);
        };
        let kind = self.declared.get(&(class.path, class.class, name));
        if kind.is_some_and(|&kind| position.allows(kind)) {
            return ControlFlow::Break(Lookup::Found);
        }
        ControlFlow::Continue(self.parent(script, class.class))
    }

    /// A name through the class table, else through the autoload table.
    /// `None` when neither holds it. A use makes an `autoload` dependency.
    /// An `extends` makes an `extends` dependency on a singleton's `.gd`
    /// file, and is unresolved for a singleton that is a project file of
    /// another kind, as Godot rejects it. Godot tests the extension of the
    /// path it resolved a `uid://` to. Godot rejects a `class_name` that
    /// hides an autoload, so the table order changes nothing.
    fn resolve_class(&self, name: &str, mechanism: Mechanism) -> Option<Resolution> {
        if let Some(path) = self.classes.get(name) {
            return Some(Resolution::File((*path).to_string(), mechanism));
        }
        let path = self.autoloads.get(name)?;
        if mechanism != Mechanism::Extends {
            return Some(self.resolve_written_path("", path, Mechanism::Autoload));
        }
        match self.resolve_written_path("", path, mechanism) {
            Resolution::File(file, _) if FileKind::of(&file) != Some(FileKind::Script) => {
                Some(Resolution::Unresolved)
            }
            found => Some(found),
        }
    }

    /// The project class `class` extends, if it is one.
    fn parent_class(&self, class: ScriptClass<'f>) -> Option<ScriptClass<'f>> {
        match self.parent(self.scripts.get(class.path)?, class.class) {
            Parent::Script(parent) => Some(parent),
            Parent::Engine(_) | Parent::Unknown => None,
        }
    }

    /// The project file of the singleton autoload `name`, if it has one.
    pub(super) fn autoload(&self, name: &str) -> Option<String> {
        let path = self.autoloads.get(name)?;
        match self.resolve_written_path("", path, Mechanism::Autoload) {
            Resolution::File(file, _) => Some(file),
            Resolution::Ignored | Resolution::Unresolved => None,
        }
    }

    /// A path as a file writes it: a project file; nothing, for a `user://`
    /// path or a file on disk that is no project file; or unresolved when it
    /// names a missing file. Godot maps `user://` to the user data
    /// folder, outside the project (`ProjectSettings::globalize_path`).
    fn resolve_written_path(&self, from: &str, path: &str, mechanism: Mechanism) -> Resolution {
        if is_user_path(path) {
            return Resolution::Ignored;
        }
        if let Some(found) = self.resolve_path(from, path) {
            return Resolution::File(found, mechanism);
        }
        if self.exists(from, path) {
            Resolution::Ignored
        } else {
            Resolution::Unresolved
        }
    }

    /// Whether `path`, as the file `from` writes it, names a file or folder
    /// on disk: a known `uid://`, or a path whose file or folder the walk
    /// reached. `res://` itself is the project root.
    pub(super) fn exists(&self, from: &str, path: &str) -> bool {
        if path.starts_with("uid://") {
            return self.is_known_uid(path);
        }
        relative_path(from, path)
            .is_some_and(|path| path.is_empty() || self.existing.contains(&path))
    }

    /// Whether a project file or another file on disk has the uid `uid`.
    pub(super) fn is_known_uid(&self, uid: &str) -> bool {
        self.uids.contains_key(uid) || self.asset_uids.contains(uid)
    }

    /// The project file of an `ext_resource`: by `uid` when it is known, else
    /// by `path`, relative to the file's folder as `ResourceLoaderText` reads
    /// it. A known uid wins even over a valid path, as it does in Godot, so
    /// the uid of a file that is no project file gives `None`.
    pub(super) fn resolve_resource(
        &self,
        from: &str,
        uid: Option<&str>,
        path: &str,
    ) -> Option<String> {
        match uid.filter(|uid| self.is_known_uid(uid)) {
            Some(uid) => self.uids.get(uid).map(|found| (*found).to_string()),
            None => self.resolve_path(from, path),
        }
    }

    /// Whether the script at `path`, or a project script it extends,
    /// declares `name` with an `@export` annotation.
    pub(super) fn exports(&self, path: &str, name: &str) -> bool {
        let Some((&path, _)) = self.scripts.get_key_value(path) else {
            return false;
        };
        self.class_chain(path, None).any(|(path, class)| {
            let kind = self.declared.get(&(path, class.as_deref(), name));
            kind == Some(&DeclarationKind::ExportVar)
        })
    }

    /// The project file of the `ext_resource` with `id` in `scene`.
    pub(super) fn resolve_ext(&self, scene: &SceneFacts, id: &str) -> Option<String> {
        let entry = scene.ext_resource(id)?;
        self.resolve_resource(&scene.path, entry.uid.as_deref(), &entry.path)
    }

    /// A `uid://` path through the uid table, or any other path through
    /// `relative_path`. `None` unless it names a project file.
    pub(super) fn resolve_path(&self, from: &str, path: &str) -> Option<String> {
        let resolved = if path.starts_with("uid://") {
            self.uids.get(path).map(|path| (*path).to_string())
        } else {
            relative_path(from, path)
        };
        resolved.filter(|path| self.files.contains(path.as_str()))
    }

    /// How many project classes deep the class `class` of the script `path`
    /// is: 1 for a class that extends an engine or addon class, plus 1 per
    /// project class above it outside `addons/`. A class gdarch can't find
    /// ends the count.
    pub(super) fn depth(&self, path: &'f str, class: Option<&str>) -> usize {
        // An addon class ends the count like an engine class, since the
        // project can't shorten its chain. The set counts each class of a
        // chain that loops once.
        let classes: HashSet<_> = self
            .class_chain(path, class)
            .take_while(|(path, _)| !is_external(path))
            .collect();
        classes.len()
    }

    /// Every project class above the class `class` of the script `path`,
    /// those under `addons/` included. A chain that loops never makes a class
    /// its own base.
    pub(super) fn bases(&self, path: &'f str, class: Option<&str>) -> HashSet<ClassKey<'f>> {
        let mut classes: HashSet<_> = self.class_chain(path, class).collect();
        classes.remove(&(path, class.map(str::to_string)));
        classes
    }

    /// Whether the class `class` declares a `func` or `static func` `name`.
    pub(super) fn declares_method(&self, (path, class): &ClassKey<'_>, name: &str) -> bool {
        let kind = self.declared.get(&(*path, class.as_deref(), name));
        kind.is_some_and(|kind| kind.is_method())
    }

    /// The class `class` of the script `path`, then each project class above
    /// it. Unlike [`Self::chain`], it follows a sibling inner class.
    /// A chain that loops, which Godot rejects, repeats its classes and
    /// stops after more steps than there are classes.
    fn class_chain(
        &self,
        path: &'f str,
        class: Option<&str>,
    ) -> impl Iterator<Item = ClassKey<'f>> {
        let start = Some((path, class.map(str::to_string)));
        let chain = iter::successors(start, |(path, class)| {
            self.script_parent(path, class.as_deref())
        });
        chain.take(self.scripts.len() + self.declared.len() + 1)
    }

    /// The project class that the class `class` of the script `path`
    /// extends, a sibling inner class included, or `None` for any other parent.
    fn script_parent(&self, path: &'f str, class: Option<&str>) -> Option<ClassKey<'f>> {
        let script = *self.scripts.get(path)?;
        let extends = script.references.iter().find(|r| extends_of(r, class))?;
        if let Target::Class(name) = &extends.target
            && let Some(inner) = self.inner_class(path, extends, name)
        {
            return Some((path, Some(inner)));
        }
        match self.parent(script, class) {
            Parent::Script(found) => Some((found.path, found.class.map(str::to_string))),
            Parent::Engine(_) | Parent::Unknown => None,
        }
    }

    /// The inner class of the script `path` that the `extends` naming `name`
    /// names, as `Outer.Inner`: one declared in a class around the
    /// extending class, which hides a `class_name` of the same name.
    fn inner_class(&self, path: &str, extends: &Reference, name: &str) -> Option<String> {
        let (outer, _) = split_outer(name);
        let scope = enclosing_classes(extends).into_iter().find(|&scope| {
            self.declared.get(&(path, scope, outer)) == Some(&DeclarationKind::Class)
        })?;
        Some(class_path(scope, name))
    }
}

/// Where a name sits, which decides what a declaration of it can be.
#[derive(Clone, Copy)]
enum Position {
    /// A type: an inner class, an enum or a constant. An engine member of
    /// any kind counts, so an inherited engine enum does.
    Type,
    /// A value: any member.
    Value,
}

impl Position {
    /// Whether a project declaration of `kind` can be named here.
    const fn allows(self, kind: DeclarationKind) -> bool {
        match self {
            Self::Type => matches!(
                kind,
                DeclarationKind::Class | DeclarationKind::Enum | DeclarationKind::Const
            ),
            Self::Value => true,
        }
    }
}

/// What a walk up an inheritance chain finds for a name.
enum Lookup {
    Found,
    Missing,
    /// A class on the way may declare it, but gdarch can't read that class.
    Unknown,
}

/// The class a script's class extends.
enum Parent<'s> {
    Script(ScriptClass<'s>),
    Engine(&'s str),
    Unknown,
}

/// A class of a project script: the file itself, or an inner class of it.
#[derive(Clone, Copy)]
struct ScriptClass<'s> {
    path: &'s str,
    /// As `Outer.Inner`, or `None` for the file.
    class: Option<&'s str>,
}

/// `Found` for the first walk that finds the name. Otherwise `Unknown` if
/// any walk is, else `Missing`.
fn first_found(lookups: impl Iterator<Item = Lookup>) -> Lookup {
    let mut result = Lookup::Missing;
    for lookup in lookups {
        match lookup {
            Lookup::Found => return Lookup::Found,
            Lookup::Unknown => result = Lookup::Unknown,
            Lookup::Missing => {}
        }
    }
    result
}

/// A dotted name's first part, and the rest when there is one.
fn split_outer(name: &str) -> (&str, Option<&str>) {
    match name.split_once('.') {
        Some((outer, rest)) => (outer, Some(rest)),
        None => (name, None),
    }
}

/// Whether `reference` is the `extends` of the class `class`.
fn extends_of(reference: &Reference, class: Option<&str>) -> bool {
    reference.mechanism == Mechanism::Extends && reference.class.as_deref() == class
}

/// The classes a name in `reference` resolves through, innermost first: its
/// inner class, each enclosing class, then the file as `None`. An `extends`
/// names its own class's base, so its walk starts at the enclosing class.
fn enclosing_classes(reference: &Reference) -> Vec<Option<&str>> {
    let inner = reference.class.as_deref();
    let outward = iter::successors(inner, |class| {
        class.rsplit_once('.').map(|(outer, _)| outer)
    });
    let mut classes: Vec<Option<&str>> = outward.map(Some).chain([None]).collect();
    if reference.mechanism == Mechanism::Extends {
        classes.remove(0);
    }
    classes
}

/// A class of a project script: the script's path, and the inner class as
/// `Outer.Inner`, or `None` for the file's class.
pub(super) type ClassKey<'f> = (&'f str, Option<String>);

/// A declaration's script path, enclosing class and name.
pub(super) type Declared<'f> = (&'f str, Option<&'f str>, &'f str);

/// The kind of every declaration of `scripts`. Godot rejects two members of
/// one class with the same name, so the last one wins.
pub(super) fn declared(scripts: &[ScriptFacts]) -> HashMap<Declared<'_>, DeclarationKind> {
    let declarations = scripts.iter().flat_map(|script| {
        let path = script.path.as_str();
        script.declarations.iter().map(move |declaration| {
            let key = (
                path,
                declaration.class.as_deref(),
                declaration.name.as_str(),
            );
            (key, declaration.kind)
        })
    });
    declarations.collect()
}
