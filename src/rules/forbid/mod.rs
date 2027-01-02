//! `[[forbid]]` project rules: calls the files they cover must not make,
//! class names they must not write or give a node, signals they must not
//! emit, scene properties they must not set, fields they must not write, methods
//! and member variables they must not declare, and files they must not load
//! (SPEC.md §6).
use std::collections::BTreeSet;
use std::ops::Range;
use std::sync::OnceLock;

use toml::Spanned;

use class_entry::{ClassEntry, Classes};

use super::call_entry::CallEntry;
use super::entries::{Entries, Entry, entries, parse_name};
use super::{ALL_READ_TYPES, Note, PathMatcher, ReadFiles, Rule};
use crate::config::{Config, Forbid};
use crate::model::{
    Call, DeclarationKind, Error, FileKind, Project, Scene, SceneNode, ScriptFacts, Span,
    Violation, WrittenName, is_tres,
};

mod class_entry;
mod declared_name;
mod loaded_path;
mod scene_property;

/// One project rule, built from its `[[forbid]]` table.
#[derive(Debug)]
pub(super) struct ProjectRule {
    id: String,
    message: String,
    files: ReadFiles,
    matchers: Matchers,
    /// The classes that the config's `extension-classes` lists.
    extension_classes: BTreeSet<String>,
    /// The project's class names, read on first use by a rule with
    /// `class` entries: `review` and `check` get the same project.
    classes: OnceLock<Classes>,
}

/// What a project rule matches, each list in config order and empty when
/// the table leaves it out.
#[derive(Debug)]
struct Matchers {
    calls: Entries<CallEntry>,
    classes: Entries<ClassEntry>,
    emits: Entries<CallEntry>,
    /// Each a glob on the key that its text holds.
    scene_properties: Entries<()>,
    writes: Entries<CallEntry>,
    /// Each a glob on the name of a method, in its text.
    funcs: Entries<()>,
    /// Each a glob on the name of a member variable, in its text.
    vars: Entries<()>,
    loads: Entries<PathMatcher>,
}

/// Builds the project rule of `forbid`. Fails on what [`Config`] can't check
/// alone: the entries and the glob syntax.
pub(super) fn build(config: &Config, forbid: &Forbid) -> Result<ProjectRule, Error> {
    let error = |span: &Range<usize>, message: String| {
        config.error(span, format!("{}: {message}", forbid.id.get_ref()))
    };
    let matchers = matchers(forbid).map_err(|(span, message)| error(&span, message))?;
    let files = ReadFiles::new(forbid.paths.as_ref(), &forbid.exclude, &forbid.id)
        .map_err(|(span, message)| error(&span, message))?;
    Ok(ProjectRule {
        id: forbid.id.get_ref().clone(),
        message: forbid.message.get_ref().clone(),
        files,
        matchers,
        extension_classes: config.extension_classes().clone(),
        classes: OnceLock::new(),
    })
}

/// The matchers of `forbid`. Fails with the span and message of the config
/// error, such as a table that names none.
fn matchers(forbid: &Forbid) -> Result<Matchers, (Range<usize>, String)> {
    let lists = [
        &forbid.call,
        &forbid.class,
        &forbid.emit,
        &forbid.scene_property,
        &forbid.write,
        &forbid.func,
        &forbid.var,
        &forbid.load,
    ];
    if lists.iter().all(|list| list.is_none()) {
        let message = "the table names no matcher, add `call`, `class`, `emit`, \
                       `scene_property`, `write`, `func`, `var` or `load`"
            .to_string();
        return Err((forbid.id.span(), message));
    }
    Ok(Matchers {
        calls: optional_entries("call", forbid.call.as_ref(), CallEntry::parse)?,
        classes: optional_entries("class", forbid.class.as_ref(), ClassEntry::parse)?,
        emits: optional_entries("emit", forbid.emit.as_ref(), CallEntry::parse_emit)?,
        scene_properties: optional_entries(
            "scene_property",
            forbid.scene_property.as_ref(),
            scene_property::parse,
        )?,
        writes: optional_entries("write", forbid.write.as_ref(), CallEntry::parse_write)?,
        funcs: optional_entries("func", forbid.func.as_ref(), parse_name)?,
        vars: optional_entries("var", forbid.var.as_ref(), parse_name)?,
        loads: optional_entries("load", forbid.load.as_ref(), loaded_path::parse)?,
    })
}

