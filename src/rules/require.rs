//! `[[require]]` project rules: a companion file or folder each source file
//! needs (SPEC.md §6.7).
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Bound;

use fancy_regex::Regex;
use toml::Spanned;

use super::{ALL_READ_TYPES, ExcludeEntries, Note, Rule, unread_reason};
use crate::config::{Config, Require};
use crate::model::{Error, Project, Violation, is_external};

/// One project rule, built from its `[[require]]` table.
#[derive(Debug)]
pub(super) struct RequireRule {
    id: String,
    message: String,
    /// The `glob` entry as the config writes it, with its span, for the
    /// error when it matches no project file and the reason it reads nothing.
    glob_entry: Spanned<String>,
    /// `glob` as an anchored regex with one group per wildcard.
    glob: Regex,
    exclude: ExcludeEntries,
    /// `companion` split at its `{n}` placeholders.
    companion: Vec<Piece>,
}

/// A part of a `companion` template.
#[derive(Debug, PartialEq, Eq)]
enum Piece {
    Text(String),
    /// `{n}`: the text the n-th wildcard matched, 1-based.
    Wildcard(usize),
}

/// Builds the project rule of `require`. Fails on what [`Config`] can't check
/// alone: the glob syntax and the placeholders of `companion`.
pub(super) fn build(config: &Config, require: &Require) -> Result<RequireRule, Error> {
    let error = |span: &Spanned<String>, message: String| {
        config.error(&span.span(), format!("{}: {message}", require.id.get_ref()))
    };
    let source =
        glob_regex(require.glob.get_ref()).map_err(|message| error(&require.glob, message))?;
    let glob = Regex::new(&source)
        .map_err(|source| error(&require.glob, format!("`glob` doesn't compile: {source}")))?;
    let wildcards = glob.captures_len() - 1;
    let companion = pieces(require.companion.get_ref());
    if let Some(index) = companion
        .iter()
        .find_map(|piece| out_of_range(piece, wildcards))
    {
        let message = placeholder_error(index, wildcards);
        return Err(error(&require.companion, message));
    }
    let exclude = ExcludeEntries::new(&require.exclude, &require.id)
        .map_err(|(span, message)| error(span, message))?;
    Ok(RequireRule {
        id: require.id.get_ref().clone(),
        message: require.message.get_ref().clone(),
        glob_entry: require.glob.clone(),
        glob,
        exclude,
        companion,
    })
}

/// The index of `piece` when it is a placeholder that names no wildcard of
/// the `wildcards` a glob has.
const fn out_of_range(piece: &Piece, wildcards: usize) -> Option<usize> {
    match *piece {
        Piece::Wildcard(index) if index == 0 || index > wildcards => Some(index),
        _ => None,
    }
}

/// Why `{index}` names no wildcard of a glob that has `wildcards` of them.
fn placeholder_error(index: usize, wildcards: usize) -> String {
    if index == 0 {
        return "`companion` names `{0}`, but wildcards count from `{1}`".to_string();
    }
    let has = match wildcards {
        0 => "no wildcard".to_string(),
        1 => "1 wildcard".to_string(),
        count => format!("{count} wildcards"),
    };
    format!("`companion` names `{{{index}}}`, but `glob` has {has}")
}

/// The anchored regex of the `[[require]]` glob `glob`, with one group per
/// wildcard, or why it isn't one. `*` matches within a segment, and a `**`
/// segment matches any number of folders, none included.
fn glob_regex(glob: &str) -> Result<String, String> {
    if glob.contains(['?', '[', '{']) {
        return Err(format!(
            "`{glob}` uses `?`, `[...]` or `{{...}}`, write `*` or `**`"
        ));
    }
    let segments: Vec<&str> = glob.split('/').collect();
    let (last, folders) = segments.split_last().unwrap_or((&"", &[]));
    let mut regex = String::from("^");
    for folder in folders {
        // An empty `**` match takes its slash with it, so `app/**/x.gd` matches `app/x.gd`.
        let folder = match *folder {
            "**" => "(?:(.*)/)?".to_string(),
            folder => format!("{}/", segment_regex(glob, folder)?),
        };
        regex.push_str(&folder);
    }
    let last = match *last {
        "**" => "(.*)".to_string(),
        last => segment_regex(glob, last)?,
    };
    Ok(format!("{regex}{last}$"))
}

