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

mod baseline;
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

pub use baseline::{BaselineChange, BaselineUpdate};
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
    /// The project root as seen from the cwd, for [`warning_line`].
    pub fn root_from_cwd(&self) -> &str {
        &self.report.root_from_cwd
    }

    /// Whether the run fails, exit code 1: an `error`-level violation the
    /// baseline doesn't accept, or a stale baseline entry.
    #[must_use]
    pub const fn failed(&self) -> bool {
        self.summary.errors > 0 || !self.report.stale.is_empty()
    }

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

    /// The two summary lines, then the line naming the reported rules and
    /// the line on stale entries when they apply: what `check -o` prints on
    /// the terminal. Like [`Outcome::display`], it may hold ANSI styles.
    pub fn display_summary(&self) -> impl fmt::Display + '_ {
        SummaryLines(self)
    }

    /// Writes the outcome in `format` to `path`, without ANSI styles, since
    /// a file isn't a terminal. It replaces a file already there.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when `path` can't be written.
    #[expect(clippy::disallowed_methods, reason = "check -o writes its output file")]
    pub fn write_to(&self, path: &Path, format: Format) -> Result<(), Error> {
        let text = self.display(format).to_string();
        let text = anstream::adapter::strip_str(&text).to_string();
        std::fs::write(path, text).map_err(|source| Error::Io {
            path: path.to_owned(),
            source,
        })
    }
}

/// An outcome's summary lines.
struct SummaryLines<'a>(&'a Outcome);

impl fmt::Display for SummaryLines<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        output::write_summary(self.0, f)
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
    let entries = baseline::read(&baseline::path(&root, config))?.unwrap_or_default();
    let Analyzed {
        mut project,
        files,
        mut violations,
        mut warnings,
        parse_warnings,
    } = analyze(&root, config, &focus_paths)?;
    let baseline::Classified {
        verdicts,
        mut stale,
    } = baseline::classify(&violations, &entries);
    baseline::explain(&mut violations, &verdicts);
    stale.retain(|stale| model::in_focus(&stale.entry.path, &focus_paths));
    let (shown, baselined) = split_in_focus(violations, &verdicts, &focus_paths);
    warnings.extend(not_project_files(&project, focus, &focus_paths));
    warnings.extend(no_files(&project, &root));
    warnings.append(&mut project.warnings);
    let mut summary = summary(&project, &shown, parse_warnings.len());
    summary.baselined = baselined.len();
    let mut report = report(&root, files, shown, project.unresolved);
    report.baselined = baselined;
    report.stale = stale;
    Ok(Outcome {
        summary,
        warnings,
        parse_warnings,
        report,
        started,
    })
}

/// The `violations` that touch `focus`, split into the ones to show and the
/// ones the baseline accepts, as each one's verdict says.
fn split_in_focus(
    violations: Vec<model::Violation>,
    verdicts: &[baseline::Verdict],
    focus: &[String],
) -> (Vec<model::Violation>, Vec<model::Violation>) {
    let mut shown = Vec::new();
    let mut baselined = Vec::new();
    for (violation, verdict) in violations.into_iter().zip(verdicts) {
        if !violation.touches(focus) {
            continue;
        }
        if *verdict == baseline::Verdict::Accepted {
            baselined.push(violation);
        } else {
            shown.push(violation);
        }
    }
    (shown, baselined)
}

/// What [`analyze`] finds in a project.
struct Analyzed {
    project: model::Project,
    /// The files that are vertices.
    files: Vec<model::SourceFile>,
    /// Every violation that no `exclude` or inline allow hides, focus or not.
    violations: Vec<model::Violation>,
    /// The config warnings, then the unused suppressions inside the focus.
    warnings: Vec<Warning>,
    parse_warnings: Vec<Warning>,
}

