//! The library's `Error` and `Warning`, and the types they carry.
use std::fmt;
use std::path::PathBuf;

/// Every failure the library returns. `main.rs` maps each one to exit 2.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// `gdarch.toml`, or an inline allow in a script, is invalid at a position.
    Config {
        /// The config file, as given or found, or the script by project path.
        file: PathBuf,
        /// 1-based.
        line: usize,
        /// 1-based.
        column: usize,
        /// What is wrong, naming the key or value.
        message: String,
    },
    /// Reading or writing a file failed.
    Io {
        /// The file or folder the operation touched.
        path: PathBuf,
        /// The cause from the OS.
        source: std::io::Error,
    },
    /// A command-line path that locates no single project.
    Path {
        /// The path as given.
        path: PathBuf,
        /// Why it locates no single project.
        problem: PathProblem,
    },
    /// The project's `project.godot` has a `config_version` below 5: a
    /// Godot 3 project, which gdarch doesn't check.
    Godot3 {
        /// The `project.godot` file, as found.
        path: PathBuf,
    },
    /// `gdarch rule` got an ID that names no built-in rule.
    UnknownRule {
        /// The ID as given.
        id: String,
    },
    /// A `--error`, `--warn` or `--ignore` flag names no built-in or project rule.
    UnknownRuleFlag {
        /// The flag as given, as in `--ignore overloaded-scriptt`.
        flag: String,
    },
}

/// A problem that doesn't stop the run or change the exit code: one in the
/// config file, an inline allow that is malformed or covers nothing, a focus
/// path that is no project file, or a project that holds no file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Warning {
    /// The config file, as given or found, the script of an allow by project
    /// path, or the focus path as given.
    pub path: PathBuf,
    /// Whether `path` is a project path, such as a script's, rather than a
    /// path as given or found. Only a project path needs the root from the
    /// cwd before it to open the file.
    pub is_project_path: bool,
    /// Where in the file. `None` for a focus path.
    pub position: Option<Position>,
    /// What is wrong, naming the key or value.
    pub message: String,
}

/// A place in a text file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Position {
    /// 1-based.
    pub line: usize,
    /// 1-based.
    pub column: usize,
}

impl Warning {
    /// The warning's text, with `root_from_cwd` before its path when that is
    /// a project path.
    #[must_use]
    pub fn display_from(&self, root_from_cwd: &str) -> String {
        let Self {
            path,
            is_project_path,
            position,
            message,
        } = self;
        let prefix = if *is_project_path { root_from_cwd } else { "" };
        let path = format!("{prefix}{}", path.display());
        match position {
            Some(Position { line, column }) => format!("{path}:{line}:{column}: {message}"),
            // Reads as one sentence, like `Error::Path`.
            None => format!("{path} {message}"),
        }
    }
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display_from(""))
    }
}

/// Why a command-line path locates no single project.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathProblem {
    /// The path doesn't exist.
    Missing,
    /// No folder at or above the path holds a `project.godot`. [`Error`]
    /// words this case itself, naming the path first, so this text shows
    /// only when the problem is printed alone.
    NoProject,
    /// The path lies in another project than the first path given.
    OtherProject {
        /// The first path given, which set the project.
        first: PathBuf,
    },
}

impl fmt::Display for PathProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing => f.write_str("does not exist"),
            Self::NoProject => f.write_str("holds no project.godot, and no folder above it does"),
            Self::OtherProject { first } => {
                write!(f, "belongs to a different project than {}", first.display())
            }
        }
    }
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
            Self::Path {
                path,
                problem: PathProblem::NoProject,
            } => write!(
                f,
                "no project.godot in {} or any folder above it",
                path.display()
            ),
            Self::Path { path, problem } => write!(f, "{} {problem}", path.display()),
            Self::Godot3 { path } => write!(
                f,
                "{} is a Godot 3 project; gdarch supports {} and later",
                path.display(),
                crate::GodotVersion::oldest()
            ),
            Self::UnknownRule { id } => {
                write!(
                    f,
                    "no built-in rule is called `{id}`, `gdarch rule` lists them"
                )
            }
            Self::UnknownRuleFlag { flag } => {
                write!(f, "`{flag}` names no built-in or project rule")
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config { .. }
            | Self::Path { .. }
            | Self::Godot3 { .. }
            | Self::UnknownRule { .. }
            | Self::UnknownRuleFlag { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}