/// The regex of `segment`, a segment of `glob` other than `**`, where `*`
/// matches within the segment, or why it isn't one.
fn segment_regex(glob: &str, segment: &str) -> Result<String, String> {
    if segment.contains("**") {
        return Err(format!("`{glob}` has a `**` that isn't a whole segment"));
    }
    let literals = segment.split('*');
    let literals: Vec<String> = literals
        .map(|literal| fancy_regex::escape(literal).into_owned())
        .collect();
    Ok(literals.join("([^/]*)"))
}

/// `template` split at each `{n}` placeholder. Braces around anything but
/// digits stay as text.
fn pieces(template: &str) -> Vec<Piece> {
    let mut pieces = Vec::new();
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        let digits = after
            .find(|c: char| !c.is_ascii_digit())
            .unwrap_or(after.len());
        let index = after[..digits].parse().ok();
        let Some(index) = index.filter(|_| after[digits..].starts_with('}')) else {
            pieces.push(Piece::Text(rest[..=open].to_string()));
            rest = after;
            continue;
        };
        pieces.push(Piece::Text(rest[..open].to_string()));
        pieces.push(Piece::Wildcard(index));
        rest = &after[digits + 1..];
    }
    pieces.push(Piece::Text(rest.to_string()));
    pieces
}

/// The companion path `companion` gives with `wildcards`, the text each
/// wildcard matched, 0-based, without the empty segments an empty `**`
/// match leaves. It ends with `/` when `companion` does, for a folder,
/// unless the path is empty: the project root.
fn fill(companion: &[Piece], wildcards: &[&str]) -> String {
    let filled: String = companion
        .iter()
        .map(|piece| match piece {
            Piece::Text(text) => text.as_str(),
            Piece::Wildcard(index) => wildcards[index - 1],
        })
        .collect();
    let segments: Vec<&str> = filled
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect();
    let path = segments.join("/");
    let folder = matches!(companion.last(), Some(Piece::Text(text)) if text.ends_with('/'));
    if folder && !path.is_empty() {
        format!("{path}/")
    } else {
        path
    }
}

/// The text each wildcard of `glob` matched in `file`, empty for a `**`
/// that matched nothing, or `None` when `glob` doesn't match `file`.
fn wildcards<'f>(glob: &Regex, file: &'f str) -> Option<Vec<&'f str>> {
    // A glob regex has no lookaround or backreference, so it never fails.
    let captures = glob.captures(file).ok().flatten()?;
    let groups = captures.iter().skip(1);
    Some(
        groups
            .map(|group| group.map_or("", |found| found.as_str()))
            .collect(),
    )
}

/// Whether `companion`, a path from [`fill`], is on disk among `files`: the
/// file itself, or a file below the folder. An empty path is the project
/// root, which always exists.
fn exists(files: &BTreeSet<String>, companion: &str) -> bool {
    if companion.is_empty() {
        return true;
    }
    if !companion.ends_with('/') {
        return files.contains(companion);
    }
    let mut after = files.range::<str, _>((Bound::Included(companion), Bound::Unbounded));
    after.next().is_some_and(|file| file.starts_with(companion))
}

