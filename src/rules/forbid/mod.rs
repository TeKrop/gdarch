//! `[[forbid]]` project rules: calls the files they cover must not make,
//! class names they must not write, signals they must not emit, scene
//! properties they must not set, or a regex each of their lines must not
//! match (SPEC.md §6).
use std::ops::Range;
use std::sync::OnceLock;

use toml::Spanned;

use call_entry::CallEntry;
use class_entry::{ClassEntry, Classes};
use entries::{Entries, Entry, entries};
use pattern::{Flagged, Pattern};
pub(crate) use pattern::{Vars, variables};

use super::{ALL_READ_TYPES, ExcludeEntries, Glob, Note, Rule, unread_reason};
use crate::config::{Config, Forbid};
use crate::model::{
    Call, Error, FileKind, LineViews, Project, Scan, Script, Span, Violation, WrittenName,
    is_external,
};

mod call_entry;
mod class_entry;
mod entries;
mod pattern;
mod scene_property;

/// Masks a `GDScript` source the way extraction does, for the examples.
pub(crate) type Mask = fn(&str) -> LineViews;

/// One project rule, built from its `[[forbid]]` table.
#[derive(Debug)]
pub(super) struct ProjectRule {
    id: String,
    message: String,
    /// `None` reads every project file.
    paths: Option<Vec<Glob>>,
    exclude: ExcludeEntries,
    model: Model,
    /// The project's class names, read on first use by a rule with
    /// `class` entries: `review` and `check` get the same project.
    classes: OnceLock<Classes>,
}

/// What a project rule matches: one table uses one model.
#[derive(Debug)]
enum Model {
    /// `pattern`, against each line of the files.
    Pattern(Pattern),
    /// The matchers, against the facts of the files they read.
    Matchers {
        /// The `call` entries, in config order. Empty when left out.
        calls: Entries<CallEntry>,
        /// The `class` entries, in config order. Empty when left out.
        classes: Entries<ClassEntry>,
        /// The `emit` entries, in config order. Empty when left out.
        emits: Entries<CallEntry>,
        /// The `scene_property` entries, in config order, each a glob on the
        /// key that its text holds. Empty when left out.
        scene_properties: Entries<()>,
    },
}

/// Builds the project rule of `forbid`, with `vars` in its pattern, after its
/// examples pass. Fails on what [`Config`] can't check alone: the entries,
/// the pattern, the examples and the glob syntax.
pub(super) fn build(
    config: &Config,
    forbid: &Forbid,
    vars: &Vars,
    mask: Mask,
) -> Result<ProjectRule, Error> {
    let error = |span: &Range<usize>, message: String| {
        config.error(span, format!("{}: {message}", forbid.id.get_ref()))
    };
    let model = model(forbid, vars, mask).map_err(|(span, message)| error(&span, message))?;
    let paths = forbid.paths.as_ref().map(|paths| {
        let globs = paths.get_ref().iter();
        globs.map(|glob| Glob::new(glob).map_err(|message| error(&glob.span(), message)))
    });
    let paths = paths.map(Iterator::collect).transpose()?;
    let exclude = ExcludeEntries::new(&forbid.exclude, &forbid.id)
        .map_err(|(span, message)| error(&span.span(), message))?;
    Ok(ProjectRule {
        id: forbid.id.get_ref().clone(),
        message: forbid.message.get_ref().clone(),
        paths,
        exclude,
        model,
        classes: OnceLock::new(),
    })
}

