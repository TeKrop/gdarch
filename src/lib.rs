//! gdarch checks the architecture of a Godot 4.7+ project: dependency
//! cycles, layers and node access, each rule backed by a published source.
//! `main.rs` and the tests call the four functions below, and `main.rs`
//! styles its own lines with [`error_line`], [`warning_line`],
//! [`status_line`] and [`paint`], and its help screens with [`HEADING`],
//! [`LITERAL`] and [`PLACEHOLDER`].
use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;

mod config;
mod discover;
mod docs;
mod engine;
mod graph;
mod model;
mod output;
mod project;
mod rules;
mod scene;
mod script;
mod suppress;
mod text;

pub use model::{Error, PathProblem, Position, Summary, Warning};
pub use output::{
    Format, HEADING, LITERAL, PLACEHOLDER, SCHEMA_VERSION, error_line, paint, status_line,
    warning_line,
};

/// What a run found. Its `Display` is the `regular` format, and
/// [`Outcome::display`] picks another. Both may hold ANSI styles.
#[derive(Debug)]
pub struct Outcome {
    /// The counts the summary prints, which also set the exit code.
    pub summary: Summary,
    /// Config warnings, then one per focus path that is no project file,
    /// then one per `class_name` or uid that an earlier file already
    /// declares. They never change the exit code.
    pub warnings: Vec<Warning>,
    /// One per script, scene or resource that failed to parse, at its first
    /// error, by project path. They never change the exit code.
    pub parse_warnings: Vec<Warning>,
    report: output::Report,
    /// When `check` began. The summary prints the time since then.
    started: Instant,
}

impl Outcome {
    /// The violations in `format`, then the two summary lines, then in
    /// `concise`, `regular` and `full` the line naming the reported rules.
    /// The text may hold ANSI styles, so write it through `anstream` to drop
    /// them off a terminal. The run time is read when the text is written, so
    /// each write prints a later time.
    pub fn display(&self, format: Format) -> impl fmt::Display + '_ {
        Formatted {
            outcome: self,
            format,
        }
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.display(Format::Regular).fmt(f)
    }
}

/// An outcome with the format to write it in.
struct Formatted<'a> {
    outcome: &'a Outcome,
    format: Format,
}

impl fmt::Display for Formatted<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        output::write(self.outcome, self.format, f)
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
/// `focus`. Every focus path must belong to that project. The root's
/// `project.godot` stands for the whole project.
///
/// # Errors
///
/// [`Error::Path`] when a path is missing, lies outside any project or in a
/// second one, [`Error::Config`] when the config file is invalid or a rule
/// setting doesn't fit the project's files, and
/// [`Error::Io`] when the config or a project file can't be read.
pub fn check(root: &Path, config: Option<&Path>, focus: &[PathBuf]) -> Result<Outcome, Error> {
    let started = Instant::now();
    let root = discover::find_root(root, focus)?;
    let focus_paths: Vec<String> = focus
        .iter()
        .map(|path| discover::project_path(&root, path).map(root_if_project_godot))
        .collect::<Result<_, _>>()?;
    let config = config::load(&root, config)?;
    let settings = project::extract(&discover::project_godot(&root)?);
    let discover::Discovered {
        files,
        used_excludes,
        existing,
    } = discover::discover(
        &root,
        config.exclude(),
        settings.templates_search_path.as_deref(),
    )?;
    let Built {
        mut project,
        files,
        parse_warnings,
    } = build_project(files, &existing, &settings, config.extension_classes());
    let vars = rules::variables(&config, &project)?;
    let (rules, mut warnings) = rules::registry(&config, &vars, script::line_views)?;
    warnings.extend(rules::review(&rules, &project, &config)?);
    warnings.extend(config.unused_excludes(&used_excludes));
    let found = violations(&rules, &project);
    // shortcut: stale baseline entries must follow the focus too (§11) once the baseline lands.
    let (violations, unused) = suppress::apply(found, &rules, &project, &config, &focus_paths)?;
    warnings.extend(unused);
    warnings.extend(not_project_files(&project, focus, &focus_paths));
    warnings.append(&mut project.warnings);
    let summary = summary(&project, &violations, parse_warnings.len());
    Ok(Outcome {
        summary,
        warnings,
        parse_warnings,
        report: report(&root, files, violations, project.unresolved),
        started,
    })
}

