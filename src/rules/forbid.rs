//! `[[forbid]]` project rules: a regex each line of the files they cover
//! must not match (SPEC.md §6).
use std::collections::BTreeSet;

use fancy_regex::Regex;
use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use toml::Spanned;

use super::{Glob, Rule};
use crate::config::{Config, Forbid};
use crate::model::{Error, LineViews, Project, RuleOrigin, Scan, Violation, is_external};

/// Masks a `GDScript` source the way extraction does, for the examples.
pub(crate) type Mask = fn(&str) -> LineViews;

/// One project rule, built from its `[[forbid]]` table.
#[derive(Debug)]
pub(super) struct ProjectRule {
    id: String,
    message: String,
    /// `None` reads every project file.
    paths: Option<Vec<Glob>>,
    exclude: Gitignore,
    /// The `exclude` entries as written, for the warning on one that removes nothing.
    exclude_entries: Vec<String>,
    scan: Scan,
    regex: Regex,
}

/// Builds the project rule of `forbid`, after its examples pass. Fails on
/// what [`Config`] can't check alone: the pattern, the examples and the
/// glob syntax.
pub(super) fn build(config: &Config, forbid: &Forbid, mask: Mask) -> Result<ProjectRule, Error> {
    let error = |span: &Spanned<String>, message: String| {
        config.error(&span.span(), format!("{}: {message}", forbid.id.get_ref()))
    };
    let regex = Regex::new(forbid.pattern.get_ref()).map_err(|source| {
        error(
            &forbid.pattern,
            format!("`pattern` doesn't compile: {source}"),
        )
    })?;
    let paths = forbid.paths.as_ref().map(|paths| {
        let globs = paths.get_ref().iter();
        globs.map(|glob| Glob::new(glob.get_ref()).map_err(|message| error(glob, message)))
    });
    let paths = paths.map(Iterator::collect).transpose()?;
    let mut exclude = GitignoreBuilder::new("");
    for entry in &forbid.exclude {
        exclude
            .add_line(None, entry.get_ref())
            .map_err(|source| error(entry, source.to_string()))?;
    }
    let rule = ProjectRule {
        id: forbid.id.get_ref().clone(),
        message: forbid.message.get_ref().clone(),
        paths,
        exclude: exclude
            .build()
            .map_err(|source| error(&forbid.id, source.to_string()))?,
        exclude_entries: forbid.exclude.iter().map(|e| e.get_ref().clone()).collect(),
        scan: forbid.scan,
        regex,
    };
    if let Some((example, message)) = rule.failed_example(forbid, mask) {
        return Err(error(example, message));
    }
    Ok(rule)
}

/// Which list of a `[[forbid]]` table an example sits in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Example {
    /// `match`: the pattern must flag a line of it.
    Match,
    /// `no_match`: the pattern must flag none of its lines.
    NoMatch,
}

impl Example {
    /// Why an example of this kind failed, with `masked`, the text the
    /// pattern saw in the mode `scan`.
    fn failure(self, scan: Scan, masked: &str) -> String {
        let (field, outcome) = match self {
            Self::Match => ("match", "flags no line"),
            Self::NoMatch => ("no_match", "flags a line"),
        };
        format!(
            "the pattern {outcome} of this `{field}` example, masked with `{}`:\n{}",
            scan.name(),
            masked.trim_end()
        )
    }
}

/// A line the pattern flags.
struct Flagged<'t> {
    /// 0-based.
    index: usize,
    /// The line's text in the rule's mode.
    line: &'t str,
    /// The first match on the line.
    found: fancy_regex::Match<'t>,
}