/// The model of `forbid`: its matchers, or its `pattern` with `vars` in it
/// once its examples pass. Fails with the span and message of the config
/// error, such as a table that names neither.
fn model(forbid: &Forbid, vars: &Vars, mask: Mask) -> Result<Model, (Range<usize>, String)> {
    let matchers = [
        &forbid.call,
        &forbid.class,
        &forbid.emit,
        &forbid.scene_property,
    ];
    if matchers.iter().all(|list| list.is_none()) {
        let Some(pattern) = &forbid.pattern else {
            let message = "the table names no matcher, add `call`, `class`, `emit`, \
                           `scene_property` or `pattern`"
                .to_string();
            return Err((forbid.id.span(), message));
        };
        return Pattern::build(forbid, pattern, vars, mask).map(Model::Pattern);
    }
    Ok(Model::Matchers {
        calls: optional_entries("call", forbid.call.as_ref(), CallEntry::parse)?,
        classes: optional_entries("class", forbid.class.as_ref(), ClassEntry::parse)?,
        emits: optional_entries("emit", forbid.emit.as_ref(), CallEntry::parse_emit)?,
        scene_properties: optional_entries(
            "scene_property",
            forbid.scene_property.as_ref(),
            scene_property::parse,
        )?,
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
    /// Each project file the rule reads, with its text in the mode `scan`.
    fn texts<'p>(
        &self,
        project: &'p Project,
        scan: Scan,
    ) -> impl Iterator<Item = (&'p String, &'p str)> {
        let read = self.read_files(project);
        read.filter_map(move |file| Some((file, text(project, file, scan)?)))
    }

    /// Each project file the rule reads.
    fn read_files<'p>(&self, project: &'p Project) -> impl Iterator<Item = &'p String> {
        project.files.iter().filter(|file| self.reads(file))
    }

    /// The first line of a file the rule reads that `pattern` fails on, as
    /// a config error message.
    fn first_runtime_error(&self, project: &Project, pattern: &Pattern) -> Option<String> {
        let mut texts = self.texts(project, pattern.scan);
        texts.find_map(|(file, text)| {
            let failed = pattern.matches(text).find_map(Result::err);
            failed.map(|failed| failed.message("`pattern`", file))
        })
    }

    /// Whether the project file `file` is one of `paths`, isn't external and
    /// has a type the rule reads, before `exclude` applies.
    fn covers(&self, file: &str) -> bool {
        let in_paths = self
            .paths
            .as_ref()
            .is_none_or(|paths| paths.iter().any(|glob| glob.matches(file)));
        in_paths && !is_external(file) && self.model.reads_type(file)
    }

    /// Whether the rule reads the project file `file`.
    fn reads(&self, file: &str) -> bool {
        self.covers(file) && !self.exclude.removes(file)
    }

    /// The violation at `call` in `file`, which `entry` matches: over the
    /// whole call, keyed by the call rewritten as an entry (SPEC.md §6.3).
    fn call_violation(&self, file: &str, call: &Call, entry: &str) -> Violation {
        let message = self.matched_message(entry);
        self.violation_at(file, call.span, message, call.key.clone())
    }

    /// The rule's message followed by the entry `entry` that matched.
    fn matched_message(&self, entry: &str) -> String {
        format!("{} Matches `{entry}`.", self.message)
    }

    /// The violation at `flagged` in `file`: over the first match, by
    /// characters, keyed by the matched text.
    fn violation(&self, file: &str, flagged: &Flagged<'_>) -> Violation {
        let before = &flagged.line[..flagged.found.start()];
        let column = before.chars().count() + 1;
        let span = Span {
            line: flagged.index + 1,
            column,
            end_line: flagged.index + 1,
            end_column: column + flagged.found.as_str().chars().count(),
        };
        let key = flagged.found.as_str().to_string();
        self.violation_at(file, span, self.message.clone(), key)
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

    /// Adds a violation for each line of a file the rule reads that `pattern` flags.
    fn check_pattern(&self, project: &Project, pattern: &Pattern, out: &mut Vec<Violation>) {
        for (file, text) in self.texts(project, pattern.scan) {
            // `review` already turned a line the pattern fails on into a config error.
            let flagged = pattern.matches(text).filter_map(Result::ok);
            out.extend(flagged.map(|flagged| self.violation(file, &flagged)));
        }
    }

    /// Adds a violation for each call or emit that `of` picks in a script
    /// the rule reads and one of `entries` matches, naming the first in
    /// config order.
    fn check_entries(
        &self,
        project: &Project,
        entries: &Entries<CallEntry>,
        of: fn(&Script) -> &[Call],
        out: &mut Vec<Violation>,
    ) {
        for (file, call) in self.read_picked(project, of) {
            let entry = entries
                .parsed
                .iter()
                .find(|entry| entry.matcher.matches(call));
            out.extend(entry.map(|entry| self.call_violation(file, call, &entry.text)));
        }
    }

    /// Adds a violation for each class name a script the rule reads writes
    /// that one of `entries` matches, naming the first in config order:
    /// over the class name, keyed by it (SPEC.md §6.3).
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
    }

    /// The violation at the class `written` names in `file`, when one of
    /// `entries` matches it, naming the first in config order: over the
    /// class name, keyed by it (SPEC.md §6.3).
    fn class_violation(
        &self,
        file: &str,
        written: &WrittenName,
        classes: &Classes,
        entries: &Entries<ClassEntry>,
    ) -> Option<Violation> {
        let (class, span) = classes.class_in(file, written)?;
        let mut parsed = entries.parsed.iter();
        let entry = parsed.find(|entry| entry.matcher.matches(class))?;
        let message = self.matched_message(&entry.text);
        Some(self.violation_at(file, span, message, class.to_string()))
    }

    /// The class names of `project`, read once per rule.
    fn classes(&self, project: &Project) -> &Classes {
        self.classes.get_or_init(|| Classes::of(project))
    }

    /// The config warnings at the `class` entries `entries` (SPEC.md §6.2).
    /// Reads the project's classes only when there is an entry.
    fn class_notes(&self, project: &Project, entries: &Entries<ClassEntry>) -> Vec<Note> {
        if entries.parsed.is_empty() {
            return Vec::new();
        }
        let known = self.classes(project);
        let notes = entries.parsed.iter();
        let notes = notes.filter_map(|entry| Some((entry, class_message(project, known, entry)?)));
        notes
            .map(|(entry, message)| Note::at(entry.span.clone(), message))
            .collect()
    }

    /// Each fact that `of` picks in a script the rule reads, with the
    /// script's path.
    fn read_picked<'p, T: 'p>(
        &self,
        project: &'p Project,
        of: fn(&Script) -> &[T],
    ) -> impl Iterator<Item = (&'p String, &'p T)> {
        let scripts = self.read_files(project);
        let scripts = scripts.filter_map(|file| Some((file, project.scripts.get(file)?)));
        scripts.flat_map(move |(file, script)| of(script).iter().map(move |fact| (file, fact)))
    }

    /// The notes of the rule's model: a config warning at each repeated
    /// matcher entry, or a config error at the first line of a file the
    /// rule reads that its pattern fails on.
    fn model_notes(&self, project: &Project) -> Result<Vec<Note>, Note> {
        match &self.model {
            // shortcut: this scans every file once more than `check` does. Keep the
            // violations found here if project rules show up in profiles.
            Model::Pattern(pattern) => match self.first_runtime_error(project, pattern) {
                Some(message) => Err(Note::at_entry(message)),
                None => Ok(Vec::new()),
            },
            Model::Matchers {
                calls,
                classes,
                emits,
                scene_properties,
            } => {
                let duplicates = calls
                    .duplicates
                    .iter()
                    .chain(&classes.duplicates)
                    .chain(&emits.duplicates)
                    .chain(&scene_properties.duplicates);
                let duplicates =
                    duplicates.map(|(span, message)| Note::at(span.clone(), message.clone()));
                Ok(duplicates
                    .chain(self.class_notes(project, classes))
                    .collect())
            }
        }
    }

    /// A config error at the first `paths` entry that matches no file of a
    /// type the matchers read, for the matchers only: the pattern reads
    /// every type (SPEC.md §6.4).
    fn unread_type_error(&self, project: &Project) -> Option<Note> {
        if matches!(self.model, Model::Pattern(_)) {
            return None;
        }
        let mut paths = self.paths.iter().flatten();
        let glob = paths.find(|glob| !self.reads_a_type_of(glob, project))?;
        let text = &glob.text;
        let types = self.model.read_types();
        let message = format!(
            "`paths` entry `{text}` matches no {types} file, and the rule's matchers read no other type"
        );
        Some(glob.note(message))
    }

    /// Whether `glob` matches a project file of a type the rule reads.
    fn reads_a_type_of(&self, glob: &Glob, project: &Project) -> bool {
        glob.files(&project.files)
            .any(|file| self.model.reads_type(file))
    }
}