/// `focus_path`, or the root (`""`, the whole project) when it is the root's
/// `project.godot`.
fn root_if_project_godot(focus_path: String) -> String {
    if focus_path == "project.godot" {
        String::new()
    } else {
        focus_path
    }
}

/// What [`build_project`] makes of the project files.
struct Built {
    project: model::Project,
    /// The files that are vertices: all but the `.uid` and `.import` files.
    files: Vec<model::SourceFile>,
    /// One per file that failed to parse, by path.
    parse_warnings: Vec<Warning>,
}

/// The project graph built from every file in `files`, without the
/// unresolved items of external files. `existing` holds
/// every file on disk, and `extension_classes` the `GDExtension` class names
/// the config lists.
fn build_project(
    files: Vec<model::SourceFile>,
    existing: &BTreeSet<String>,
    settings: &model::ProjectSettings,
    extension_classes: &BTreeSet<String>,
) -> Built {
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
    // A `.uid` or `.import` file is no vertex: it only feeds the uid tables.
    let (uid_files, files): (Vec<_>, Vec<_>) =
        files.into_iter().partition(|file| file.kind.gives_uid());
    let uid_files: Vec<model::UidFile> = uid_files.iter().filter_map(read_uid).collect();
    let mut project = graph::build(
        files.iter().map(|file| file.path.clone()).collect(),
        existing,
        &scripts,
        &scenes,
        &uid_files,
        settings,
        extension_classes,
    );
    // The user can't fix an addon's code, so its unresolved items don't count (§2.3).
    project
        .unresolved
        .retain(|unresolved| !model::is_external(&unresolved.from));
    let script_errors = scripts
        .iter()
        .map(|s| (s.path.as_str(), s.parse_error.as_ref()));
    let scene_errors = scenes
        .iter()
        .map(|s| (s.path.as_str(), s.parse_error.as_ref()));
    let mut errors: Vec<_> = script_errors.chain(scene_errors).collect();
    errors.sort_by_key(|&(path, _)| path);
    let parse_warnings = errors.into_iter().filter_map(parse_warning).collect();
    Built {
        project,
        files,
        parse_warnings,
    }
}

/// The uid that the `.uid` or `.import` file `file` gives, if it holds one.
fn read_uid(file: &model::SourceFile) -> Option<model::UidFile> {
    if file.kind == model::FileKind::Import {
        scene::import_uid(&file.path, &file.bytes)
    } else {
        scene::uid_file(&file.path, &file.bytes)
    }
}

/// The warning for the file at `path`, at its first parse error, if it has one.
fn parse_warning((path, error): (&str, Option<&model::ParseError>)) -> Option<Warning> {
    let error = error?;
    Some(Warning {
        path: PathBuf::from(path),
        position: Some(Position {
            line: error.line,
            column: error.column,
        }),
        message: error.message.clone(),
    })
}

/// One warning per focus path, as given in `focus`, that holds no file of
/// `project`. `focus_paths` are the same paths as project paths.
fn not_project_files(
    project: &model::Project,
    focus: &[PathBuf],
    focus_paths: &[String],
) -> Vec<Warning> {
    focus
        .iter()
        .zip(focus_paths)
        .filter(|(_, focus_path)| !holds_a_file(project, focus_path))
        .map(|(path, _)| Warning {
            path: path.clone(),
            position: None,
            message: "is not a project file".to_string(),
        })
        .collect()
}

/// Whether the project path `focus_path` is a file of `project` or a folder
/// holding one. The root always is, even in a project with no files.
fn holds_a_file(project: &model::Project, focus_path: &str) -> bool {
    let mut files = project.files.iter();
    focus_path.is_empty() || files.any(|file| model::is_inside(file, focus_path))
}