/// The entries of the matcher list `field`, as [`entries`] parses them, or
/// none when the table leaves it out.
fn optional_entries<T>(
    field: &str,
    list: Option<&Spanned<Vec<Spanned<String>>>>,
    parse: fn(&str) -> Result<T, String>,
) -> Result<Entries<T>, (Range<usize>, String)> {
    list.map_or_else(
        || Ok(Entries::default()),
        |list| entries(field, list, parse),
    )
}

impl ProjectRule {
    /// Each project file the rule reads.
    fn read_files<'p>(&self, project: &'p Project) -> impl Iterator<Item = &'p String> {
        project.files.iter().filter(|file| self.reads(file))
    }

    /// Whether the rule reads the project file `file`.
    fn reads(&self, file: &str) -> bool {
        self.matchers.reads_type(file) && self.files.contains(file)
    }

    /// The violation at the call, emit or write `call` in `file`, which
    /// `entry` matches: over its span, keyed by it rewritten as an entry
    /// (SPEC.md §6.3).
    fn call_violation(&self, file: &str, call: &Call, entry: &str) -> Violation {
        let message = self.matched_message(entry);
        self.violation_at(file, call.span, message, call.key.clone())
    }

    /// The rule's message followed by the entry `entry` that matched.
    fn matched_message(&self, entry: &str) -> String {
        format!("{} Matches `{entry}`.", self.message)
    }

    /// The violation of the rule at `span` in `file`, keyed by `key` there.
    fn violation_at(&self, file: &str, span: Span, message: String, key: String) -> Violation {
        Violation {
            rule: self.id.clone().into(),
            path: file.to_string(),
            span: Some(span),
            message,
            key: vec![(file.to_string(), key)],
            ..Violation::default()
        }
    }

    /// Adds a violation for each call, emit or write that `of` picks in a script
    /// the rule reads and one of `entries` matches, naming the first in
    /// config order.
    fn check_entries(
        &self,
        project: &Project,
        entries: &Entries<CallEntry>,
        of: fn(&ScriptFacts) -> &[Call],
        out: &mut Vec<Violation>,
    ) {
        for (file, call) in self.read_picked(project, of) {
            let entry = entries.matching(call);
            out.extend(entry.map(|entry| self.call_violation(file, call, entry)));
        }
    }

    /// Adds a violation for each class name a script the rule reads writes,
    /// and each node type a scene it reads writes, that one of `entries`
    /// matches.
    fn check_classes(
        &self,
        project: &Project,
        entries: &Entries<ClassEntry>,
        out: &mut Vec<Violation>,
    ) {
        if entries.parsed.is_empty() {
            return;
        }
        let classes = self.classes(project);
        let names = self.read_picked(project, |script| &script.class_names);
        out.extend(
            names.filter_map(|(file, written)| {
                self.class_violation(file, written, classes, entries)
            }),
        );
        let nodes = self.read_scene_nodes(project);
        out.extend(nodes.filter_map(|(file, node)| self.node_violation(file, node, entries)));
    }

    /// Each node of a scene the rule reads, with the scene's path.
    fn read_scene_nodes<'p>(
        &self,
        project: &'p Project,
    ) -> impl Iterator<Item = (&'p String, &'p SceneNode)> {
        let scenes = self.read_scenes(project);
        scenes.flat_map(|(file, scene)| scene.nodes.iter().map(move |node| (file, node)))
    }

    /// Each scene or resource the rule reads, with its path.
    fn read_scenes<'p>(
        &self,
        project: &'p Project,
    ) -> impl Iterator<Item = (&'p String, &'p Scene)> {
        let files = self.read_files(project);
        files.filter_map(|file| Some((file, project.scenes.get(file)?)))
    }

    /// The violation at `node` in the scene `file`, when one of `entries`
    /// matches the type its header writes: over the header, keyed by the
    /// type (SPEC.md §6.3).
    fn node_violation(
        &self,
        file: &str,
        node: &SceneNode,
        entries: &Entries<ClassEntry>,
    ) -> Option<Violation> {
        let class = node.kind.as_deref()?;
        self.matched_class_violation(file, class, node.span, entries)
    }

    /// The violation at the class `written` names in `file`, when one of
    /// `entries` matches it: over the class name, keyed by it (SPEC.md §6.3).
    fn class_violation(
        &self,
        file: &str,
        written: &WrittenName,
        classes: &Classes,
        entries: &Entries<ClassEntry>,
    ) -> Option<Violation> {
        let (class, span) = classes.class_in(file, written)?;
        self.matched_class_violation(file, class, span, entries)
    }

    /// The violation at `span` in `file`, keyed by `class`, when one of
    /// `entries` matches `class`, naming the first in config order.
    fn matched_class_violation(
        &self,
        file: &str,
        class: &str,
        span: Span,
        entries: &Entries<ClassEntry>,
    ) -> Option<Violation> {
        let entry = entries.first_matching(|matcher| matcher.matches(class))?;
        let message = self.matched_message(&entry.text);
        Some(self.violation_at(file, span, message, class.to_string()))
    }

    /// The class names of `project`, read once per rule.
    fn classes(&self, project: &Project) -> &Classes {
        self.classes
            .get_or_init(|| Classes::of(project, &self.extension_classes))
    }

    /// The config warnings at the `class` entries `entries` (SPEC.md §6.2).
    /// Reads the project's classes only when there is an entry.
    fn class_notes(&self, project: &Project, entries: &Entries<ClassEntry>) -> Vec<Note> {
        if entries.parsed.is_empty() {
            return Vec::new();
        }
        let known = self.classes(project);
        let notes = entries.parsed.iter();
        let notes =
            notes.filter_map(|entry| Some((entry, self.class_message(project, known, entry)?)));
        notes
            .map(|(entry, message)| Note::at(entry.span.clone(), message))
            .collect()
    }

    /// The config warning message for the `class` entry `entry` when it names
    /// an autoload, names no class code can write, or matches none with `*`
    /// (SPEC.md §6.2). `None` when it names or matches a class, or a node type
    /// of a scene the rule reads.
    fn class_message(
        &self,
        project: &Project,
        known: &Classes,
        entry: &Entry<ClassEntry>,
    ) -> Option<String> {
        let text = &entry.text;
        if project
            .autoloads
            .iter()
            .any(|autoload| autoload.name == *text)
        {
            return Some(format!(
                "`class` entry `{text}` names an autoload, which is no class: \
                 forbid its use with `forbidden-use`"
            ));
        }
        if known.any_matches(&entry.matcher) || self.reads_node_type(project, &entry.matcher) {
            return None;
        }
        let verb = if entry.matcher.is_glob() {
            "matches"
        } else {
            "names"
        };
        let godot = project.godot;
        Some(format!(
            "`class` entry `{text}` {verb} no class of Godot {godot}, `extension-classes` or the \
             project, no enum of the project and no node type of a scene the rule reads, \
             so it flags nothing"
        ))
    }

    /// Whether `entry` matches the type of a node in a scene the rule reads,
    /// such as an extension's class that `extension-classes` doesn't list.
    fn reads_node_type(&self, project: &Project, entry: &ClassEntry) -> bool {
        let nodes = self.read_scene_nodes(project);
        let mut types = nodes.filter_map(|(_, node)| node.kind.as_deref());
        types.any(|class| entry.matches(class))
    }

    /// Each fact that `of` picks in a script the rule reads, with the
    /// script's path.
    fn read_picked<'p, T: 'p>(
        &self,
        project: &'p Project,
        of: fn(&ScriptFacts) -> &[T],
    ) -> impl Iterator<Item = (&'p String, &'p T)> {
        let scripts = self.read_files(project);
        let scripts = scripts.filter_map(|file| Some((file, project.scripts.get(file)?)));
        scripts.flat_map(move |(file, script)| of(script).iter().map(move |fact| (file, fact)))
    }

    /// A config warning at each repeated matcher entry, at each `class`
    /// entry that flags nothing, and at each `load` entry that matches no
    /// file on disk.
    fn matcher_notes(&self, project: &Project) -> Vec<Note> {
        let Matchers {
            calls,
            classes,
            emits,
            scene_properties,
            writes,
            funcs,
            vars,
            loads,
        } = &self.matchers;
        let duplicates = calls
            .duplicates
            .iter()
            .chain(&classes.duplicates)
            .chain(&emits.duplicates)
            .chain(&scene_properties.duplicates)
            .chain(&writes.duplicates)
            .chain(&funcs.duplicates)
            .chain(&vars.duplicates)
            .chain(&loads.duplicates);
        let duplicates = duplicates.map(|(span, message)| Note::at(span.clone(), message.clone()));
        duplicates
            .chain(self.class_notes(project, classes))
            .chain(loaded_path::load_notes(project, loads))
            .collect()
    }
}