impl Model {
    /// Whether the rule reads the project file `file` by its type: `call`,
    /// `class` and `emit` read `.gd` files, `scene_property` reads `.tscn`
    /// and `.tres` files (SPEC.md §6.1).
    fn reads_type(&self, file: &str) -> bool {
        match FileKind::of(file) {
            Some(FileKind::Script) => self.reads_scripts(),
            Some(FileKind::Scene) => self.reads_scenes(),
            _ => matches!(self, Self::Pattern(_)),
        }
    }

    /// Whether the rule reads `.gd` files.
    const fn reads_scripts(&self) -> bool {
        match self {
            Self::Pattern(_) => true,
            Self::Matchers {
                calls,
                classes,
                emits,
                ..
            } => !(calls.parsed.is_empty() && classes.parsed.is_empty() && emits.parsed.is_empty()),
        }
    }

    /// Whether the rule reads `.tscn` and `.tres` files.
    const fn reads_scenes(&self) -> bool {
        match self {
            Self::Pattern(_) => true,
            Self::Matchers {
                scene_properties, ..
            } => !scene_properties.parsed.is_empty(),
        }
    }

    /// The file types the rule reads, as a config error names them.
    const fn read_types(&self) -> &'static str {
        match (self.reads_scripts(), self.reads_scenes()) {
            (true, true) => ALL_READ_TYPES,
            (false, true) => "`.tscn` or `.tres`",
            _ => "`.gd`",
        }
    }
}

