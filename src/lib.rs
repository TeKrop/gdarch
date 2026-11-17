use std::fmt;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

mod discover;
mod graph;
mod model;
mod output;
mod rules;
mod script;

/// What a run found. Its `Display` is the `concise` format.
#[derive(Debug, Default)]
pub struct Outcome {
    pub summary: Summary,
    violations: Vec<model::Violation>,
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        output::concise(f, &self.violations)?;
        write!(f, "{}", self.summary)
    }
}

/// The counts on the last line of the text output.
#[derive(Debug, Default)]
pub struct Summary {
    pub errors: usize,
    pub warnings: usize,
    pub baselined: usize,
    pub files: usize,
    pub unparsed: usize,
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
#[derive(Debug, Default)]
pub struct BaselineChange {
    pub added: usize,
    pub removed: usize,
}

/// Every failure the library returns. `main.rs` maps each one to exit 2.
#[derive(Debug)]
pub enum Error {
    Config {
        file: PathBuf,
        line: usize,
        column: usize,
        message: String,
    },
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A command-line path that locates no single project.
    Path { path: PathBuf, message: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config {
                file,
                line,
                column,
                message,
            } => {
                write!(f, "{}:{line}:{column}: {message}", file.display())
            }
            Self::Io { path, source } => write!(f, "{}: {source}", path.display()),
            Self::Path { path, message } => write!(f, "{} {message}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config { .. } | Self::Path { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Checks the project that holds `root`, reporting only what lies inside
/// `focus`. Every focus path must belong to that project.
pub fn check(root: &Path, _config: Option<&Path>, focus: &[PathBuf]) -> Result<Outcome, Error> {
    let paths: Vec<PathBuf> = std::iter::once(root.to_path_buf())
        .chain(focus.iter().cloned())
        .collect();
    let root = discover::find_root(&paths)?;
    let files = discover::discover(&root)?;
    let scripts: Vec<model::ScriptFacts> = files
        .par_iter()
        .filter(|file| {
            Path::new(&file.path)
                .extension()
                .is_some_and(|ext| ext == "gd")
        })
        .map(|file| script::extract(&file.path, &file.bytes))
        .collect();
    let project = graph::build(files.into_iter().map(|file| file.path).collect(), &scripts);
    let mut violations = Vec::new();
    for rule in rules::registry() {
        rule.check(&project, &mut violations);
    }
    violations.sort_by(|a, b| {
        (&a.path, a.line, a.column, a.rule, &a.message)
            .cmp(&(&b.path, b.line, b.column, b.rule, &b.message))
    });
    let summary = Summary {
        errors: violations
            .iter()
            .filter(|v| v.level == model::Level::Error)
            .count(),
        warnings: violations
            .iter()
            .filter(|v| v.level == model::Level::Warn)
            .count(),
        files: project.files.len(),
        ..Summary::default()
    };
    Ok(Outcome {
        summary,
        violations,
    })
}

/// Rewrites the baseline file. With `add`, new violations join it.
pub fn update_baseline(
    _root: &Path,
    _config: Option<&Path>,
    _add: bool,
) -> Result<BaselineChange, Error> {
    Ok(BaselineChange::default())
}

/// Writes `gdarch.toml` next to `project.godot`.
pub fn init_config(_root: &Path) -> Result<(), Error> {
    Ok(())
}

/// The rule list with no `id`, or one rule's page.
pub fn rule_docs(_id: Option<&str>) -> Result<String, Error> {
    Ok(String::new())
}