impl Matchers {
    /// Whether the rule reads the project file `file` by its type: `call`,
    /// `emit`, `write`, `func` and `var` read `.gd` files, `class` reads
    /// `.gd` and `.tscn` files, `scene_property` reads `.tscn` and `.tres`
    /// files, and `load` reads all three (SPEC.md §6.1).
    fn reads_type(&self, file: &str) -> bool {
        match FileKind::of(file) {
            Some(FileKind::Script) => self.reads_scripts(),
            // A `.tres` file holds no node.
            Some(FileKind::Scene) if is_tres(file) => self.reads_resources(),
            Some(FileKind::Scene) => self.reads_resources() || self.reads_classes(),
            _ => false,
        }
    }

    /// Whether the rule reads `.gd` files.
    const fn reads_scripts(&self) -> bool {
        self.reads_classes()
            || self.reads_loads()
            || !(self.calls.parsed.is_empty()
                && self.emits.parsed.is_empty()
                && self.writes.parsed.is_empty()
                && self.funcs.parsed.is_empty()
                && self.vars.parsed.is_empty())
    }

    /// Whether the rule reads class names, in `.gd` and `.tscn` files.
    const fn reads_classes(&self) -> bool {
        !self.classes.parsed.is_empty()
    }

    /// Whether the rule reads loads, in files of every type.
    const fn reads_loads(&self) -> bool {
        !self.loads.parsed.is_empty()
    }

