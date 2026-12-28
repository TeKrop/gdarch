//! `[[require]]` project rules: a call that each script which declares a
//! method or makes another call must also make (SPEC.md §6.7).
use std::ops::Range;

use super::call_entry::CallEntry;
use super::entries::{Entries, entries, glob};
use super::{Note, ReadFiles, Rule};
use crate::config::{Config, Require, When};
use crate::model::{
    Call, Declaration, DeclarationKind, Error, FileKind, Project, ScriptFacts, Span, Violation,
    is_name_char,
};

/// One project rule, built from its `[[require]]` table.
#[derive(Debug)]
pub(super) struct RequireRule {
    id: String,
    message: String,
    files: ReadFiles,
    when: Trigger,
    /// The calls that satisfy the rule. One is enough.
    calls: Entries<CallEntry>,
    /// The `call` entries as the message lists them.
    call_list: String,
}

/// What makes the rule apply to a script.
#[derive(Debug)]
enum Trigger {
    /// A method it declares. Each entry is a glob on the name, in its text.
    Func(Entries<()>),
    /// A call it makes.
    Call(Entries<CallEntry>),
}

/// The first place in a script that a [`Trigger`] matches.
struct Match<'r> {
    span: Span,
    /// What the baseline keys the violation by: the method's name, or the
    /// call rewritten as an entry (SPEC.md §6.3).
    key: &'r str,
    /// The `when` entry that matched, as the config writes it.
    entry: &'r str,
}

/// Builds the project rule of `table`. Fails on what [`Config`] can't check
/// alone: the entries and the glob syntax.
pub(super) fn build(config: &Config, table: &Require) -> Result<RequireRule, Error> {
    let id = table.id.get_ref();
    let error = |(span, message)| config.error(&span, format!("{id}: {message}"));
    let when = trigger(&table.when).map_err(error)?;
    let calls = entries("call", &table.call, CallEntry::parse).map_err(error)?;
    let files = ReadFiles::new(table.paths.as_ref(), &table.exclude, &table.id).map_err(error)?;
    let call_list: Vec<String> = calls
        .parsed
        .iter()
        .map(|entry| format!("`{}`", entry.text))
        .collect();
    Ok(RequireRule {
        id: id.clone(),
        message: table.message.get_ref().clone(),
        files,
        when,
        calls,
        call_list: call_list.join(" or "),
    })
}

/// The trigger of the table's `when`, or the span and message of the config
/// error.
fn trigger(when: &When) -> Result<Trigger, (Range<usize>, String)> {
    Ok(match when {
        When::Func(list) => Trigger::Func(entries("when.func", list, parse_func)?),
        When::Call(list) => Trigger::Call(entries("when.call", list, CallEntry::parse)?),
    })
}

/// Checks the `func` entry `text`: a method name, with `*` as a glob.
fn parse_func(text: &str) -> Result<(), String> {
    if text.contains("**") {
        return Err("holds `**`, write `*`".to_string());
    }
    let mut chars = text.chars();
    match chars.find(|&c| !(c == '*' || is_name_char(c))) {
        Some(bad) => Err(format!("holds `{bad}`, which no method name holds")),
        None => Ok(()),
    }
}

/// Whether `declaration` is a method, static or not.
const fn is_method(declaration: &Declaration) -> bool {
    matches!(
        declaration.kind,
        DeclarationKind::Func | DeclarationKind::StaticFunc
    )
}

impl Trigger {
    /// The first place in `script` that an entry matches, with the first such
    /// entry in config order.
    fn first_match<'r>(&'r self, script: &'r ScriptFacts) -> Option<Match<'r>> {
        match self {
            Self::Func(entries) => {
                let methods = script.declarations.iter().filter(|found| is_method(found));
                let matches = methods.filter_map(|method| func_match(entries, method));
                first_in_file(matches)
            }
            Self::Call(entries) => {
                let calls = script.calls.iter();
                let matches = calls.filter_map(|call| call_match(entries, call));
                first_in_file(matches)
            }
        }
    }

    /// The span and message of the config warning at each repeated entry.
    fn duplicates(&self) -> &[(Range<usize>, String)] {
        match self {
            Self::Func(entries) => &entries.duplicates,
            Self::Call(entries) => &entries.duplicates,
        }
    }
}

/// The one of `matches` that comes first in the file, by line then column.
fn first_in_file<'r>(matches: impl Iterator<Item = Match<'r>>) -> Option<Match<'r>> {
    matches.min_by_key(|found| (found.span.line, found.span.column))
}

/// The match of `method` with the first of `entries` that globs its name.
fn func_match<'r>(entries: &'r Entries<()>, method: &'r Declaration) -> Option<Match<'r>> {
    let mut parsed = entries.parsed.iter();
    let entry = parsed.find(|entry| glob(&entry.text, &method.name))?;
    Some(Match {
        span: method.span,
        key: &method.name,
        entry: &entry.text,
    })
}

/// The match of `call` with the first of `entries` that matches it.
fn call_match<'r>(entries: &'r Entries<CallEntry>, call: &'r Call) -> Option<Match<'r>> {
    Some(Match {
        span: call.span,
        key: &call.key,
        entry: entries.matching(call)?,
    })
}

/// Whether a `[[require]]` rule reads files of `file`'s type.
fn is_script(file: &str) -> bool {
    FileKind::of(file) == Some(FileKind::Script)
}

impl RequireRule {
    /// The violation in the script `file`, when `when` matches it and it
    /// makes none of the calls. `None` for a script that doesn't parse, since
    /// the parser may have lost the call.
    fn violation(&self, file: &str, script: &ScriptFacts) -> Option<Violation> {
        if script.parse_error.is_some() {
            return None;
        }
        let found = self.when.first_match(script)?;
        let mut calls = script.calls.iter();
        if calls.any(|call| self.calls.matching(call).is_some()) {
            return None;
        }
        Some(Violation {
            rule: self.id.clone().into(),
            path: file.to_string(),
            span: Some(found.span),
            message: format!(
                "{} Matches `{}`, with no call to {}.",
                self.message, found.entry, self.call_list
            ),
            key: vec![(file.to_string(), found.key.to_string())],
            ..Violation::default()
        })
    }
}

impl Rule for RequireRule {
    fn id(&self) -> &str {
        &self.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let files = project
            .files
            .iter()
            .filter(|file| is_script(file) && self.files.contains(file));
        let scripts = files.filter_map(|file| Some((file, project.scripts.get(file)?)));
        out.extend(scripts.filter_map(|(file, script)| self.violation(file, script)));
    }

    fn review(&self, project: &Project) -> Result<Vec<Note>, Note> {
        let unused = self.files.review(project, "`.gd`", is_script)?;
        let duplicates = self.when.duplicates().iter().chain(&self.calls.duplicates);
        let duplicates = duplicates.map(|(span, message)| Note::at(span.clone(), message.clone()));
        Ok(duplicates.chain(unused).collect())
    }
}
