//! The glob type of rule settings that list project folders and files.
use std::collections::BTreeSet;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Deserializer};

use crate::config::{Config, res_path_error};
use crate::model::{Error, FileKind, Project};

/// One glob of a rule setting, in the gitignore syntax of the top-level
/// `exclude` but always anchored at the project root, as written and as a
/// matcher. `ui` matches the root's `ui` folder, never `app/ui`.
#[derive(Debug)]
pub(crate) struct Glob {
    /// The glob as the config writes it.
    pub(crate) text: String,
    matcher: Gitignore,
}

impl<'de> Deserialize<'de> for Glob {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Self::new(&String::deserialize(deserializer)?).map_err(serde::de::Error::custom)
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
    /// The glob `text`, or why it isn't one.
    pub(crate) fn new(text: &str) -> Result<Self, String> {
        if let Some(message) = res_path_error(text) {
            return Err(message);
        }
        let mut builder = GitignoreBuilder::new("");
        builder
            .add_line(None, &anchored(text))
            .map_err(|error| error.to_string())?;
        let matcher = builder.build().map_err(|error| error.to_string())?;
        Ok(Self {
            text: text.to_string(),
            matcher,
        })
    }

    /// The deepest of the project file `file` and its folders that the glob
    /// matches: `app/ui` for `app/ui/hud.gd` and the glob `app/ui`.
    pub(crate) fn matched_prefix<'p>(&self, file: &'p str) -> Option<&'p str> {
        let folders = file.rmatch_indices('/').map(|(slash, _)| &file[..slash]);
        let mut prefixes =
            std::iter::once((file, false)).chain(folders.map(|folder| (folder, true)));
        prefixes
            .find(|&(prefix, is_dir)| self.matcher.matched(prefix, is_dir).is_ignore())
            .map(|(prefix, _)| prefix)
    }

    /// Whether the glob matches the project file `file` or a folder holding it.
    pub(crate) fn matches(&self, file: &str) -> bool {
        self.matched_prefix(file).is_some()
    }

    /// The files of `project` the glob matches, in project order.
    pub(crate) fn files<'p>(&self, project: &'p Project) -> impl Iterator<Item = &'p str> {
        let files = project.files.iter().map(String::as_str);
        files.filter(|file| self.matches(file))
    }

    /// Whether the glob matches no file of `project`, a config error in
    /// every rule setting that lists globs.
    pub(crate) fn matches_no_file(&self, project: &Project) -> bool {
        self.files(project).next().is_none()
    }
}

/// The project files `glob`, an entry of the setting `setting`, matches, or
/// the config error when it matches none or a file that is no script.
pub(crate) fn script_files<'p>(
    setting: &str,
    glob: &Glob,
    project: &'p Project,
) -> Result<Vec<&'p str>, String> {
    let files: Vec<&str> = glob.files(project).collect();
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

/// Every file the entries `globs` of `setting` match, or the config error of
/// the first entry that is wrong.
pub(crate) fn all_script_files<'p>(
    setting: &str,
    globs: &[Glob],
    project: &'p Project,
) -> Result<BTreeSet<&'p str>, String> {
    let mut files = BTreeSet::new();
    for glob in globs {
        files.extend(script_files(setting, glob, project)?);
    }
    Ok(files)
}

/// The project files that the config's `wiring-scripts` match, or the config
/// error at the first entry that matches no file or a file that is no script.
pub(crate) fn wiring_files(config: &Config, project: &Project) -> Result<BTreeSet<String>, Error> {
    let mut files = BTreeSet::new();
    for entry in config.wiring_scripts() {
        let span = entry.span();
        let glob = Glob::new(entry.get_ref()).map_err(|message| config.error(&span, message))?;
        let matched = script_files("wiring-scripts", &glob, project)
            .map_err(|message| config.error(&span, message))?;
        files.extend(matched.into_iter().map(str::to_owned));
    }
    Ok(files)
}
