//! `[[forbid]]` project rules: calls the files they cover must not make, or
//! a regex each of their lines must not match (SPEC.md §6).
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use call_entry::{CallEntry, entries};
use fancy_regex::{Regex, RuntimeError};
use toml::Spanned;

use super::{ExcludeEntries, Glob, Note, Rule, unread_reason};
use crate::config::{Config, Forbid, Var};
use crate::model::{Call, Error, FileKind, LineViews, Project, Scan, Span, Violation, is_external};

mod call_entry;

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
}

/// What a project rule matches: one table uses one model.
#[derive(Debug)]
enum Model {
    /// `pattern`, against each line of the files.
    Pattern(Pattern),
    /// The matchers, against the facts of the `.gd` files.
    Matchers {
        /// The `call` entries, in config order, each with its text.
        calls: Vec<(CallEntry, String)>,
        /// A config warning at each entry that repeats an earlier one.
        duplicates: Vec<(Range<usize>, String)>,
    },
}

/// A rule's regex and what it sees of each line.
#[derive(Debug)]
struct Pattern {
    scan: Scan,
    regex: Regex,
}

/// What each `<<name>>` in a pattern stands for, by name: the `(?:a|b)`
/// alternation of the variable's captures, each escaped and sorted.
pub(crate) type Vars = BTreeMap<String, String>;

/// Each `[vars.<name>]` table of `config` as the alternation of every capture
/// of its regex across the project files of its glob (SPEC.md §6.3). A
/// variable that captures nothing is a config error.
pub(crate) fn variables(config: &Config, project: &Project) -> Result<Vars, Error> {
    let vars = config.vars().iter();
    vars.map(|(name, var)| variable(config, project, name, var))
        .collect()
}

/// The variable `name`, as [`variables`] gives it.
fn variable(
    config: &Config,
    project: &Project,
    name: &Spanned<String>,
    var: &Var,
) -> Result<(String, String), Error> {
    let error = |span: &Spanned<String>, message: String| {
        config.error(&span.span(), format!("vars.{}: {message}", name.get_ref()))
    };
    let glob = Glob::new(&var.glob).map_err(|message| error(&var.glob, message))?;
    let regex = Regex::new(var.regex.get_ref())
        .map_err(|source| error(&var.regex, format!("`regex` doesn't compile: {source}")))?;
    if regex.captures_len() < 2 {
        return Err(error(
            &var.regex,
            "`regex` has no group to capture".to_string(),
        ));
    }
    let mut captures = BTreeSet::new();
    let files = project.files.iter();
    let files = files.filter(|file| glob.matches(file) && !is_external(file));
    for file in files {
        let text = text(project, file, Scan::Raw).unwrap_or_default();
        capture(&regex, text, &mut captures)
            .map_err(|failed| error(&var.regex, failed.message("`regex`", file)))?;
    }
    if captures.is_empty() {
        let message = "`regex` captures nothing in the files of `glob`".to_string();
        return Err(error(name, message));
    }
    let alternation: Vec<String> = captures.into_iter().collect();
    Ok((
        name.get_ref().clone(),
        format!("(?:{})", alternation.join("|")),
    ))
}

/// Adds to `captures` the first group of each match of `regex` on each line
/// of `text`, escaped, unless it is empty, or fails at the first line `regex` fails on.
fn capture(regex: &Regex, text: &str, captures: &mut BTreeSet<String>) -> Result<(), Failed> {
    for (index, line) in text.lines().enumerate() {
        for found in regex.captures_iter(line) {
            let found = found.map_err(|source| Failed { index, source })?;
            // An empty alternative would match everywhere.
            let group = found.get(1).filter(|group| !group.as_str().is_empty());
            let group = group.map(|group| fancy_regex::escape(group.as_str()));
            captures.extend(group.map(String::from));
        }
    }
    Ok(())
}

/// `pattern` with each `<<name>>` replaced by the variable `name` of `vars`,
/// or why a name isn't one. `<<` and `>>` around anything but a word, such as
/// a `GDScript` shift `x << 2 >> 1`, stay as written.
fn expand(pattern: &str, vars: &Vars) -> Result<String, String> {
    let mut expanded = String::new();
    let mut rest = pattern;
    while let Some(start) = rest.find("<<") {
        let name = rest[start + 2..].split_once(">>").map(|(name, _)| name);
        let Some(name) = name.filter(|name| is_word(name)) else {
            expanded.push_str(&rest[..start + 2]);
            rest = &rest[start + 2..];
            continue;
        };
        let Some(value) = vars.get(name) else {
            return Err(format!("`pattern` names `<<{name}>>`, an unknown variable"));
        };
        expanded.push_str(&rest[..start]);
        expanded.push_str(value);
        rest = &rest[start + 2 + name.len() + 2..];
    }
    expanded.push_str(rest);
    Ok(expanded)
}

