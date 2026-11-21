//! Resolves references across files into dependencies, and finds tangles.
use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::iter;
use std::ops::ControlFlow;
use std::path::PathBuf;

use crate::engine;
use crate::model::{
    Confidence, DeclarationKind, Dependency, FileKind, Mechanism, Project, ProjectSettings,
    Reference, SceneFacts, ScriptFacts, ScriptValue, Target, UidFile, Unresolved, Warning,
};

/// The analyzed project from every project file, the facts of its scripts,
/// scenes and resources, its `.uid` files and `project.godot`. `existing`
/// holds every file on disk that the walk reached, project file or not.
pub(crate) fn build(
    files: Vec<String>,
    existing: &BTreeSet<String>,
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    uid_files: &[UidFile],
    settings: &ProjectSettings,
) -> Project {
    let project_files: BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut warnings = Vec::new();
    let resolver = Resolver {
        scripts: scripts
            .iter()
            .map(|script| (script.path.as_str(), script))
            .collect(),
        declared: declared(scripts),
        inner_classes: inner_classes(scripts),
        max_steps: class_count(scripts),
        classes: class_paths(scripts, &mut warnings),
        autoloads: autoload_paths(settings),
        uids: uid_paths(scenes, uid_files, &project_files, &mut warnings),
        files: project_files,
        existing,
    };
    let Resolved {
        mut dependencies,
        mut unresolved,
    } = resolve_all(scripts, scenes, &resolver);
    // The scene factory drop: a script may use the scene whose root it attaches to.
    let roots = root_scripts(scenes, &resolver);
    dependencies.retain(|d| roots.get(d.to.as_str()) != Some(&d.from));
    dependencies.sort();
    unresolved.sort();
    let tangles = tangles(&files, &dependencies);
    Project {
        files,
        dependencies,
        tangles,
        unresolved,
        warnings,
    }
}

/// What the references of every script and scene resolve to, in reference
/// order.
struct Resolved {
    /// Without self-references and resource-refs to anything but a scene or
    /// resource.
    dependencies: Vec<Dependency>,
    unresolved: Vec<Unresolved>,
}

/// Resolves the references of every script and scene.
fn resolve_all(
    scripts: &[ScriptFacts],
    scenes: &[SceneFacts],
    resolver: &Resolver<'_>,
) -> Resolved {
    let script_references = scripts.iter().map(|s| (&s.path, &s.references));
    let scene_references = scenes.iter().map(|s| (&s.path, &s.references));
    let references = script_references
        .chain(scene_references)
        .flat_map(|(from, references)| references.iter().map(move |reference| (from, reference)));
    let mut dependencies = Vec::new();
    let mut unresolved = Vec::new();
    for (from, reference) in references {
        let (to, mechanism) = match resolver.resolve(from, reference) {
            Resolution::File(to, mechanism) if to != *from => (to, mechanism),
            Resolution::Unresolved => {
                unresolved.push(Unresolved {
                    from: from.clone(),
                    line: reference.line,
                    mechanism: reference.mechanism,
                    target: reference.target.to_written(),
                });
                continue;
            }
            Resolution::File(..) | Resolution::Ignored => continue,
        };
        // A resource-ref to anything but a scene or resource makes no dependency.
        if reference.mechanism == Mechanism::ResourceRef
            && FileKind::of(&to) != Some(FileKind::Scene)
        {
            continue;
        }
        dependencies.push(Dependency {
            from: from.clone(),
            line: reference.line,
            to,
            mechanism,
            confidence: Confidence::Certain,
        });
    }
    Resolved {
        dependencies,
        unresolved,
    }
}

/// The path of the script that declares each `class_name`. Godot rejects a
/// duplicate, so the first in path order wins and each later one adds a
/// warning to `warnings`.
fn class_paths<'s>(
    scripts: &'s [ScriptFacts],
    warnings: &mut Vec<Warning>,
) -> BTreeMap<&'s str, &'s str> {
    let class_names = scripts.iter().flat_map(|script| {
        script
            .declarations
            .iter()
            .filter(|declaration| declaration.kind == DeclarationKind::ClassName)
            .map(|declaration| (declaration.name.as_str(), script.path.as_str()))
    });
    let mut classes: BTreeMap<&str, &str> = BTreeMap::new();
    for (name, path) in class_names {
        first_wins(&mut classes, name, path, warnings, "declares class_name");
    }
    classes
}

/// Puts `path` in `table` under `name` unless a path is there already. A
/// different path there wins, and `path` gets a warning that names it.
fn first_wins<'s>(
    table: &mut BTreeMap<&'s str, &'s str>,
    name: &'s str,
    path: &'s str,
    warnings: &mut Vec<Warning>,
    verb: &str,
) {
    match table.entry(name) {
        Entry::Vacant(entry) => {
            entry.insert(path);
        }
        Entry::Occupied(entry) if *entry.get() != path => warnings.push(Warning {
            path: PathBuf::from(path),
            position: None,
            message: format!(
                "{verb} {name} like {first}, so gdarch resolves {name} to {first}",
                first = entry.get()
            ),
        }),
        Entry::Occupied(_) => {}
    }
}

/// The path of the file each `uid://` names: a scene's or resource's header,
/// or a `.uid` file next to a project file. The first in path order wins,
/// and each later one adds a warning to `warnings`.
fn uid_paths<'f>(
    scenes: &'f [SceneFacts],
    uid_files: &'f [UidFile],
    files: &BTreeSet<&str>,
    warnings: &mut Vec<Warning>,
) -> BTreeMap<&'f str, &'f str> {
    let headers = scenes
        .iter()
        .filter_map(|scene| Some((scene.uid.as_deref()?, scene.path.as_str())));
    // Godot reads `a.gd.uid` only while `a.gd` exists, so a `.uid` file left
    // behind by a move outside the editor names nothing.
    let uid_files = uid_files
        .iter()
        .filter(|file| files.contains(file.path.as_str()))
        .map(|file| (file.uid.as_str(), file.path.as_str()));
    let mut pairs: Vec<(&str, &str)> = headers.chain(uid_files).collect();
    pairs.sort_by_key(|&(_, path)| path);
    let mut uids = BTreeMap::new();
    for (uid, path) in pairs {
        first_wins(&mut uids, uid, path, warnings, "has");
    }
    uids
}

/// The path of each singleton autoload, as `project.godot` writes it, by
/// name. An autoload without the `*` has no global name to reach it by.
fn autoload_paths(settings: &ProjectSettings) -> BTreeMap<&str, &str> {
    settings
        .autoloads
        .iter()
        .filter(|autoload| autoload.singleton)
        .map(|autoload| (autoload.name.as_str(), autoload.path.as_str()))
        .collect()
}

