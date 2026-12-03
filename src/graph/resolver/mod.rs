//! Resolves one reference through the class, autoload, uid and file tables.
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter;
use std::ops::ControlFlow;

use crate::engine;
use crate::model::{
    Declaration, DeclarationKind, FileKind, Mechanism, Reference, SceneFacts, ScriptFacts, Target,
    class_path, is_external,
};

mod disk;
mod members;
mod path;

use path::relative_path;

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
            Target::Path(path) | Target::PathClass { path, .. } => {
                self.resolve_written_path(base, path, mechanism)
            }
            Target::Resource { uid, path } => {
                self.resolve_entry(from, uid.as_deref(), path, mechanism)
            }
            Target::Constant(name) => match self.constant(from, reference, name) {
                Constant::Found(value) => self.resolve_written_path(base, value, mechanism),
                Constant::Missing => Resolution::Unresolved,
                Constant::Unknown => Resolution::Ignored,
            },
            Target::Expression | Target::Undeclared(_) => Resolution::Unresolved,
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

    /// An `ext_resource` by its `uid`, else by its `path`. A known uid of a
    /// file that is no project file wins over a stale path too.
    fn resolve_entry(
        &self,
        from: &str,
        uid: Option<&str>,
        path: &str,
        mechanism: Mechanism,
    ) -> Resolution {
        if let Some(found) = uid.and_then(|uid| self.uids.get(uid)) {
            return Resolution::File((*found).to_string(), mechanism);
        }
        if uid.is_some_and(|uid| self.asset_uids.contains(uid)) {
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
        if engine::is_class(outer)
            || engine::is_singleton(outer)
            || self.extension_classes.contains(outer)
            || engine::is_global(outer)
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
            Parent::Engine(parent) if engine::has_member(parent, name) => Lookup::Found,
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

    /// What the class `class` of `script` extends. With no `extends`, it is
    /// `RefCounted`.
    fn parent(&self, script: &'f ScriptFacts, class: Option<&str>) -> Parent<'f> {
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
        let found = self.resolve_path(&script.path, written);
        found.map_or(Parent::Unknown, |path| self.script_class(&path, inner))
    }

    /// The class `class` of the project script at `path`, `Unknown` when
    /// `path` is no script gdarch read. It borrows the scripts table's own
    /// key, so the walk doesn't copy it.
    fn script_class(&self, path: &str, class: Option<&'f str>) -> Parent<'f> {
        let script = self.scripts.get_key_value(path);
        script.map_or(Parent::Unknown, |(&path, _)| {
            Parent::Script(ScriptClass { path, class })
        })
    }

    /// The class an `extends` names: a project class or one of its inner
    /// classes, as in `Outer.Inner`, a singleton autoload's script, or an
    /// engine class, in the order `resolve_class_inheritance` tries them
    /// (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 495-520).
    fn class_parent(&self, name: &'f str) -> Parent<'f> {
        let (outer, inner) = split_outer(name);
        if let Some(path) = self.classes.get(outer) {
            return Parent::Script(ScriptClass { path, class: inner });
        }
        if let Some(path) = self.autoload(outer) {
            return self.script_class(&path, inner);
        }
        if inner.is_none() && engine::is_class(outer) {
            return Parent::Engine(outer);
        }
        // A sibling inner class, a missing name, or a listed extension
        // class, whose members gdarch can't see.
        Parent::Unknown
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

    /// A path as a file writes it: a project file, a file on disk that is
    /// no project file, or unresolved when it names a missing file.
    fn resolve_written_path(&self, from: &str, path: &str, mechanism: Mechanism) -> Resolution {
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

    /// An `ext_resource`: by `uid` when the table holds it, else by `path`,
    /// relative to the file's folder as `ResourceLoaderText` reads it. A
    /// known uid wins even over a valid path, as it does in Godot.
    pub(super) fn resolve_resource(
        &self,
        from: &str,
        uid: Option<&str>,
        path: &str,
    ) -> Option<String> {
        match uid.and_then(|uid| self.uids.get(uid)) {
            Some(found) => Some((*found).to_string()),
            None => self.resolve_path(from, path),
        }
    }

    /// Whether the script at `path`, or a project script it extends,
    /// declares `name` with an `@export` annotation.
    pub(super) fn exports(&self, path: &str, name: &str) -> bool {
        let Some((&path, _)) = self.scripts.get_key_value(path) else {
            return false;
        };
        let chain = iter::successors(Some((path, None)), |(path, class)| {
            self.script_parent(path, class.as_deref())
        });
        // A chain that loops, which Godot rejects, stops after as many steps.
        let mut chain = chain.take(self.scripts.len() + self.declared.len() + 1);
        chain.any(|(path, class)| {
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
    fn resolve_path(&self, from: &str, path: &str) -> Option<String> {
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
        let start = Some((path, class.map(str::to_string)));
        let chain = iter::successors(start, |(path, class)| {
            self.script_parent(path, class.as_deref())
        });
        // An addon class ends the count like an engine class, since the
        // project can't shorten its chain. A chain that loops, which Godot
        // rejects, counts each class on it once.
        let classes: HashSet<_> = chain
            .take(self.scripts.len() + self.declared.len() + 1)
            .take_while(|(path, _)| !is_external(path))
            .collect();
        classes.len()
    }

    /// The project class that the class `class` of the script `path`
    /// extends, a sibling inner class included, or `None` for any other parent.
    fn script_parent(
        &self,
        path: &'f str,
        class: Option<&str>,
    ) -> Option<(&'f str, Option<String>)> {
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

/// What a walk up an inheritance chain finds for a constant.
enum Constant<'f> {
    /// The string the first declaration sets.
    Found(&'f str),
    /// No class declares it, or the first that does sets no string.
    Missing,
    /// A class on the way may declare it, but its script failed to parse.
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

/// The string of every `const` of `scripts` that one string literal
/// sets.
pub(super) fn constants(scripts: &[ScriptFacts]) -> HashMap<Declared<'_>, &str> {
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
