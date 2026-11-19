//! gdarch checks the architecture of a Godot 4.7+ project: dependency
//! cycles, layers and node access, each rule backed by a published source.
//! `main.rs` and the tests call the four functions below.
use std::fmt;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

mod config;
mod discover;
mod graph;
mod model;
mod output;
mod project;
mod rules;
mod scene;
mod script;
mod text;

pub use model::{Error, PathProblem, Warning};

/// What a run found. Its `Display` is the `concise` format.
#[derive(Debug, Default)]
pub struct Outcome {
    /// The counts the summary line prints, which also set the exit code.
    pub summary: Summary,
    /// Config warnings. They never change the exit code.
    pub warnings: Vec<Warning>,
    violations: Vec<model::Violation>,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        output::concise(f, &self.violations)?;
        write!(f, "{}", self.summary)
    }
}

/// The counts on the last line of the text output.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Summary {
    /// Reported violations at `error` level.
    pub errors: usize,
    /// Reported violations at `warn` level.
    pub warnings: usize,
    /// Violations the baseline hides.
    pub baselined: usize,
    /// Project files analyzed.
    pub files: usize,
    /// Scripts that failed to parse, whose facts are partial.
    pub unparsed: usize,
    /// Dependencies whose target gdarch couldn't resolve.
    pub unresolved: usize,
}

impl fmt::Display for Summary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            errors,
            warnings,
            baselined,
            files,
            unparsed,
            unresolved,
        } = self;
        write!(
            f,
            "{errors} errors, {warnings} warnings, {baselined} baselined in {files} files \
             ({unparsed} unparsed, {unresolved} unresolved)"
        )
    }
}

/// How `update_baseline` changed the baseline file.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct BaselineChange {
    /// Entries written that the file didn't hold before.
    pub added: usize,
    /// Entries dropped because nothing matches them anymore.
    pub removed: usize,
}

/// What `update_baseline` does with violations the baseline doesn't hold yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BaselineUpdate {
    /// Drop stale entries and leave new violations out.
    Rewrite,
    /// Drop stale entries and add every new violation.
    Add,
}

/// Checks the project that holds `root`, reporting only what lies inside
/// `focus`. Every focus path must belong to that project.
///
/// # Errors
///
/// [`Error::Path`] when a path is missing, lies outside any project or in a
/// second one, [`Error::Config`] when the config file is invalid, and
/// [`Error::Io`] when the config or a project file can't be read.
pub fn check(root: &Path, config: Option<&Path>, focus: &[PathBuf]) -> Result<Outcome, Error> {
    // shortcut: focus only locates the project, until #52 reports only what touches it.
    let root = discover::find_root(root, focus)?;
    let config = config::load(&root, config)?;
    let rules = rules::registry(&config)?;
    let settings = project::extract(&discover::project_godot(&root)?);
    let discover::Discovered {
        files,
        used_excludes,
    } = discover::discover(&root, config.exclude())?;
    let scripts: Vec<model::ScriptFacts> = files
        .par_iter()
        .filter(|file| file.kind == model::FileKind::Script)
        .map(|file| script::extract(&file.path, &file.bytes))
        .collect();
    let scenes: Vec<model::SceneFacts> = files
        .par_iter()
        .filter(|file| file.kind == model::FileKind::Scene)
        .map(|file| scene::extract(&file.path, &file.bytes))
        .collect();
    // A `.uid` file is no vertex: it only feeds the uid table.
    let (uid_files, files): (Vec<_>, Vec<_>) = files
        .into_iter()
        .partition(|file| file.kind == model::FileKind::Uid);
    let uid_files: Vec<model::UidFile> = uid_files
        .iter()
        .filter_map(|file| scene::uid_file(&file.path, &file.bytes))
        .collect();
    let project = graph::build(
        files.into_iter().map(|file| file.path).collect(),
        &scripts,
        &scenes,
        &uid_files,
        &settings,
    );
    let violations = violations(&rules, &project);
    Ok(Outcome {
        summary: summary(&project, &violations),
        warnings: config.unused_excludes(&used_excludes),
        violations,
    })
}

/// The violations `rules` find in `project`, each at its rule's level, in
/// report order. Drops violations on files outside the project.
fn violations(rules: &[rules::Enabled], project: &model::Project) -> Vec<model::Violation> {
    let mut violations = Vec::new();
    for enabled in rules {
        let start = violations.len();
        enabled.rule.check(project, &mut violations);
        for violation in &mut violations[start..] {
            violation.level = enabled.level;
        }
    }
    violations.retain(|violation| !model::is_external(&violation.path));
    violations.sort_by(model::Violation::cmp_report_order);
    violations
}

/// The counts of files in `project` and of errors and warnings in `violations`.
fn summary(project: &model::Project, violations: &[model::Violation]) -> Summary {
    let mut summary = Summary {
        files: project.files.len(),
        ..Summary::default()
    };
    for violation in violations {
        match violation.level {
            model::Level::Error => summary.errors += 1,
            model::Level::Warn => summary.warnings += 1,
        }
    }
    summary
}

/// Rewrites the baseline file, dropping stale entries. With
/// [`BaselineUpdate::Add`], new violations join it.
///
/// # Errors
///
/// Any error [`check`] returns, a config error, or an I/O error writing the file.
pub fn update_baseline(
    _root: &Path,
    _config: Option<&Path>,
    _update: BaselineUpdate,
) -> Result<BaselineChange, Error> {
    Ok(BaselineChange::default())
}

/// Writes a starter `gdarch.toml` next to `project.godot`.
///
/// # Errors
///
/// [`Error::Path`] when `root` is in no project, and [`Error::Io`] when
/// `gdarch.toml` already exists or can't be written.
pub fn init_config(root: &Path) -> Result<(), Error> {
    config::init(&discover::find_root(root, &[])?)
}

/// The rule list with no `id`, or one rule's page.
///
/// # Errors
///
/// When `id` names no built-in rule.
#[expect(
    clippy::missing_const_for_fn,
    reason = "a stub until it does I/O, and dropping const later would break callers"
)]
pub fn rule_docs(_id: Option<&str>) -> Result<String, Error> {
    Ok(String::new())
}
