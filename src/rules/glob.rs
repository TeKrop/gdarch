//! The glob types of rule settings that list project folders and files.
use std::collections::BTreeSet;
use std::ops::Range;

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Deserializer};
use toml::Spanned;

use super::Note;
use crate::config::res_path_error;
use crate::model::{FileKind, Project, is_external};

/// One glob of a rule setting, in the gitignore syntax of the top-level
/// `exclude` but always anchored at the project root, as written and as a
/// matcher. `ui` matches the root's `ui` folder, never `app/ui`.
#[derive(Debug)]
pub(crate) struct Glob {
    /// The glob as the config writes it.
    pub(crate) text: String,
    /// Where the config writes it, for the warnings and errors about it.
    pub(crate) span: Range<usize>,
    matcher: PathMatcher,
}

/// The matcher of one glob anchored at the project root, where a folder
/// stands for every file below it.
#[derive(Debug)]
pub(super) struct PathMatcher(Gitignore);

impl PathMatcher {
    /// The matcher of the glob `text`, or why it isn't one.
    pub(super) fn new(text: &str) -> Result<Self, String> {
        let mut builder = GitignoreBuilder::new("");
        builder
            .add_line(None, &anchored(text))
            .map_err(|error| error.to_string())?;
        let matcher = builder.build().map_err(|error| error.to_string())?;
        Ok(Self(matcher))
    }

    /// The deepest of `file` and its folders that the glob matches.
    fn matched_prefix<'p>(&self, file: &'p str) -> Option<&'p str> {
        let folders = file.rmatch_indices('/').map(|(slash, _)| &file[..slash]);
        let mut prefixes =
            std::iter::once((file, false)).chain(folders.map(|folder| (folder, true)));
        prefixes
            .find(|&(prefix, is_dir)| self.0.matched(prefix, is_dir).is_ignore())
            .map(|(prefix, _)| prefix)
    }

    /// Whether the glob matches `file` or a folder holding it.
    pub(super) fn matches(&self, file: &str) -> bool {
        self.matched_prefix(file).is_some()
    }
}

impl<'de> Deserialize<'de> for Glob {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(&Spanned::<String>::deserialize(deserializer)?).map_err(serde::de::Error::custom)
    }
}

/// `glob` anchored at the project root. Gitignore anchors a pattern with a
/// `/` before its last character already, and lets any other match at any depth.
fn anchored(glob: &str) -> String {
    if glob.starts_with('/') || glob.trim_end_matches('/').contains('/') {
        glob.to_string()
    } else {
        format!("/{glob}")
    }
}

impl Glob {
    /// The glob the config writes as `entry`, or why it isn't one.
    pub(crate) fn new(entry: &Spanned<String>) -> Result<Self, String> {
        let text = entry.get_ref();
        if let Some(message) = res_path_error(text) {
            return Err(message);
        }
        Ok(Self {
            text: text.clone(),
            span: entry.span(),
            matcher: PathMatcher::new(text)?,
        })
    }

    /// The note `message` at the glob in the config.
    pub(crate) fn note(&self, message: String) -> Note {
        Note::at(self.span.clone(), message)
    }

    /// The deepest of the project file `file` and its folders that the glob
    /// matches: `app/ui` for `app/ui/hud.gd` and the glob `app/ui`.
    pub(crate) fn matched_prefix<'p>(&self, file: &'p str) -> Option<&'p str> {
        self.matcher.matched_prefix(file)
    }

    /// Whether the glob matches the project file `file` or a folder holding it.
    pub(crate) fn matches(&self, file: &str) -> bool {
        self.matched_prefix(file).is_some()
    }

    /// The project files in `files` the glob matches, in order.
    pub(crate) fn files<'p>(&self, files: &'p [String]) -> impl Iterator<Item = &'p str> {
        let files = files.iter().map(String::as_str);
        files.filter(|file| self.matches(file))
    }

    /// Whether the glob matches no file of `project`, a config error in
    /// every rule setting that lists globs.
    pub(crate) fn matches_no_file(&self, project: &Project) -> bool {
        self.files(&project.files).next().is_none()
    }
}

/// The file types a `pattern` rule and `[[companion]]` read, as a config
/// error names them.
pub(crate) const ALL_READ_TYPES: &str = "`.gd`, `.tscn` or `.tres`";