impl RequireRule {
    /// The project files `glob` matches that aren't external, before `exclude` applies.
    fn matched<'p>(&self, project: &'p Project) -> impl Iterator<Item = &'p String> {
        let files = project.files.iter().filter(|file| !is_external(file));
        files.filter(|file| wildcards(&self.glob, file).is_some())
    }

    /// The companion the source `file` needs.
    fn companion(&self, file: &str) -> Option<String> {
        let wildcards = wildcards(&self.glob, file)?;
        Some(fill(&self.companion, &wildcards))
    }

    /// The violation of `source`, the first source that needs the missing `companion`.
    fn violation(&self, source: &str, companion: String) -> Violation {
        Violation {
            rule: self.id.clone().into(),
            path: source.to_string(),
            message: format!("{} Missing `{companion}`.", self.message),
            key: vec![(source.to_string(), companion)],
            ..Violation::default()
        }
    }
}

impl Rule for RequireRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let mut first_source: BTreeMap<String, &str> = BTreeMap::new();
        let sources = project
            .files
            .iter()
            .filter(|file| !is_external(file) && !self.exclude.removes(file));
        let needs = sources.filter_map(|source| Some((self.companion(source)?, source)));
        for (companion, source) in needs {
            first_source.entry(companion).or_insert(source);
        }
        let missing = first_source
            .into_iter()
            .filter(|(companion, _)| !exists(&project.disk_files, companion));
        out.extend(missing.map(|(companion, source)| self.violation(source, companion)));
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        if self.matched(project).next().is_none() {
            let text = self.glob_entry.get_ref();
            let matches = |file: &str| wildcards(&self.glob, file).is_some();
            let reason = unread_reason(project, ALL_READ_TYPES, matches);
            let message = format!("`glob` `{text}` {reason}");
            return Err(Note::at(self.glob_entry.span(), message));
        }
        Ok(self.exclude.unused(self.matched(project)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The companion of `file` under `glob` and `companion`, or `None` when
    /// `glob` doesn't match it.
    fn companion_of(glob: &str, companion: &str, file: &str) -> Option<String> {
        let glob = Regex::new(&glob_regex(glob).unwrap()).unwrap();
        let wildcards = wildcards(&glob, file)?;
        Some(fill(&pieces(companion), &wildcards))
    }

    #[test]
    fn a_companion_takes_the_text_each_wildcard_matched() {
        let cases = [
            (
                "app/*/*.gd",
                "tests/{1}/",
                "app/ui/hud.gd",
                Some("tests/ui/"),
            ),
            (
                "app/game/*.gd",
                "tests/game/test_{1}.gd",
                "app/game/deck.gd",
                Some("tests/game/test_deck.gd"),
            ),
            (
                "app/**/*.gd",
                "tests/{1}/test_{2}.gd",
                "app/x.gd",
                Some("tests/test_x.gd"),
            ),
            (
                "app/**/*.gd",
                "tests/{1}/test_{2}.gd",
                "app/a/b/x.gd",
                Some("tests/a/b/test_x.gd"),
            ),
            (
                "app/**",
                "docs/{1}.md",
                "app/a/x.gd",
                Some("docs/a/x.gd.md"),
            ),
            ("app/**/*.gd", "{1}/", "app/x.gd", Some("")),
            ("app/*.gd", "README.md", "app/x.gd", Some("README.md")),
            ("app/*.gd", "{a}/{1}", "app/x.gd", Some("{a}/x")),
            ("app/*.gd", "x", "app/ui/hud.gd", None),
            ("app/*.gd", "x", "app/x.gdx", None),
            ("app.gd", "x", "appXgd", None),
        ];
        for (glob, companion, file, want) in cases {
            let got = companion_of(glob, companion, file);
            assert_eq!(got.as_deref(), want, "{glob} {companion} {file}");
        }
    }

    #[test]
    fn a_glob_with_a_question_mark_a_class_braces_or_a_partial_double_star_is_no_glob() {
        for glob in ["app/?.gd", "app/[ab].gd", "app/{a,b}.gd", "app/a**.gd"] {
            assert!(glob_regex(glob).is_err(), "{glob}");
        }
    }
}