/// Each scene whose root node runs a project script, to that script.
fn root_scripts<'s>(
    scenes: &'s [SceneFacts],
    resolver: &Resolver<'_>,
) -> BTreeMap<&'s str, String> {
    let by_path: BTreeMap<&str, &SceneFacts> = scenes
        .iter()
        .map(|scene| (scene.path.as_str(), scene))
        .collect();
    scenes
        .iter()
        .filter_map(|scene| Some((scene.path.as_str(), root_script(scene, &by_path, resolver)?)))
        .collect()
}

/// The script that runs on `scene`'s root: its own `script`, or for an
/// inherited scene with none, the base scene's, up the chain. `script = null`
/// clears it.
fn root_script(
    scene: &SceneFacts,
    scenes: &BTreeMap<&str, &SceneFacts>,
    resolver: &Resolver<'_>,
) -> Option<String> {
    let mut scene = scene;
    // More steps than scenes means the chain loops, which Godot rejects.
    for _ in 0..=scenes.len() {
        let root = scene.nodes.first()?;
        let id = match &root.script {
            Some(ScriptValue::Ext(id)) => id,
            Some(ScriptValue::Sub(_) | ScriptValue::Null) => return None,
            None => root.instance.as_ref()?,
        };
        let entry = scene.ext_resource(id)?;
        let target = resolver.resolve_resource(&scene.path, entry.uid.as_deref(), &entry.path)?;
        if root.script.is_some() {
            return Some(target);
        }
        scene = scenes.get(target.as_str())?;
    }
    None
}

/// The tables a reference resolves through.
struct Resolver<'f> {
    /// Every script's facts, by path.
    scripts: BTreeMap<&'f str, &'f ScriptFacts>,
    /// The kind of each declaration, by script path, class and name.
    declared: HashMap<Declared<'f>, DeclarationKind>,
    /// Each script's inner classes that hold a declaration or a reference,
    /// as `Outer.Inner`, by script path.
    inner_classes: HashMap<&'f str, HashSet<&'f str>>,
    /// The most steps one walk up a chain takes: one per class of the
    /// project. A walk that takes more loops, which Godot rejects.
    // shortcut: the walks that look up sibling bases share this budget, so a
    // long legal chain through many of them can stop as unknown and hide a
    // missing name. Give each lookup its own budget and a visited set if a
    // corpus shows one.
    max_steps: usize,
    classes: BTreeMap<&'f str, &'f str>,
    autoloads: BTreeMap<&'f str, &'f str>,
    uids: BTreeMap<&'f str, &'f str>,
    files: BTreeSet<&'f str>,
    /// Every file on disk the walk reached, project file or not.
    existing: &'f BTreeSet<String>,
}