/// Why a project rule's glob, which matches no project file, reads nothing,
/// given whether it matches a file on disk. Project rules read only project
/// files, and never flag an external file (SPEC.md §6.4). A removed script or
/// scene wins over an external file, since the user can bring it back.
/// `read_types` names the file types the rule reads, such as "`.gd`".
pub(crate) fn unread_reason(
    project: &Project,
    read_types: &str,
    matches: impl Fn(&str) -> bool,
) -> String {
    let on_disk: Vec<&String> = project
        .disk_files
        .iter()
        .filter(|file| matches(file))
        .collect();
    let is_project_file = |file: &&String| project.files.binary_search(file).is_ok();
    let is_read_type =
        |file: &&String| matches!(FileKind::of(file), Some(FileKind::Script | FileKind::Scene));
    let mut removed = on_disk.iter().filter(|file| !is_project_file(file));
    if on_disk.is_empty() {
        "matches no project file".to_owned()
    } else if removed.any(is_read_type) {
        "matches files the top-level `exclude` or a `.gdignore` removes, and no project file"
            .to_owned()
    } else if on_disk.iter().any(is_project_file) {
        // Only `[[companion]]` gets here: a `[[forbid]]` glob that matches an
        // external file matches a project file.
        "matches only files under `addons/`, which gdarch never flags".to_owned()
    } else {
        format!("matches no {read_types} file")
    }
}

/// The globs of an `exempt` setting as one matcher rooted at the project root,
/// in the gitignore syntax of the top-level `exclude`. A directory stands for
/// every file below it, and a glob with no `/` matches at any depth.
#[derive(Debug)]
pub(crate) struct Exempt(Gitignore);

impl Default for Exempt {
    fn default() -> Self {
        Self(Gitignore::empty())
    }
}

impl<'de> Deserialize<'de> for Exempt {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let globs = Vec::<String>::deserialize(deserializer)?;
        exempt_matcher(&globs).map(Self)
    }
}

impl Exempt {
    /// Whether the setting lists no glob.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Whether `path` or a folder holding it matches a glob.
    pub(crate) fn matches(&self, path: &str) -> bool {
        self.0.matched_path_or_any_parents(path, false).is_ignore()
    }
}

/// The `exempt` globs as one matcher rooted at the project root, or why one of
/// them isn't a glob, as the deserializer's error `E`.
fn exempt_matcher<E: serde::de::Error>(globs: &[String]) -> Result<Gitignore, E> {
    let mut builder = GitignoreBuilder::new("");
    for glob in globs {
        if let Some(message) = res_path_error(glob) {
            return Err(E::custom(message));
        }
        builder.add_line(None, glob).map_err(E::custom)?;
    }
    builder.build().map_err(E::custom)
}

/// The project `files` that `glob`, an entry of the setting `setting`, matches,
/// or the config error when it matches none or a file that is no script.
fn script_files<'p>(
    setting: &str,
    glob: &Glob,
    files: &'p [String],
) -> Result<Vec<&'p str>, String> {
    let files: Vec<&str> = glob.files(files).collect();
    if let Some(file) = files
        .iter()
        .find(|file| FileKind::of(file) != Some(FileKind::Script))
    {
        return Err(format!(
            "{setting} `{}` matches `{file}`, which is no script",
            glob.text
        ));
    }
    if files.is_empty() {
        return Err(format!("{setting} `{}` matches no project file", glob.text));
    }
    Ok(files)
}

/// Every file of `files` that the entries `globs` of `setting` match, or the
/// index of the first wrong entry and its config error.
pub(crate) fn all_script_files<'p>(
    setting: &str,
    globs: &[Glob],
    files: &'p [String],
) -> Result<BTreeSet<&'p str>, (usize, String)> {
    let mut matched = BTreeSet::new();
    for (index, glob) in globs.iter().enumerate() {
        matched.extend(script_files(setting, glob, files).map_err(|message| (index, message))?);
    }
    Ok(matched)
}

/// The files a `[[forbid]]` or `[[require]]` rule reads: its `paths` without
/// its `exclude` (SPEC.md §6.4).
#[derive(Debug)]
pub(super) struct ReadFiles {
    /// `None` reads every project file.
    paths: Option<Vec<Glob>>,
    exclude: ExcludeEntries,
}

