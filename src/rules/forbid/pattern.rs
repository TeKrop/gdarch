//! The regex model of `[[forbid]]`: a `pattern` each line must not match,
//! its `<<name>>` variables and its examples (SPEC.md §6).
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use fancy_regex::{Regex, RuntimeError};
use toml::Spanned;

use super::{Mask, text};
use crate::config::{Config, Forbid, Var};
use crate::model::{Error, Project, Scan, is_external};
use crate::rules::Glob;

/// A rule's regex and what it sees of each line.
#[derive(Debug)]
pub(super) struct Pattern {
    pub(super) scan: Scan,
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

impl Pattern {
    /// The regex `pattern` of `forbid`, with `vars` in it, after its examples pass, or
    /// the span and message of the config error.
    pub(super) fn build(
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
pub(super) struct Failed {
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
    pub(super) fn message(&self, what: &str, file: &str) -> String {
        format!("{what} {} on {file}:{}", self.reason(), self.index + 1)
    }
}

/// A line the pattern flags.
pub(super) struct Flagged<'t> {
    /// 0-based.
    pub(super) index: usize,
    /// The line's text in the rule's mode.
    pub(super) line: &'t str,
    /// The first match on the line.
    pub(super) found: fancy_regex::Match<'t>,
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
    pub(super) fn matches<'t>(
        &self,
        text: &'t str,
    ) -> impl Iterator<Item = Result<Flagged<'t>, Failed>> {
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