/// What a reference points to.
enum Resolution {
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
    fn resolve(&self, from: &str, reference: &Reference) -> Resolution {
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
                match uid.as_deref().and_then(|uid| self.uids.get(uid)) {
                    Some(found) => Resolution::File((*found).to_string(), mechanism),
                    None => self.resolve_written_path(from, path, mechanism),
                }
            }
            Target::Expression | Target::Undeclared(_) => Resolution::Unresolved,
        }
    }

    /// A name through the class and autoload tables, then the engine and
    /// global names, then the classes it may inherit (SPEC.md §4.4).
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
        if engine::is_class(outer) || engine::is_singleton(outer) || engine::is_global(outer) {
            return Resolution::Ignored;
        }
        // An `extends` names its own class's base, so only enclosing classes hold it.
        let own = (reference.mechanism != Mechanism::Extends).then(|| {
            let class = reference.class.as_deref();
            self.inherited(ScriptClass { path: from, class }, outer, position)
        });
        let enclosing = iter::once_with(|| {
            let mut steps = self.max_steps;
            self.enclosing(from, reference, outer, &mut steps)
        });
        match first_found(own.into_iter().chain(enclosing)) {
            Lookup::Missing => Resolution::Unresolved,
            Lookup::Declared(_) | Lookup::Engine | Lookup::Unknown => Resolution::Ignored,
        }
    }

    /// Whether `class`, or a class it inherits, declares `name`.
    fn inherited<'s>(&self, class: ScriptClass<'s>, name: &str, position: Position) -> Lookup<'s>
    where
        'f: 's,
    {
        let mut steps = self.max_steps;
        self.walk(class, name, position, &mut steps)
    }

    /// Whether `class`, or a class it inherits, declares `name`, in at most
    /// `steps` steps. A walk that looks up a sibling base on the way takes
    /// its steps from the same budget.
    fn walk<'s>(
        &self,
        class: ScriptClass<'s>,
        name: &str,
        position: Position,
        steps: &mut usize,
    ) -> Lookup<'s>
    where
        'f: 's,
    {
        let mut current = Parent::Script(class);
        while let Parent::Script(class) = current
            && let Some(left) = steps.checked_sub(1)
        {
            *steps = left;
            current = match self.step(class, name, position, steps) {
                ControlFlow::Continue(parent) => parent,
                ControlFlow::Break(found) => return found,
            };
        }
        match current {
            Parent::Engine(_) if !position.sees_engine_members() => Lookup::Missing,
            Parent::Engine(parent) if engine::has_member(parent, name) => Lookup::Engine,
            Parent::Engine(_) => Lookup::Missing,
            Parent::Script(_) | Parent::Unknown => Lookup::Unknown,
        }
    }

    /// One step up a chain: the parent of `class`, or a break with what the
    /// walk found when `class` declares `name` or sits in a script gdarch
    /// can't read, missing or broken.
    fn step<'s>(
        &self,
        class: ScriptClass<'s>,
        name: &str,
        position: Position,
        steps: &mut usize,
    ) -> ControlFlow<Lookup<'s>, Parent<'f>> {
        let readable = self
            .scripts
            .get(class.path)
            .filter(|script| script.parse_error.is_none());
        let Some(script) = readable else {
            return ControlFlow::Break(Lookup::Unknown);
        };
        let kind = self.declared.get(&(class.path, class.class, name));
        if kind.is_some_and(|&kind| position.allows(kind)) {
            return ControlFlow::Break(Lookup::Declared(class));
        }
        ControlFlow::Continue(self.parent(script, class.class, steps))
    }

    /// What the class `class` of `script` extends. With no `extends`, it is
    /// `RefCounted`.
    fn parent(
        &self,
        script: &'f ScriptFacts,
        class: Option<&str>,
        steps: &mut usize,
    ) -> Parent<'f> {
        let extends = script.references.iter().find(|r| extends_of(r, class));
        let Some(extends) = extends else {
            return Parent::Engine(IMPLICIT_BASE);
        };
        let (written, inner) = match &extends.target {
            Target::Class(name) => return self.class_parent(&script.path, extends, name, steps),
            Target::Path(written) => (written, None),
            Target::PathClass { path, class } => (path, Some(class.as_str())),
            _ => return Parent::Unknown,
        };
        let found = self.resolve_path(&script.path, written);
        // The scripts table's own key, so the walk borrows instead of copying.
        let script = found.and_then(|path| self.scripts.get_key_value(path.as_str()));
        script.map_or(Parent::Unknown, |(&path, _)| {
            Parent::Script(ScriptClass { path, class: inner })
        })
    }

    /// The class `extends`, in the script at `from`, names as `name`: a
    /// project class or one of its inner classes, as in `Outer.Inner`, an
    /// engine class, or an inner class of an enclosing class.
    fn class_parent(
        &self,
        from: &'f str,
        extends: &'f Reference,
        name: &'f str,
        steps: &mut usize,
    ) -> Parent<'f> {
        let (outer, inner) = split_outer(name);
        match self.classes.get(outer) {
            Some(path) => Parent::Script(ScriptClass { path, class: inner }),
            None if inner.is_none() && engine::is_class(outer) => Parent::Engine(outer),
            None => self.sibling(from, extends, name, steps),
        }
    }

    /// The inner class `name` that an enclosing class of `extends`, or one
    /// of its parents, declares. Godot rejects an inner class named like a
    /// `class_name`, so the class table goes first.
    fn sibling(
        &self,
        from: &'f str,
        extends: &'f Reference,
        name: &str,
        steps: &mut usize,
    ) -> Parent<'f> {
        let (outer, _) = split_outer(name);
        match self.enclosing(from, extends, outer, steps) {
            Lookup::Declared(at) => self.inner_class(at, name),
            // A missing base already counts through the `extends` itself.
            Lookup::Engine | Lookup::Missing | Lookup::Unknown => Parent::Unknown,
        }
    }

    /// Whether a class that encloses the class `reference` sits in, or a
    /// project parent of it, declares `name` as an inner class can see it.
    /// Every walk takes its steps from `steps`.
    fn enclosing<'s>(
        &self,
        from: &'s str,
        reference: &'s Reference,
        name: &str,
        steps: &mut usize,
    ) -> Lookup<'s>
    where
        'f: 's,
    {
        let lookups = enclosing_classes(reference).map(|class| {
            self.walk(
                ScriptClass { path: from, class },
                name,
                Position::Enclosing,
                steps,
            )
        });
        first_found(lookups)
    }

    /// The inner class `name`, as `A` or `A.Deep`, of the class `at`.
    /// `Unknown` when `at` declares no such class, as when `A` is a
    /// constant that may hold a script.
    fn inner_class(&self, at: ScriptClass<'f>, name: &str) -> Parent<'f> {
        let (first, rest) = split_outer(name);
        let kind = self.declared.get(&(at.path, at.class, first));
        if kind != Some(&DeclarationKind::Class) {
            return Parent::Unknown;
        }
        let joined = at
            .class
            .map_or_else(|| first.to_string(), |outer| format!("{outer}.{first}"));
        // The table's own string, so the walk borrows instead of copying.
        let class = self
            .inner_classes
            .get(at.path)
            .and_then(|classes| classes.get(joined.as_str()));
        let Some(&class) = class else {
            // No member and no `extends`: a bare `RefCounted`, with no `Deep`.
            return match rest {
                None => Parent::Engine(IMPLICIT_BASE),
                Some(_) => Parent::Unknown,
            };
        };
        let found = ScriptClass {
            path: at.path,
            class: Some(class),
        };
        match rest {
            Some(rest) => self.inner_class(found, rest),
            None => Parent::Script(found),
        }
    }

    /// A name through the class table, else through the autoload table,
    /// which makes an `autoload` dependency. `None` when neither holds it.
    /// Godot rejects a `class_name` that hides an autoload, so the table
    /// order changes nothing, and `extends` can't name an autoload.
    fn resolve_class(&self, name: &str, mechanism: Mechanism) -> Option<Resolution> {
        if let Some(path) = self.classes.get(name) {
            return Some(Resolution::File((*path).to_string(), mechanism));
        }
        if mechanism == Mechanism::Extends {
            return None;
        }
        let path = self.autoloads.get(name)?;
        Some(self.resolve_written_path("", path, Mechanism::Autoload))
    }

    /// A path as a file writes it: a project file, a file on disk that is
    /// no project file, or unresolved when it names a missing file.
    fn resolve_written_path(&self, from: &str, path: &str, mechanism: Mechanism) -> Resolution {
        if let Some(found) = self.resolve_path(from, path) {
            return Resolution::File(found, mechanism);
        }
        // shortcut: an unknown uid:// counts as nothing, since textures and
        // other imported files keep their uid in `.import` files gdarch
        // doesn't read. Read them if a deleted file named by uid goes unseen.
        let on_disk = path.starts_with("uid://")
            || relative_path(from, path).is_some_and(|path| self.existing.contains(&path));
        if on_disk {
            Resolution::Ignored
        } else {
            Resolution::Unresolved
        }
    }

    /// An `ext_resource`: by `uid` when the table holds it, else by `path`,
    /// relative to the file's folder as `ResourceLoaderText` reads it. A
    /// known uid wins even over a valid path, as it does in Godot.
    fn resolve_resource(&self, from: &str, uid: Option<&str>, path: &str) -> Option<String> {
        match uid.and_then(|uid| self.uids.get(uid)) {
            Some(found) => Some((*found).to_string()),
            None => self.resolve_path(from, path),
        }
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
}

/// Where a name sits, which decides what a declaration of it can be.
#[derive(Clone, Copy)]
enum Position {
    /// A type: an inner class, an enum or a constant. An engine member of
    /// any kind counts, so an inherited engine enum does.
    Type,
    /// A value: any member.
    Value,
    /// A name an inner class reads from a class that encloses it: an inner
    /// class, an enum or a constant a project script declares. No engine
    /// member counts, since Godot rejects them all there.
    Enclosing,
}

impl Position {
    /// Whether an engine member at the end of the chain can be named here.
    const fn sees_engine_members(self) -> bool {
        !matches!(self, Self::Enclosing)
    }

    /// Whether a project declaration of `kind` can be named here.
    const fn allows(self, kind: DeclarationKind) -> bool {
        match self {
            Self::Type | Self::Enclosing => matches!(
                kind,
                DeclarationKind::Class | DeclarationKind::Enum | DeclarationKind::Const
            ),
            Self::Value => true,
        }
    }
}

/// What a walk up an inheritance chain finds for a name.
enum Lookup<'s> {
    /// This project class declares it.
    Declared(ScriptClass<'s>),
    /// The engine class at the end of the chain has it.
    Engine,
    /// No class on the chain declares it.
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

/// The first walk that finds the name. Otherwise `Unknown` if any walk
/// is, else `Missing`.
fn first_found<'s>(lookups: impl Iterator<Item = Lookup<'s>>) -> Lookup<'s> {
    let mut result = Lookup::Missing;
    for lookup in lookups {
        match lookup {
            Lookup::Declared(_) | Lookup::Engine => return lookup,
            Lookup::Unknown => result = Lookup::Unknown,
            Lookup::Missing => {}
        }
    }
    result
}