/// Whether `name` is a variable name: word characters, at least one.
fn is_word(name: &str) -> bool {
    !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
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
    })
}

/// The model of `forbid`: its matchers, or its `pattern` with `vars` in it
/// once its examples pass. Fails with the span and message of the config
/// error, such as a table that names neither.
fn model(forbid: &Forbid, vars: &Vars, mask: Mask) -> Result<Model, (Range<usize>, String)> {
    match (&forbid.call, &forbid.pattern) {
        (Some(call), _) => {
            let calls = entries("call", call, CallEntry::parse)?;
            Ok(Model::Matchers {
                calls: calls.parsed,
                duplicates: calls.duplicates,
            })
        }
        (None, Some(pattern)) => Pattern::build(forbid, pattern, vars, mask).map(Model::Pattern),
        (None, None) => {
            let message = "the table names no matcher, add `call`".to_string();
            Err((forbid.id.span(), message))
        }
    }
}

impl Pattern {
    /// The regex `pattern` of `forbid`, with `vars` in it, after its examples pass, or
    /// the span and message of the config error.
    fn build(
        forbid: &Forbid,
        pattern: &Spanned<String>,
        vars: &Vars,
        mask: Mask,
    ) -> Result<Self, (Range<usize>, String)> {
        let error = |message: String| (pattern.span(), message);
        let expanded = expand(pattern.get_ref(), vars).map_err(error)?;
        let regex = Regex::new(&expanded)
            .map_err(|source| error(format!("`pattern` doesn't compile: {source}")))?;
        let scan = forbid
            .scan
            .as_ref()
            .map_or(Scan::Code, |scan| *scan.get_ref());
        let pattern = Self { scan, regex };
        match pattern.failed_example(forbid, mask) {
            Some((example, message)) => Err((example.span(), message)),
            None => Ok(pattern),
        }
    }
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

/// A line a regex fails on, such as one that hits the backtrack limit.
#[derive(Debug)]
struct Failed {
    /// 0-based.
    index: usize,
    source: fancy_regex::Error,
}

impl Failed {
    /// How the regex fails, such as `hits the backtrack limit`.
    fn reason(&self) -> String {
        match &self.source {
            fancy_regex::Error::RuntimeError(RuntimeError::BacktrackLimitExceeded) => {
                "hits the backtrack limit".to_string()
            }
            source => format!("fails ({source})"),
        }
    }

    /// Why the pattern fails on this line of an example.
    fn example_message(&self) -> String {
        let line = self.index + 1;
        format!(
            "the pattern {} on line {line} of this example",
            self.reason()
        )
    }

    /// Why `what`, a regex, fails on this line of the project file `file`.
    fn message(&self, what: &str, file: &str) -> String {
        format!("{what} {} on {file}:{}", self.reason(), self.index + 1)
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

impl Pattern {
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
            .flatten()
            .map(|example| (example, Example::Match));
        let near_misses = forbid
            .no_match
            .iter()
            .flatten()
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
        match self.flags(masked) {
            Ok(flags) => {
                (flags != (kind == Example::Match)).then(|| kind.failure(self.scan, masked))
            }
            Err(failed) => Some(failed.example_message()),
        }
    }

    /// Each line of `text` the pattern flags, with the first match on it, and
    /// each line it fails on.
    fn matches<'t>(&self, text: &'t str) -> impl Iterator<Item = Result<Flagged<'t>, Failed>> {
        let lines = text.lines().enumerate();
        lines.filter_map(|(index, line)| self.flagged(index, line).transpose())
    }

    /// The line `line`, 0-based `index`, when the pattern flags it.
    fn flagged<'t>(&self, index: usize, line: &'t str) -> Result<Option<Flagged<'t>>, Failed> {
        let found = self
            .regex
            .find(line)
            .map_err(|source| Failed { index, source })?;
        Ok(found.map(|found| Flagged { index, line, found }))
    }

    /// Whether the pattern flags a line of `text`, as an example judges it.
    fn flags(&self, text: &str) -> Result<bool, Failed> {
        self.matches(text)
            .next()
            .transpose()
            .map(|flagged| flagged.is_some())
    }
}

impl ProjectRule {
    /// Each project file the rule reads, with its text in the mode `scan`.
    fn texts<'p>(
        &self,
        project: &'p Project,
        scan: Scan,
    ) -> impl Iterator<Item = (&'p String, &'p str)> {
        let read = project.files.iter().filter(|file| self.reads(file));
        read.filter_map(move |file| Some((file, text(project, file, scan)?)))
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
        Violation {
            rule: self.id.clone().into(),
            path: file.to_string(),
            span: Some(call.span),
            message: format!("{} Matches `{entry}`.", self.message),
            key: vec![(file.to_string(), call.key())],
            ..Violation::default()
        }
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
        Violation {
            rule: self.id.clone().into(),
            path: file.to_string(),
            span: Some(span),
            message: self.message.clone(),
            key: vec![(file.to_string(), flagged.found.as_str().to_string())],
            ..Violation::default()
        }
    }
}