    /// Whether the rule reads properties or loads, in `.tscn` and `.tres`
    /// files.
    const fn reads_resources(&self) -> bool {
        self.reads_loads() || !self.scene_properties.parsed.is_empty()
    }

    /// The file types the rule reads, as a config error names them.
    const fn read_types(&self) -> &'static str {
        match (self.reads_scripts(), self.reads_resources()) {
            (true, true) => ALL_READ_TYPES,
            (false, true) => "`.tscn` or `.tres`",
            _ if self.reads_classes() => "`.gd` or `.tscn`",
            _ => "`.gd`",
        }
    }
}

impl Rule for ProjectRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let Matchers {
            calls,
            classes,
            emits,
            scene_properties,
            writes,
            funcs,
            vars,
            loads,
        } = &self.matchers;
        self.check_entries(project, calls, |script| &script.calls, out);
        self.check_classes(project, classes, out);
        self.check_entries(project, emits, |script| &script.emits, out);
        self.check_scene_properties(project, scene_properties, out);
        self.check_entries(project, writes, |script| &script.writes, out);
        self.check_declarations(project, funcs, DeclarationKind::is_method, out);
        self.check_declarations(project, vars, DeclarationKind::is_unexported_var, out);
        self.check_loads(project, loads, out);
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        let types = self.matchers.read_types();
        let unused = self
            .files
            .review(project, types, |file| self.matchers.reads_type(file))?;
        let mut notes = self.matcher_notes(project);
        notes.extend(unused);
        Ok(notes)
    }
}