/// The class a class with no `extends` inherits.
const IMPLICIT_BASE: &str = "RefCounted";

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

/// The classes that enclose the inner class `reference` sits in, innermost
/// first, then the file as `None`. None at file level.
fn enclosing_classes(reference: &Reference) -> impl Iterator<Item = Option<&str>> {
    let inner = reference.class.as_deref();
    let outward = iter::successors(inner, |class| {
        class.rsplit_once('.').map(|(outer, _)| outer)
    });
    outward.skip(1).map(Some).chain(inner.map(|_| None))
}

/// A declaration's script path, enclosing class and name.
type Declared<'f> = (&'f str, Option<&'f str>, &'f str);

/// The kind of every declaration of `scripts`. Godot rejects two members of
/// one class with the same name, so the last one wins.
fn declared(scripts: &[ScriptFacts]) -> HashMap<Declared<'_>, DeclarationKind> {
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

/// Each script's inner classes that hold a declaration or a reference, as
/// `Outer.Inner`, by script path.
fn inner_classes(scripts: &[ScriptFacts]) -> HashMap<&str, HashSet<&str>> {
    let classes = scripts.iter().map(|script| {
        let declared = script
            .declarations
            .iter()
            .filter_map(|d| d.class.as_deref());
        let referenced = script.references.iter().filter_map(|r| r.class.as_deref());
        (script.path.as_str(), declared.chain(referenced).collect())
    });
    classes.collect()
}

/// How many classes `scripts` hold: each file and each inner class.
fn class_count(scripts: &[ScriptFacts]) -> usize {
    let inner = scripts
        .iter()
        .flat_map(|script| &script.declarations)
        .filter(|declaration| declaration.kind == DeclarationKind::Class);
    scripts.len() + inner.count()
}

/// A path as a file writes it, as a project-relative path. `None` when a
/// `..` climbs above the project root.
fn relative_path(from: &str, path: &str) -> Option<String> {
    let joined = match path.strip_prefix("res://") {
        Some(rest) => rest.to_string(),
        None => match from.rsplit_once('/') {
            Some((folder, _)) => format!("{folder}/{path}"),
            None => path.to_string(),
        },
    };
    let mut parts: Vec<&str> = Vec::new();
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// Tarjan's algorithm over the files: each set of two or more files that all
/// reach each other, sorted.
fn tangles(files: &[String], dependencies: &[Dependency]) -> Vec<Vec<String>> {
    let index: BTreeMap<&str, usize> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (f.as_str(), i))
        .collect();
    let mut successors = vec![BTreeSet::new(); files.len()];
    for dependency in dependencies {
        if let (Some(&from), Some(&to)) = (
            index.get(dependency.from.as_str()),
            index.get(dependency.to.as_str()),
        ) {
            successors[from].insert(to);
        }
    }
    let successors: Vec<Vec<usize>> = successors
        .into_iter()
        .map(|s| s.into_iter().collect())
        .collect();
    let mut tangles: Vec<Vec<String>> = components(&successors)
        .into_iter()
        .filter(|component| component.len() > 1)
        .map(|component| {
            let mut members: Vec<String> =
                component.into_iter().map(|i| files[i].clone()).collect();
            members.sort();
            members
        })
        .collect();
    tangles.sort();
    tangles
}

/// The strongly connected components of a graph given as successor lists.
/// Iterative, so a long chain of files can't overflow the stack.
fn components(successors: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let mut tarjan = Tarjan {
        successors,
        order: vec![usize::MAX; successors.len()],
        low: vec![0; successors.len()],
        on_stack: vec![false; successors.len()],
        stack: Vec::new(),
        next: 0,
        found: Vec::new(),
    };
    for start in 0..successors.len() {
        if tarjan.order[start] == usize::MAX {
            tarjan.visit(start);
        }
    }
    tarjan.found
}

/// The state of one run of Tarjan's algorithm. `order` is `usize::MAX` for a
/// vertex not visited yet.
struct Tarjan<'g> {
    successors: &'g [Vec<usize>],
    order: Vec<usize>,
    low: Vec<usize>,
    on_stack: Vec<bool>,
    stack: Vec<usize>,
    next: usize,
    found: Vec<Vec<usize>>,
}

