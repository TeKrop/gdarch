//! The glob type of rule settings that list project folders and files.
use std::collections::BTreeSet;

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Deserializer};

use crate::config::res_path_error;
use crate::model::{FileKind, Project};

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
        exempt_matcher(&globs)
            .map(Self)
            .map_err(serde::de::Error::custom)
    }
}

/// The schema of a list of globs that defaults to none.
#[cfg(test)]
impl schemars::JsonSchema for Exempt {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        Vec::<String>::schema_name()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        let mut schema = Vec::<String>::json_schema(generator);
        schema.insert("default".into(), serde_json::json!([]));
        schema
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
/// them isn't a glob.
fn exempt_matcher(globs: &[String]) -> Result<Gitignore, String> {
    let mut builder = GitignoreBuilder::new("");
    for glob in globs {
        if let Some(message) = res_path_error(glob) {
            return Err(message);
        }
        builder
            .add_line(None, glob)
            .map_err(|error| error.to_string())?;
    }
    builder.build().map_err(|error| error.to_string())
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