/// Reads the config and the project in `root`, runs the rules, and applies
/// the suppressions. `focus` only picks the unused suppressions that warn.
fn analyze(root: &Path, config: Option<&Path>, focus: &[String]) -> Result<Analyzed, Error> {
    let config = config::load(root, config)?;
    let settings = project::extract(&discover::project_godot(root)?);
    let discover::Discovered {
        files,
        used_excludes,
        on_disk,
    } = discover::discover(root, config.exclude(), &settings)?;
    let Built {
        mut project,
        files,
        parse_warnings,
    } = build_project(files, &on_disk, &settings, config.extension_classes());
    project.wiring_scripts = rules::wiring_files(&config, &project)?;
    let vars = rules::variables(&config, &project)?;
    let (rules, mut warnings) = rules::registry(&config, &vars, script::line_views)?;
    warnings.extend(rules::review(&rules, &project, &config)?);
    warnings.extend(config.unused_excludes(&used_excludes));
    let found = violations(&rules, &project);
    let (violations, unused) = suppress::apply(found, &rules, &project, &config, focus);
    warnings.extend(unused);
    Ok(Analyzed {
        project,
        files,
        violations,
        warnings,
        parse_warnings,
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

/// The project graph built from every file in `files`, without the unresolved
/// items of external files. `on_disk` holds every file on disk, and
/// `extension_classes` the `GDExtension` class names the config lists.
fn build_project(
    files: Vec<model::SourceFile>,
    on_disk: &model::OnDisk,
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
        on_disk,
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
        is_project_path: true,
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
            is_project_path: false,
            position: None,
            message: "is not a project file".to_string(),
        })
        .collect()
}

/// A warning naming `root` when `project` holds no file, as when gdarch
/// runs in the wrong folder, since the run would pass with nothing checked.
fn no_files(project: &model::Project, root: &Path) -> Option<Warning> {
    project.files.is_empty().then(|| Warning {
        path: discover::shown(root),
        is_project_path: false,
        position: None,
        message: "holds no .gd, .tscn or .tres file".to_string(),
    })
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
        .filter(|violation| violation.span.is_some())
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
        .map(|file| (file.path, text::decode(&file.bytes).into_owned()))
        .collect();
    output::Report {
        violations,
        unresolved,
        file_texts,
        root_from_cwd: discover::root_from_cwd(root),
        ..output::Report::default()
    }
}

/// The violations `rules` find in `project`, each at its rule's level and
/// with its help, in report order. Drops violations on files outside the project.
fn violations(rules: &[rules::Enabled], project: &model::Project) -> Vec<model::Violation> {
    let mut violations = Vec::new();
    for enabled in rules {
        let start = violations.len();
        enabled.rule.check(project, &mut violations);
        for violation in &mut violations[start..] {
            violation.level = enabled.level;
            violation.help = enabled.help;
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

/// Rewrites the baseline file next to the config in use, or next to
/// `project.godot`, from the violations of the whole project: drops stale
/// entries and lowers the others. With [`BaselineUpdate::Add`], or with no
/// file yet, every new violation joins it (SPEC.md §9.6).
///
/// # Errors
///
/// Any error [`check`] returns, a config error for a malformed baseline,
/// which stays as it is, or an I/O error writing the file.
pub fn update_baseline(
    root: &Path,
    config: Option<&Path>,
    update: BaselineUpdate,
) -> Result<BaselineChange, Error> {
    let root = discover::find_root(root, &[])?;
    let path = baseline::path(&root, config);
    let entries = baseline::read(&path)?;
    let analyzed = analyze(&root, config, &[])?;
    let (entries, mut change) = baseline::update(&analyzed.violations, entries, update);
    baseline::write(&path, entries)?;
    change.warnings = analyzed.warnings;
    change.root_from_cwd = discover::root_from_cwd(&root);
    Ok(change)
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

/// With no `id`, a table of the built-in rules with their family, presets,
/// level with no config and what each flags. With an `id`, that rule's page
/// for a terminal: the docs site's page without its diagram or Markdown
/// syntax, wrapped at one width. Both come styled with ANSI escapes that
/// `anstream` drops off a terminal. Reads no project and no config.
///
/// # Errors
///
/// [`Error::UnknownRule`] when `id` names no built-in rule.
pub fn rule_docs(id: Option<&str>) -> Result<String, Error> {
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
        match (violation.span, violation.members.is_empty()) {
            (Some(_), true) => Scope::Line,
            (None, true) => Scope::File,
            (_, false) => Scope::Tangle,
        }
    }

    /// Asserts that `violation` has no span, or one that starts at a real
    /// column and ends no earlier than it starts.
    fn assert_real_span(violation: &model::Violation) {
        let real = violation.span.is_none_or(|span| {
            span.column >= 1 && (span.end_line, span.end_column) >= (span.line, span.column)
        });
        assert!(
            real,
            "{} has no real span: {:?}",
            violation.rule, violation.span
        );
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
                violation.line(),
                project.display()
            );
            assert_real_span(violation);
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