impl Tarjan<'_> {
    /// Every vertex `start` reaches that no earlier call visited.
    fn visit(&mut self, start: usize) {
        // Each frame is a vertex and how many of its successors it has visited.
        let mut frames = vec![(start, 0)];
        self.enter(start);
        while self.step(&mut frames) {}
    }

    /// Moves the vertex on top of `frames` on to its next successor: enters
    /// it if it is new, or leaves the vertex once none is left. `false` once
    /// `frames` is empty.
    fn step(&mut self, frames: &mut Vec<(usize, usize)>) -> bool {
        let Some((vertex, visited)) = frames.last_mut() else {
            return false;
        };
        let vertex = *vertex;
        let Some(&successor) = self.successors[vertex].get(*visited) else {
            frames.pop();
            self.leave(vertex, frames.last().map(|&(parent, _)| parent));
            return true;
        };
        *visited += 1;
        if self.order[successor] == usize::MAX {
            self.enter(successor);
            frames.push((successor, 0));
        } else if self.on_stack[successor] {
            self.low[vertex] = self.low[vertex].min(self.order[successor]);
        }
        true
    }

    fn enter(&mut self, vertex: usize) {
        self.order[vertex] = self.next;
        self.low[vertex] = self.next;
        self.next += 1;
        self.stack.push(vertex);
        self.on_stack[vertex] = true;
    }

    /// Finishes `vertex` once all its successors are visited: hands its low
    /// link to `parent`, and pops its component if `vertex` is the root.
    fn leave(&mut self, vertex: usize, parent: Option<usize>) {
        if let Some(parent) = parent {
            self.low[parent] = self.low[parent].min(self.low[vertex]);
        }
        if self.low[vertex] == self.order[vertex] {
            self.pop_component(vertex);
        }
    }

    /// Pops the component whose first visited vertex is `root`.
    fn pop_component(&mut self, root: usize) {
        let at = self.stack.iter().rposition(|&member| member == root);
        debug_assert!(at.is_some(), "component root {root} is not on the stack");
        let component = self.stack.split_off(at.unwrap_or(0));
        for &member in &component {
            self.on_stack[member] = false;
        }
        self.found.push(component);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Autoload, Declaration, ExtResource, ParseError, SceneNode};

    /// A scene with one `ext_resource` and one reference per entry. An
    /// `attaches` entry becomes the root node's script.
    #[expect(clippy::too_many_lines, reason = "fixture data")]
    fn scene(path: &str, uid: &str, entries: &[(Mechanism, Option<&str>, &str)]) -> SceneFacts {
        let mut root = SceneNode {
            name: "Root".to_string(),
            parent: None,
            kind: None,
            instance: None,
            groups: Vec::new(),
            unique_name: false,
            script: None,
            line: 1,
        };
        let mut ext_resources = Vec::new();
        let mut references = Vec::new();
        root.script = entries
            .iter()
            .rposition(|&(mechanism, _, _)| mechanism == Mechanism::Attaches)
            .map(|line| ScriptValue::Ext(line.to_string()));
        for (line, &(mechanism, uid, path)) in entries.iter().enumerate() {
            let id = line.to_string();
            let uid = uid.map(str::to_string);
            ext_resources.push(ExtResource {
                id,
                uid: uid.clone(),
                path: path.to_string(),
                kind: None,
                line,
            });
            let target = Target::Resource {
                uid,
                path: path.to_string(),
            };
            references.push(Reference {
                mechanism,
                target,
                line,
                class: None,
            });
        }
        SceneFacts {
            path: path.to_string(),
            uid: Some(uid.to_string()),
            ext_resources,
            nodes: vec![root],
            references,
            ..SceneFacts::default()
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_scene_dependencies_by_uid_then_path() {
        use Mechanism::*;
        let files = [
            "enemy.gd",
            "enemy.tscn",
            "level.tscn",
            "stats.tres",
            "tool.gd",
        ];
        let scenes = [
            scene(
                "enemy.tscn",
                "uid://enemy",
                // A stale path, and the uid from the script's .uid file.
                &[(Attaches, Some("uid://enemy_gd"), "res://old/enemy.gd")],
            ),
            scene(
                "level.tscn",
                "uid://level",
                &[
                    (Instances, Some("uid://enemy"), "res://old/enemy.tscn"),
                    (ResourceRef, Some("uid://icon"), "res://icon.png"),
                    // An unknown uid falls back to the path.
                    (ResourceRef, Some("uid://gone"), "stats.tres"),
                    // So does the uid of a `.uid` file whose script is gone.
                    (Attaches, Some("uid://tool"), "res://tool.gd"),
                    // A script in a property is no resource-ref.
                    (ResourceRef, None, "res://tool.gd"),
                ],
            ),
        ];
        let script = ScriptFacts {
            path: "enemy.gd".to_string(),
            declarations: Vec::new(),
            parse_error: None,
            references: [
                // The scene factory idiom: dropped.
                (Preload, "res://enemy.tscn"),
                (Load, "uid://level"),
            ]
            .into_iter()
            .map(|(mechanism, path)| Reference {
                mechanism,
                target: Target::Path(path.to_string()),
                line: 1,
                class: None,
            })
            .collect(),
        };
        let uid_files = [
            UidFile {
                uid: "uid://enemy_gd".to_string(),
                path: "enemy.gd".to_string(),
            },
            // Left behind by a move outside the editor: Godot ignores it.
            UidFile {
                uid: "uid://tool".to_string(),
                path: "old/tool.gd".to_string(),
            },
        ];
        let project = build(
            files.map(str::to_string).to_vec(),
            &BTreeSet::new(),
            &[script],
            &scenes,
            &uid_files,
            &ProjectSettings::default(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
            [
                ("enemy.gd", "level.tscn", Load),
                ("enemy.tscn", "enemy.gd", Attaches),
                ("level.tscn", "enemy.tscn", Instances),
                ("level.tscn", "stats.tres", ResourceRef),
                ("level.tscn", "tool.gd", Attaches),
            ]
        );
        assert_eq!(project.tangles, [["enemy.gd", "enemy.tscn", "level.tscn"]]);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_drops_the_scene_factory_through_an_inherited_scene() {
        use Mechanism::*;
        let files = [
            "base.tscn",
            "boss.tscn",
            "cleared.tscn",
            "enemy.gd",
            "loop.tscn",
        ];
        let base = scene("base.tscn", "uid://base", &[(Attaches, None, "enemy.gd")]);
        let mut boss = scene("boss.tscn", "uid://boss", &[(Instances, None, "base.tscn")]);
        boss.nodes[0].instance = Some("0".to_string());
        // A scene that inherits from itself ends the walk.
        let mut looped = scene("loop.tscn", "uid://loop", &[(Instances, None, "loop.tscn")]);
        looped.nodes[0].instance = Some("0".to_string());
        // `script = null` clears the base scene's script: no drop.
        let mut cleared = scene(
            "cleared.tscn",
            "uid://cleared",
            &[(Instances, None, "base.tscn")],
        );
        cleared.nodes[0].instance = Some("0".to_string());
        cleared.nodes[0].script = Some(ScriptValue::Null);
        let script = ScriptFacts {
            path: "enemy.gd".to_string(),
            declarations: Vec::new(),
            parse_error: None,
            references: ["res://boss.tscn", "res://cleared.tscn", "res://loop.tscn"]
                .into_iter()
                .map(|path| Reference {
                    mechanism: Preload,
                    target: Target::Path(path.to_string()),
                    line: 1,
                    class: None,
                })
                .collect(),
        };
        let project = build(
            files.map(str::to_string).to_vec(),
            &BTreeSet::new(),
            &[script],
            &[base, boss, cleared, looped],
            &[],
            &ProjectSettings::default(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
            [
                ("base.tscn", "enemy.gd", Attaches),
                ("boss.tscn", "base.tscn", Instances),
                ("cleared.tscn", "base.tscn", Instances),
                ("enemy.gd", "cleared.tscn", Preload),
                ("enemy.gd", "loop.tscn", Preload),
            ]
        );
        // Only the kept preload of `cleared.tscn` closes a loop.
        assert_eq!(project.tangles, [["base.tscn", "cleared.tscn", "enemy.gd"]]);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_singleton_autoload_names_to_their_file() {
        let files = ["events.gd", "hud.gd", "music.tscn", "save.gd"];
        let script = ScriptFacts {
            path: "hud.gd".to_string(),
            declarations: Vec::new(),
            parse_error: None,
            references: [
                (Mechanism::ClassRef, "Events"),
                // No `*`: no global name, so `Save` stays unresolved.
                (Mechanism::ClassRef, "Save"),
                // A scene autoload by uid, as Godot 4.4+ may write it.
                (Mechanism::ClassRef, "Music"),
                // Godot can't extend an autoload by name.
                (Mechanism::Extends, "Events"),
            ]
            .into_iter()
            .map(|(mechanism, name)| Reference {
                mechanism,
                target: Target::Class(name.to_string()),
                line: 1,
                class: None,
            })
            .collect(),
        };
        let autoload = |name: &str, path: &str, singleton| Autoload {
            name: name.to_string(),
            path: path.to_string(),
            singleton,
            line: 1,
        };
        let settings = ProjectSettings {
            autoloads: vec![
                autoload("Events", "res://events.gd", true),
                autoload("Save", "res://save.gd", false),
                autoload("Music", "uid://music", true),
            ],
            ..ProjectSettings::default()
        };
        let music = scene("music.tscn", "uid://music", &[]);
        let project = build(
            files.map(str::to_string).to_vec(),
            &BTreeSet::new(),
            &[script],
            &[music],
            &[],
            &settings,
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(
            found,
            [
                ("hud.gd", "events.gd", Mechanism::Autoload),
                ("hud.gd", "music.tscn", Mechanism::Autoload),
            ]
        );
    }

    /// A script at `path` declaring `class_name`, if any, with `references`.
    fn script(path: &str, class_name: Option<&str>, references: Vec<Reference>) -> ScriptFacts {
        let declarations = class_name.map(|name| Declaration {
            kind: DeclarationKind::ClassName,
            name: name.to_string(),
            line: 1,
            public: true,
            class: None,
        });
        ScriptFacts {
            path: path.to_string(),
            declarations: declarations.into_iter().collect(),
            references,
            parse_error: None,
        }
    }

    /// A reference on line 1.
    fn reference(mechanism: Mechanism, target: Target) -> Reference {
        Reference {
            mechanism,
            target,
            line: 1,
            class: None,
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_counts_what_names_no_engine_name_project_class_or_file_on_disk() {
        use Mechanism::{ClassRef, Extends, Load, Preload};
        let path = |path: &str| Target::Path(path.to_string());
        let a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Node2D")),
                reference(ClassRef, class("Input")),
                reference(ClassRef, class("B")),
                reference(ClassRef, class("Missing")),
                // Node2D's member, then a name nothing declares.
                reference(ClassRef, value("position")),
                reference(ClassRef, value("Ghost")),
                reference(Load, Target::Expression),
                reference(Preload, path("res://icon.png")),
                reference(Preload, path("res://gone.gd")),
                reference(Preload, path("../above.gd")),
                // An imported file keeps its uid in a `.import` file gdarch doesn't read.
                reference(Preload, path("uid://imported")),
            ],
        );
        let b = script("b.gd", Some("B"), Vec::new());
        let mut c = scene(
            "c.tscn",
            "uid://c",
            &[(Mechanism::ResourceRef, None, "gone.tres")],
        );
        c.references.push(reference(
            Mechanism::Attaches,
            Target::Undeclared("9".to_string()),
        ));
        let existing = ["a.gd", "b.gd", "c.tscn", "icon.png"]
            .map(str::to_string)
            .into();
        let project = build(
            ["a.gd", "b.gd", "c.tscn"].map(str::to_string).to_vec(),
            &existing,
            &[a, b],
            &[c],
            &[],
            &ProjectSettings::default(),
        );
        let found: Vec<_> = project
            .dependencies
            .iter()
            .map(|d| (d.from.as_str(), d.to.as_str(), d.mechanism))
            .collect();
        assert_eq!(found, [("a.gd", "b.gd", ClassRef)]);
        let unresolved: Vec<_> = project
            .unresolved
            .iter()
            .map(|u| (u.from.as_str(), u.mechanism, u.target.as_deref()))
            .collect();
        assert_eq!(
            unresolved,
            [
                ("a.gd", ClassRef, Some("Ghost")),
                ("a.gd", ClassRef, Some("Missing")),
                ("a.gd", Preload, Some("../above.gd")),
                ("a.gd", Preload, Some("res://gone.gd")),
                ("a.gd", Load, None),
                // The helper puts its entries from line 0.
                ("c.tscn", Mechanism::ResourceRef, Some("gone.tres")),
                ("c.tscn", Mechanism::Attaches, Some(r#"ExtResource("9")"#)),
            ]
        );
    }

    /// A file-level declaration.
    fn declared(kind: DeclarationKind, name: &str) -> Declaration {
        Declaration {
            kind,
            name: name.to_string(),
            line: 1,
            public: true,
            class: None,
        }
    }

    /// `reference` inside the inner class `class`.
    fn inside(class: &str, mechanism: Mechanism, target: Target) -> Reference {
        Reference {
            class: Some(class.to_string()),
            ..reference(mechanism, target)
        }
    }

    fn class(name: &str) -> Target {
        Target::Class(name.to_string())
    }

    fn value(name: &str) -> Target {
        Target::Value(name.to_string())
    }

    /// The targets `scripts` leave unresolved, in order.
    fn unresolved(scripts: &[ScriptFacts]) -> Vec<String> {
        let files: Vec<String> = scripts.iter().map(|s| s.path.clone()).collect();
        let existing = files.iter().cloned().collect();
        let project = build(
            files,
            &existing,
            scripts,
            &[],
            &[],
            &ProjectSettings::default(),
        );
        project
            .unresolved
            .iter()
            .map(|u| format!("{} {}", u.from, u.target.as_deref().unwrap_or("")))
            .collect()
    }

    #[test]
    fn build_resolves_a_type_that_a_project_ancestor_declares_at_any_depth() {
        use DeclarationKind::{Class, Const, Enum};
        use Mechanism::{ClassRef, Extends};
        let mut grand = script(
            "grand.gd",
            Some("Grand"),
            vec![reference(Extends, class("Node"))],
        );
        grand.declarations.extend([
            declared(Enum, "Mode"),
            declared(Class, "Part"),
            declared(Const, "Bullet"),
        ]);
        let parent = script(
            "parent.gd",
            Some("Parent"),
            vec![reference(Extends, class("Grand"))],
        );
        let refs = ["Mode", "Part", "Bullet", "ProcessMode", "Missing"]
            .map(|name| reference(ClassRef, class(name)));
        let mut child = script("child.gd", None, vec![reference(Extends, class("Parent"))]);
        child.references.extend(refs);
        assert_eq!(unresolved(&[child, grand, parent]), ["child.gd Missing"]);
    }

    #[test]
    fn build_resolves_a_name_in_an_inner_class_through_its_own_extends() {
        use Mechanism::{ClassRef, Extends};
        let mut other = script("other.gd", Some("Other"), Vec::new());
        other
            .declarations
            .push(declared(DeclarationKind::Var, "hp"));
        let a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Node")),
                inside("In", Extends, class("Other")),
                inside("In", ClassRef, value("hp")),
                // RefCounted's, through Other.
                inside("In", ClassRef, value("reference")),
                reference(ClassRef, value("hp")),
            ],
        );
        assert_eq!(unresolved(&[a, other]), ["a.gd hp"]);
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_only_an_enclosing_class_constants_enums_and_inner_classes() {
        use DeclarationKind::{Class, Const, Enum, Func, Signal, StaticFunc, StaticVar, Var};
        use Mechanism::{ClassRef, Extends};
        let mut base = script("base.gd", None, vec![reference(Extends, class("Node"))]);
        base.declarations.extend([
            declared(Const, "BASE_C"),
            declared(Enum, "BaseE"),
            declared(Const, "BU"),
            declared(Class, "BaseInner"),
            declared(Var, "base_v"),
            declared(Func, "base_f"),
            declared(Signal, "base_sig"),
            declared(StaticVar, "base_sv"),
            declared(StaticFunc, "base_sf"),
        ]);
        let mut a = script(
            "a.gd",
            None,
            vec![reference(Extends, Target::Path("base.gd".to_string()))],
        );
        a.declarations.extend([
            declared(Const, "C"),
            declared(Enum, "E"),
            declared(Const, "UX"),
            declared(Class, "Other"),
            declared(Var, "v"),
            declared(Func, "f"),
            declared(Signal, "sig"),
            declared(StaticVar, "sv"),
            declared(StaticFunc, "sf"),
        ]);
        let names = [
            "C",
            "E",
            "UX",
            "Other",
            "BASE_C",
            "BaseE",
            "BU",
            "BaseInner",
            "v",
            "f",
            "sig",
            "sv",
            "sf",
            "base_v",
            "base_f",
            "base_sig",
            "base_sv",
            "base_sf",
            // The engine base's constant, enum, enum value, property and signal.
            "NOTIFICATION_READY",
            "ProcessMode",
            "PROCESS_MODE_INHERIT",
            "name",
            "ready",
            // RefCounted's, through `In`'s own chain.
            "reference",
        ];
        a.references
            .extend(names.map(|name| inside("In", ClassRef, value(name))));
        // Two levels deep, in type position.
        a.references
            .extend(["E", "v", "ProcessMode"].map(|name| inside("Out.In", ClassRef, class(name))));
        let expected = [
            "v",
            "f",
            "sig",
            "sv",
            "sf",
            "base_v",
            "base_f",
            "base_sig",
            "base_sv",
            "base_sf",
            "NOTIFICATION_READY",
            "ProcessMode",
            "PROCESS_MODE_INHERIT",
            "name",
            "ready",
            "v",
            "ProcessMode",
        ];
        let mut expected = expected.map(|name| format!("a.gd {name}"));
        expected.sort();
        assert_eq!(unresolved(&[a, base]), expected);
    }

    #[test]
    fn build_resolves_values_through_engine_members_and_global_names() {
        use Mechanism::{ClassRef, Extends};
        let names = [
            "position",
            "queue_free",
            "NOTIFICATION_READY",
            "KEY_ESCAPE",
            "OK",
            "PI",
            "Input",
            "ghost",
        ];
        let mut node = script("node.gd", None, vec![reference(Extends, class("Node2D"))]);
        node.references
            .extend(names.map(|name| reference(ClassRef, value(name))));
        // No extends is RefCounted, which has no `position`.
        let names = ["reference", "position"];
        let bare = script(
            "bare.gd",
            None,
            names.map(|name| reference(ClassRef, value(name))).into(),
        );
        assert_eq!(
            unresolved(&[bare, node]),
            ["bare.gd position", "node.gd ghost"]
        );
    }

    #[test]
    fn build_counts_nothing_that_a_broken_file_may_declare() {
        use Mechanism::{ClassRef, Extends};
        let broken = ParseError {
            line: 1,
            column: 1,
            message: "broken".to_string(),
        };
        let mut parent = script("parent.gd", Some("Parent"), Vec::new());
        parent.parse_error = Some(broken);
        let child = script(
            "child.gd",
            None,
            vec![
                reference(Extends, class("Parent")),
                reference(ClassRef, class("Mode")),
                reference(ClassRef, value("speed")),
            ],
        );
        let outside = script(
            "outside.gd",
            None,
            vec![
                reference(Extends, class("res://addons/base.gd")),
                reference(ClassRef, value("speed")),
            ],
        );
        assert_eq!(
            unresolved(&[child, outside, parent]),
            ["outside.gd res://addons/base.gd"]
        );
    }

    #[test]
    fn build_follows_a_dotted_extends_into_the_inner_class_and_a_sibling() {
        use Mechanism::{ClassRef, Extends};
        let mut lib = script("lib.gd", Some("Lib"), Vec::new());
        lib.declarations
            .push(declared(DeclarationKind::Class, "Inner"));
        lib.declarations.push(declared(DeclarationKind::Var, "top"));
        lib.declarations.push(Declaration {
            class: Some("Inner".to_string()),
            ..declared(DeclarationKind::Var, "deep")
        });
        let mut a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Lib.Inner")),
                reference(ClassRef, value("deep")),
                reference(ClassRef, value("top")),
                // A sibling inner class, declared by the file.
                inside("B", Extends, class("Sib")),
                inside(
                    "C",
                    Extends,
                    Target::PathClass {
                        path: "lib.gd".to_string(),
                        class: "Inner".to_string(),
                    },
                ),
                inside("C", ClassRef, value("deep")),
                inside("C", ClassRef, value("missing")),
            ],
        );
        a.declarations.push(declared(DeclarationKind::Class, "Sib"));
        assert_eq!(unresolved(&[a, lib]), ["a.gd missing", "a.gd top"]);
    }

    /// A declaration inside the inner class `class`.
    fn declared_in(class: &str, kind: DeclarationKind, name: &str) -> Declaration {
        Declaration {
            class: Some(class.to_string()),
            ..declared(kind, name)
        }
    }

    #[expect(clippy::too_many_lines, reason = "fixture data")]
    #[test]
    fn build_resolves_a_name_through_a_sibling_inner_class_base() {
        use DeclarationKind::{Class, Const, Var};
        use Mechanism::{ClassRef, Extends};
        let mut base = script("base.gd", None, vec![reference(Extends, class("Node"))]);
        base.declarations.extend([
            declared(Class, "BaseInner"),
            declared_in("BaseInner", Var, "bi"),
        ]);
        let refs = [
            // Written before `A`, which sits at the same level.
            ("B", Extends, class("A")),
            ("B", ClassRef, value("a_v")),
            ("B", ClassRef, value("missing_x")),
            // `A` at file level, `B` inside `Outer`.
            ("Outer.B", Extends, class("A")),
            ("Outer.B", ClassRef, value("a_v")),
            // Both inside `Outer`.
            ("Outer.C", Extends, class("A2")),
            ("Outer.C", ClassRef, value("a2_v")),
            // Declared by the file's parent script.
            ("D", Extends, class("BaseInner")),
            ("D", ClassRef, value("bi")),
            ("D", ClassRef, value("missing_y")),
            // `Deep` doesn't inherit `A`'s members.
            ("E", Extends, class("A.Deep")),
            ("E", ClassRef, value("deep_v")),
            ("E", ClassRef, value("a_v")),
            // A class with no member and no `extends` is a bare RefCounted.
            ("F", Extends, class("Bare")),
            ("F", ClassRef, value("reference")),
            ("F", ClassRef, value("position")),
            // A chain of siblings.
            ("H", Extends, class("B")),
            ("H", ClassRef, value("a_v")),
            // A constant may hold a script gdarch can't read.
            ("G", Extends, class("K")),
            ("G", ClassRef, value("anything")),
        ];
        let mut a = script(
            "a.gd",
            None,
            vec![reference(Extends, Target::Path("base.gd".to_string()))],
        );
        a.references.extend(
            refs.into_iter()
                .map(|(class, mechanism, target)| inside(class, mechanism, target)),
        );
        a.declarations.extend([
            declared(Class, "A"),
            declared(Class, "B"),
            declared_in("A", Var, "a_v"),
            declared_in("A", Class, "Deep"),
            declared_in("A.Deep", Var, "deep_v"),
            declared(Class, "Outer"),
            declared_in("Outer", Class, "A2"),
            declared_in("Outer.A2", Var, "a2_v"),
            declared(Class, "Bare"),
            declared(Const, "K"),
        ]);
        assert_eq!(
            unresolved(&[a, base]),
            [
                "a.gd a_v",
                "a.gd missing_x",
                "a.gd missing_y",
                "a.gd position"
            ]
        );
    }

    #[test]
    fn build_counts_nothing_for_a_chain_that_loops_through_a_sibling_base() {
        use Mechanism::{ClassRef, Extends};
        let a = script(
            "a.gd",
            None,
            vec![
                reference(Extends, class("Lib.Inner")),
                reference(ClassRef, value("x")),
            ],
        );
        let mut lib = script(
            "lib.gd",
            Some("Lib"),
            vec![
                reference(Extends, Target::Path("a.gd".to_string())),
                inside("Inner", Extends, class("Sib")),
            ],
        );
        lib.declarations
            .push(declared(DeclarationKind::Class, "Inner"));
        assert_eq!(unresolved(&[a, lib]), Vec::<String>::new());
    }

    #[test]
    fn build_warns_on_a_class_name_or_uid_that_an_earlier_file_declares() {
        let user = script(
            "c.gd",
            None,
            vec![reference(
                Mechanism::ClassRef,
                Target::Class("Board".to_string()),
            )],
        );
        let scripts = [
            script("a.gd", Some("Board"), Vec::new()),
            script("b.gd", Some("Board"), Vec::new()),
            user,
        ];
        let scenes = [
            scene("x.tscn", "uid://x", &[]),
            scene("y.tscn", "uid://x", &[]),
        ];
        let files = ["a.gd", "b.gd", "c.gd", "x.tscn", "y.tscn"].map(str::to_string);
        let project = build(
            files.to_vec(),
            &files.into(),
            &scripts,
            &scenes,
            &[],
            &ProjectSettings::default(),
        );
        assert_eq!(project.dependencies[0].to, "a.gd");
        let warnings: Vec<_> = project.warnings.iter().map(ToString::to_string).collect();
        assert_eq!(
            warnings,
            [
                "b.gd declares class_name Board like a.gd, so gdarch resolves Board to a.gd",
                "y.tscn has uid://x like x.tscn, so gdarch resolves uid://x to x.tscn",
            ]
        );
    }

    #[test]
    fn components_finds_each_cycle_and_leaves_the_rest_alone() {
        // 0 <-> 1, 2 -> 3 -> 4 -> 2, 4 -> 5, and 5 alone.
        let successors = vec![vec![1], vec![0], vec![3], vec![4], vec![2, 5], vec![]];
        let mut found: Vec<Vec<usize>> = components(&successors)
            .into_iter()
            .map(|mut c| {
                c.sort_unstable();
                c
            })
            .collect();
        found.sort();
        assert_eq!(found, vec![vec![0, 1], vec![2, 3, 4], vec![5]]);
    }

    #[test]
    fn relative_path_reads_res_and_relative_paths() {
        assert_eq!(
            relative_path("a/b.gd", "res://c/d.gd").as_deref(),
            Some("c/d.gd")
        );
        assert_eq!(relative_path("a/b.gd", "d.gd").as_deref(), Some("a/d.gd"));
        assert_eq!(relative_path("a/b.gd", "../d.gd").as_deref(), Some("d.gd"));
        assert_eq!(relative_path("b.gd", "../d.gd"), None);
    }
}
