use std::fmt;
use std::path::{Path, PathBuf};

mod model;

/// What a run found.
#[derive(Debug, Default)]
pub struct Report {
    pub summary: Summary,
}

/// The counts on the last line of a text report.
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
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Checks the project at `root`, reporting only what lies inside `focus`.
pub fn check(_root: &Path, _config: Option<&Path>, _focus: &[PathBuf]) -> Result<Report, Error> {
    Ok(Report::default())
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