impl Rule for ProjectRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        match &self.model {
            Model::Pattern(pattern) => self.check_pattern(project, pattern, out),
            Model::Matchers {
                calls,
                classes,
                emits,
                scene_properties,
            } => {
                self.check_entries(project, calls, |script| &script.calls, out);
                self.check_classes(project, classes, out);
                self.check_entries(project, emits, |script| &script.emits, out);
                self.check_scene_properties(project, scene_properties, out);
            }
        }
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        let mut paths = self.paths.iter().flatten();
        if let Some(glob) = paths.find(|glob| glob.matches_no_file(project)) {
            let text = &glob.text;
            let reason = unread_reason(project, self.model.read_types(), |file| glob.matches(file));
            return Err(glob.note(format!("`paths` entry `{text}` {reason}")));
        }
        if let Some(note) = self.unread_type_error(project) {
            return Err(note);
        }
        let mut notes = self.model_notes(project)?;
        let covered = project.files.iter().filter(|file| self.covers(file));
        notes.extend(self.exclude.unused(covered));
        Ok(notes)
    }
}

/// The config warning message for the `class` entry `entry` when it names
/// an autoload, names no class code can write, or matches none with `*`
/// (SPEC.md §6.2). `None` when it names or matches a class.
fn class_message(project: &Project, known: &Classes, entry: &Entry<ClassEntry>) -> Option<String> {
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
    if known.any_matches(&entry.matcher) {
        return None;
    }
    let verb = if entry.matcher.is_glob() {
        "matches"
    } else {
        "names"
    };
    let godot = project.godot;
    Some(format!(
        "`class` entry `{text}` {verb} no class of Godot {godot} and no `class_name`, \
         inner class or enum of the project, so it flags nothing"
    ))
}

/// The text of the project file `file` in the mode `scan`. Scenes and
/// resources are always raw.
fn text<'p>(project: &'p Project, file: &str, scan: Scan) -> Option<&'p str> {
    let script = project.scripts.get(file);
    let script = script.map(|script| script.lines.get(scan));
    script.or_else(|| project.scenes.get(file).map(|scene| scene.text.as_str()))
}