impl ProjectRule {
    /// Adds a violation for each line of a file the rule reads that `pattern` flags.
    fn check_pattern(&self, project: &Project, pattern: &Pattern, out: &mut Vec<Violation>) {
        for (file, text) in self.texts(project, pattern.scan) {
            // `review` already turned a line the pattern fails on into a config error.
            let flagged = pattern.matches(text).filter_map(Result::ok);
            out.extend(flagged.map(|flagged| self.violation(file, &flagged)));
        }
    }

    /// Adds a violation for each call of a script the rule reads that one of
    /// `calls` matches, naming the first in config order.
    fn check_calls(
        &self,
        project: &Project,
        calls: &[(CallEntry, String)],
        out: &mut Vec<Violation>,
    ) {
        let read = project.files.iter().filter(|file| self.reads(file));
        let scripts = read.filter_map(|file| Some((file, project.scripts.get(file)?)));
        for (file, call) in
            scripts.flat_map(|(file, script)| script.calls.iter().map(move |call| (file, call)))
        {
            let entry = calls.iter().find(|(entry, _)| entry.matches(call));
            out.extend(entry.map(|(_, text)| self.call_violation(file, call, text)));
        }
    }

    /// Whether `glob` matches a project file of a type the rule reads.
    fn reads_a_type_of(&self, glob: &Glob, project: &Project) -> bool {
        glob.files(&project.files)
            .any(|file| self.model.reads_type(file))
    }
}

impl Model {
    /// Whether the rule reads the project file `file` by its type: the
    /// matchers read only `.gd` files (SPEC.md §6.1).
    fn reads_type(&self, file: &str) -> bool {
        matches!(self, Self::Pattern(_)) || FileKind::of(file) == Some(FileKind::Script)
    }
}

impl Rule for ProjectRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        match &self.model {
            Model::Pattern(pattern) => self.check_pattern(project, pattern, out),
            Model::Matchers { calls, .. } => self.check_calls(project, calls, out),
        }
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        let mut paths = self.paths.iter().flatten();
        if let Some(glob) = paths.find(|glob| glob.matches_no_file(project)) {
            let text = &glob.text;
            let reason = unread_reason(project, |file| glob.matches(file));
            return Err(glob.note(format!("`paths` entry `{text}` {reason}")));
        }
        let mut paths = self.paths.iter().flatten();
        if let Some(glob) = paths.find(|glob| !self.reads_a_type_of(glob, project)) {
            let text = &glob.text;
            let message = format!(
                "`paths` entry `{text}` matches no `.gd` file, the only type the rule's matchers read"
            );
            return Err(glob.note(message));
        }
        let mut notes = match &self.model {
            // shortcut: this scans every file once more than `check` does. Keep the
            // violations found here if project rules show up in profiles.
            Model::Pattern(pattern) => match self.first_runtime_error(project, pattern) {
                Some(message) => return Err(Note::at_entry(message)),
                None => Vec::new(),
            },
            Model::Matchers { duplicates, .. } => duplicates
                .iter()
                .map(|(span, message)| Note::at(span.clone(), message.clone()))
                .collect(),
        };
        let covered = project.files.iter().filter(|file| self.covers(file));
        notes.extend(self.exclude.unused(covered));
        Ok(notes)
    }
}

/// The text of the project file `file` in the mode `scan`. Scenes and
/// resources are always raw.
fn text<'p>(project: &'p Project, file: &str, scan: Scan) -> Option<&'p str> {
    let script = project.scripts.get(file);
    let script = script.map(|script| script.lines.get(scan));
    script.or_else(|| project.scenes.get(file).map(|scene| scene.text.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_replaces_each_word_between_angle_pairs_and_leaves_the_rest() {
        let vars = Vars::from([
            ("a".to_string(), "(?:x)".to_string()),
            ("b".to_string(), "(?:y)".to_string()),
        ]);
        let cases = [
            ("<<a>><<b>>", "(?:x)(?:y)"),
            ("<<<<a>>", "<<(?:x)"),
            ("<<>> <<a>>", "<<>> (?:x)"),
            (r"1 << \d >> 2", r"1 << \d >> 2"),
            ("<<a", "<<a"),
        ];
        for (pattern, want) in cases {
            assert_eq!(expand(pattern, &vars).as_deref(), Ok(want), "{pattern}");
        }
        assert!(expand("<<c>>", &vars).is_err());
    }
}