impl ReadFiles {
    /// The files that `paths` and `exclude`, fields of the project rule whose
    /// ID is `id`, name, or the span and message of the config error.
    pub(super) fn new(
        paths: Option<&Spanned<Vec<Spanned<String>>>>,
        exclude: &[Spanned<String>],
        id: &Spanned<String>,
    ) -> Result<Self, (Range<usize>, String)> {
        let paths = paths.map(|paths| {
            let globs = paths.get_ref().iter();
            globs.map(|glob| Glob::new(glob).map_err(|message| (glob.span(), message)))
        });
        Ok(Self {
            paths: paths.map(Iterator::collect).transpose()?,
            exclude: ExcludeEntries::new(exclude, id)
                .map_err(|(entry, message)| (entry.span(), message))?,
        })
    }

    /// Whether the project file `file` is one of `paths` and isn't external,
    /// before `exclude` applies.
    fn covers(&self, file: &str) -> bool {
        let in_paths = self
            .paths
            .as_ref()
            .is_none_or(|paths| paths.iter().any(|glob| glob.matches(file)));
        in_paths && !is_external(file)
    }

    /// Whether the rule reads the project file `file`, when it reads the
    /// file's type.
    pub(super) fn contains(&self, file: &str) -> bool {
        self.covers(file) && !self.exclude.removes(file)
    }

    /// The config warnings the two fields give on `project`, or the config
    /// error at the first `paths` entry that matches no file of a type the
    /// rule reads, which `reads_type` tells and `read_types` names.
    pub(super) fn review(
        &self,
        project: &Project,
        read_types: &str,
        reads_type: impl Fn(&str) -> bool,
    ) -> Result<Vec<Note>, Note> {
        let paths = || self.paths.iter().flatten();
        if let Some(glob) = paths().find(|glob| glob.matches_no_file(project)) {
            let text = &glob.text;
            let reason = unread_reason(project, read_types, |file| glob.matches(file));
            return Err(glob.note(format!("`paths` entry `{text}` {reason}")));
        }
        let mut unread = paths().filter(|glob| !glob.files(&project.files).any(&reads_type));
        if let Some(glob) = unread.next() {
            let text = &glob.text;
            return Err(glob.note(format!(
                "`paths` entry `{text}` matches no {read_types} file, and the rule's matchers read no other type"
            )));
        }
        let files = project.files.iter();
        let covered = files.filter(|file| self.covers(file) && reads_type(file));
        Ok(self.exclude.unused(covered))
    }
}

/// The `exclude` list of a project rule: gitignore patterns for files it
/// leaves out, as one matcher and as written.
#[derive(Debug)]
pub(super) struct ExcludeEntries {
    matcher: Gitignore,
    /// As written, for the warning on one that removes nothing.
    entries: Vec<Spanned<String>>,
}

impl ExcludeEntries {
    /// The matcher of `entries`, the `exclude` list of the project rule whose
    /// ID is `id`, or the entry that is no gitignore pattern and why. A
    /// failure with no entry to blame falls on `id`.
    pub(super) fn new<'t>(
        entries: &'t [Spanned<String>],
        id: &'t Spanned<String>,
    ) -> Result<Self, (&'t Spanned<String>, String)> {
        let mut builder = GitignoreBuilder::new("");
        for entry in entries {
            builder
                .add_line(None, entry.get_ref())
                .map_err(|source| (entry, source.to_string()))?;
        }
        Ok(Self {
            matcher: builder.build().map_err(|source| (id, source.to_string()))?,
            entries: entries.to_vec(),
        })
    }

    /// Whether an entry removes the project file `file`.
    pub(super) fn removes(&self, file: &str) -> bool {
        self.matcher
            .matched_path_or_any_parents(file, false)
            .is_ignore()
    }

    /// The last entry, as written, that matches `file` or a folder holding
    /// it: a pattern that removes it, or a `!` pattern that keeps it.
    fn entry(&self, file: &str) -> Option<&str> {
        match self.matcher.matched_path_or_any_parents(file, false) {
            Match::Ignore(glob) | Match::Whitelist(glob) => Some(glob.original()),
            Match::None => None,
        }
    }

    /// One config warning per entry that matches none of `files`.
    pub(super) fn unused<'p>(&self, files: impl Iterator<Item = &'p String>) -> Vec<Note> {
        let used: BTreeSet<&str> = files.filter_map(|file| self.entry(file)).collect();
        let unused = self.entries.iter();
        let unused = unused.filter(|entry| !used.contains(entry.get_ref().as_str()));
        unused
            .map(|entry| {
                let message = format!("`exclude` entry `{}` removes no file", entry.get_ref());
                Note::at(entry.span(), message)
            })
            .collect()
    }
}