impl ProjectRule {
    /// The first example of `forbid` the rule judges wrong once `mask` masks
    /// it in the rule's mode, with why: `match` examples first, then `no_match`.
    fn failed_example<'f>(
        &self,
        forbid: &'f Forbid,
        mask: Mask,
    ) -> Option<(&'f Spanned<String>, String)> {
        let matching = forbid
            .matches
            .iter()
            .map(|example| (example, Example::Match));
        let near_misses = forbid
            .no_match
            .iter()
            .map(|example| (example, Example::NoMatch));
        matching
            .chain(near_misses)
            .find_map(|(example, kind)| Some((example, self.misjudged(example, kind, mask)?)))
    }

    /// Why the rule judges `example`, an example of `kind`, wrong once `mask`
    /// masks it in the rule's mode, or `None` when it judges it right.
    fn misjudged(&self, example: &Spanned<String>, kind: Example, mask: Mask) -> Option<String> {
        let masked = mask(example.get_ref());
        let masked = masked.get(self.scan);
        let failed = self.flags(masked) != (kind == Example::Match);
        failed.then(|| kind.failure(self.scan, masked))
    }

    /// Each line of `text` the pattern flags, with the first match on it.
    fn matches<'t>(&self, text: &'t str) -> impl Iterator<Item = Flagged<'t>> {
        let lines = text.lines().enumerate();
        lines.filter_map(|(index, line)| self.flagged(index, line))
    }

    /// The line `line`, 0-based `index`, when the pattern flags it.
    fn flagged<'t>(&self, index: usize, line: &'t str) -> Option<Flagged<'t>> {
        // shortcut: a pattern that errors, such as one hitting the backtrack limit,
        // flags nothing. #64 turns that into a config error naming the rule, file and line.
        let found = self.regex.find(line).ok().flatten()?;
        Some(Flagged { index, line, found })
    }

    /// Whether the pattern flags a line of `text`, as an example judges it.
    fn flags(&self, text: &str) -> bool {
        self.matches(text).next().is_some()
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

    /// The last `exclude` entry, as written, that matches `file` or a folder
    /// holding it: a pattern that removes it, or a `!` pattern that keeps it.
    fn exclude_entry(&self, file: &str) -> Option<&str> {
        match self.exclude.matched_path_or_any_parents(file, false) {
            Match::Ignore(glob) | Match::Whitelist(glob) => Some(glob.original()),
            Match::None => None,
        }
    }

    /// Whether the rule reads the project file `file`.
    fn reads(&self, file: &str) -> bool {
        self.covers(file)
            && !self
                .exclude
                .matched_path_or_any_parents(file, false)
                .is_ignore()
    }

    /// The text of the project file `file` in the rule's mode. Scenes and
    /// resources are always raw.
    fn text<'p>(&self, project: &'p Project, file: &str) -> Option<&'p str> {
        let script = project.scripts.get(file);
        let script = script.map(|script| script.lines.get(self.scan));
        script.or_else(|| project.scenes.get(file).map(|scene| scene.text.as_str()))
    }

    /// The violation at `flagged` in `file`: at the first match's character
    /// column, keyed by the matched text.
    fn violation(&self, file: &str, flagged: &Flagged<'_>) -> Violation {
        let before = &flagged.line[..flagged.found.start()];
        Violation {
            rule: self.id.clone().into(),
            path: file.to_string(),
            line: Some(flagged.index + 1),
            column: Some(before.chars().count() + 1),
            message: self.message.clone(),
            key: vec![(file.to_string(), flagged.found.as_str().to_string())],
            origin: RuleOrigin::Project,
            ..Violation::default()
        }
    }
}

impl Rule for ProjectRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let read = project.files.iter().filter(|file| self.reads(file));
        let texts = read.filter_map(|file| Some((file, self.text(project, file)?)));
        for (file, text) in texts {
            out.extend(
                self.matches(text)
                    .map(|flagged| self.violation(file, &flagged)),
            );
        }
    }

    fn review(&self, project: &Project) -> Result<Vec<String>, String> {
        let mut paths = self.paths.iter().flatten();
        if let Some(glob) = paths.find(|glob| glob.matches_no_file(project)) {
            let text = &glob.text;
            return Err(format!("`paths` entry `{text}` matches no project file"));
        }
        let covered = project.files.iter().filter(|file| self.covers(file));
        let used: BTreeSet<&str> = covered
            .filter_map(|file| self.exclude_entry(file))
            .collect();
        let unused = self
            .exclude_entries
            .iter()
            .filter(|entry| !used.contains(entry.as_str()));
        Ok(unused
            .map(|entry| format!("`exclude` entry `{entry}` removes no file"))
            .collect())
    }
}