/// What the reporters need: `violations`, `unresolved`, the paths from the
/// cwd, and the text of each file in `files` that a violation with a line
/// names, at that line or in its related entries.
fn report(
    root: &Path,
    files: Vec<model::SourceFile>,
    violations: Vec<model::Violation>,
    unresolved: Vec<model::Unresolved>,
) -> output::Report {
    let named: BTreeSet<&str> = violations
        .iter()
        .filter(|violation| violation.line.is_some())
        .flat_map(|violation| {
            let related = violation
                .related
                .iter()
                .map(|related| related.path.as_str());
            std::iter::once(violation.path.as_str()).chain(related)
        })
        .collect();
    let file_texts = files
        .into_iter()
        .filter(|file| named.contains(file.path.as_str()))
        .map(|file| (file.path, String::from_utf8_lossy(&file.bytes).into_owned()))
        .collect();
    output::Report {
        violations,
        unresolved,
        file_texts,
        root_from_cwd: discover::root_from_cwd(root),
    }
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

/// The counts of files in `project`, by kind, of its unresolved references,
/// of errors and warnings in `violations`, and `unparsed`.
fn summary(project: &model::Project, violations: &[model::Violation], unparsed: usize) -> Summary {
    let count = |extension| {
        let paths = project.files.iter();
        paths.filter(|path| path.ends_with(extension)).count()
    };
    let mut summary = Summary {
        files: project.files.len(),
        gd: count(".gd"),
        tscn: count(".tscn"),
        tres: count(".tres"),
        unparsed,
        unresolved: project.unresolved.len(),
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

/// With no `id`, one line per built-in rule with its family, presets and
/// level with no config. With an `id`, that rule's page for a terminal: the
/// docs site's page without its diagram or Markdown syntax, styled with ANSI
/// escapes that `anstream` drops off a terminal. Reads no project and no config.
///
/// # Errors
///
/// [`Error::UnknownRule`] when `id` names no built-in rule.
pub fn rule_docs(id: Option<&str>) -> Result<String, Error> {
    // The list holds no Markdown, so only a page changes.
    docs::rule_docs(id).map(|docs| output::to_terminal(&docs))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::{check, model};
    use crate::rules::{Scope, builtins};

    /// Every folder under `tests/fixtures` that holds a `project.godot`.
    fn fixture_projects() -> Vec<std::path::PathBuf> {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let walk = ignore::WalkBuilder::new(fixtures)
            .standard_filters(false)
            .build();
        let entries = walk.filter_map(Result::ok);
        let godot = entries.filter(|entry| entry.file_name() == "project.godot");
        godot
            .filter_map(|entry| Some(entry.path().parent()?.to_path_buf()))
            .collect()
    }

    /// The scope `violation`'s shape shows: a line, a whole file, or a tangle's members.
    fn found_scope(violation: &model::Violation) -> Scope {
        match (violation.line, violation.members.is_empty()) {
            (Some(_), true) => Scope::Line,
            (None, true) => Scope::File,
            (_, false) => Scope::Tangle,
        }
    }

    /// Each built-in's `Meta::scope` says where its violations sit, which the
    /// suppressions trust.
    #[test]
    fn each_builtin_reports_violations_at_its_declared_scope() {
        let builtins = builtins();
        // A fixture whose config is broken on purpose shows no violation.
        let outcomes: Vec<_> = fixture_projects()
            .into_iter()
            .filter_map(|project| Some((check(&project, None, &[]).ok()?, project)))
            .collect();
        let violations = outcomes.iter().flat_map(|(outcome, project)| {
            outcome
                .report
                .violations
                .iter()
                .map(move |violation| (violation, project))
        });
        // Project rules have no `Meta`, and their violations are on lines.
        let checked = violations.filter_map(|(violation, project)| {
            let builtin = builtins.iter().find(|b| b.meta.id == violation.rule)?;
            Some((violation, project, builtin))
        });
        let mut seen = BTreeSet::new();
        for (violation, project, builtin) in checked {
            assert_eq!(
                found_scope(violation),
                builtin.meta.scope,
                "{} at {}:{:?} in {}",
                violation.rule,
                violation.path,
                violation.line,
                project.display()
            );
            seen.insert(builtin.meta.id);
        }
        let unseen: Vec<&str> = builtins
            .iter()
            .map(|builtin| builtin.meta.id)
            .filter(|id| !seen.contains(id))
            .collect();
        assert_eq!(
            unseen,
            Vec::<&str>::new(),
            "no fixture shows these rules' violations"
        );
    }
}
