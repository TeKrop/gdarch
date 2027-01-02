//! The grammar of a `load` entry of `[[forbid]]`, and how it flags the files
//! that scripts and scenes load (SPEC.md §6.2, §6.3).
use super::ProjectRule;
use crate::config::path_problem;
use crate::model::{Load, Project, Violation};
use crate::rules::entries::{Entries, Entry};
use crate::rules::{Note, PathMatcher};

/// The matcher of the `load` entry `text`: a glob relative to the project
/// root, in the syntax of `paths` (SPEC.md §6.2).
pub(super) fn parse(text: &str) -> Result<PathMatcher, String> {
    if text.starts_with("uid://") {
        return Err(
            "is a uid:// path, write the file's path relative to the project root".to_string(),
        );
    }
    if let Some(problem) = path_problem(text) {
        return Err(problem.to_string());
    }
    PathMatcher::new(text).map_err(|error| format!("is no valid glob: {error}"))
}

impl ProjectRule {
    /// Adds a violation for each load in a file the rule reads of a path that
    /// one of `entries` matches.
    pub(super) fn check_loads(
        &self,
        project: &Project,
        entries: &Entries<PathMatcher>,
        out: &mut Vec<Violation>,
    ) {
        if entries.parsed.is_empty() {
            return;
        }
        let files = self.read_files(project);
        let files = files.filter_map(|file| Some((file, project.loads.get(file)?)));
        let loads = files.flat_map(|(file, loads)| loads.iter().map(move |load| (file, load)));
        out.extend(loads.filter_map(|(file, load)| self.load_violation(file, load, entries)));
    }

    /// The violation at `load` in `file`, when one of `entries` matches its
    /// path, naming the path and the first such entry in config order: over
    /// the load's span, keyed by the path (SPEC.md §6.3).
    fn load_violation(
        &self,
        file: &str,
        load: &Load,
        entries: &Entries<PathMatcher>,
    ) -> Option<Violation> {
        let path = &load.path;
        let mut parsed = entries.parsed.iter();
        let entry = parsed.find(|entry| entry.matcher.matches(path))?;
        let message = format!("{} Loads `{path}`. Matches `{}`.", self.message, entry.text);
        Some(self.violation_at(file, load.span, message, path.clone()))
    }
}

/// The config warning at each of `entries` that matches no file on disk,
/// project file or not (SPEC.md §6.2).
pub(super) fn load_notes(
    project: &Project,
    entries: &Entries<PathMatcher>,
) -> impl Iterator<Item = Note> {
    let unused = entries.parsed.iter().filter(|entry| {
        let mut files = project.disk_files.iter();
        !files.any(|file| entry.matcher.matches(file))
    });
    unused.map(unused_note)
}

/// The config warning at `entry`, which matches no file on disk.
fn unused_note(entry: &Entry<PathMatcher>) -> Note {
    let message = format!("`load` entry `{}` matches no file on disk", entry.text);
    Note::at(entry.span.clone(), message)
}
