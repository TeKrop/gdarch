//! Every fact type, and the library's `Error`. This module imports nothing
//! from the crate.
use std::cmp::Ordering;
use std::fmt;
use std::path::PathBuf;

use serde::Serialize;

/// A project file as discovery read it.
#[derive(Debug)]
pub(crate) struct SourceFile {
    /// Relative to the project root, with `/` and no `res://`.
    pub(crate) path: String,
    pub(crate) bytes: Vec<u8>,
}

/// What one `.gd` file declares and references, unresolved.
#[derive(Debug, Serialize)]
pub(crate) struct ScriptFacts {
    pub(crate) path: String,
    pub(crate) declarations: Vec<Declaration>,
    pub(crate) references: Vec<Reference>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Declaration {
    pub(crate) kind: DeclarationKind,
    pub(crate) name: String,
    pub(crate) line: usize,
    /// No leading `_`.
    pub(crate) public: bool,
    /// The inner class it sits in, as `Outer.Inner`, or `None` at file level.
    pub(crate) class: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DeclarationKind {
    ClassName,
    Class,
    Func,
    StaticFunc,
    Var,
    ExportVar,
    StaticVar,
    Const,
    Enum,
    Signal,
}

/// A use of another file, as the file writes it.
#[derive(Debug, Serialize)]
pub(crate) struct Reference {
    pub(crate) mechanism: Mechanism,
    pub(crate) target: Target,
    pub(crate) line: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    /// A path as written: `res://`, `uid://` or relative to the file's folder.
    Path(String),
    /// A class name that no scope in the file declares.
    Class(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mechanism {
    Extends,
    ClassRef,
    Preload,
    Load,
}

impl Mechanism {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Extends => "extends",
            Self::ClassRef => "class-ref",
            Self::Preload => "preload",
            Self::Load => "load",
        }
    }
}

/// How sure gdarch is that a dependency exists. Code `signal-connect` and
/// `node-path` add `inferred`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Confidence {
    Certain,
}

/// One occurrence of a project file using another.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Dependency {
    pub(crate) from: String,
    pub(crate) line: usize,
    pub(crate) to: String,
    pub(crate) mechanism: Mechanism,
    pub(crate) confidence: Confidence,
}

/// The analyzed project that every rule reads.
#[derive(Debug, Default)]
pub(crate) struct Project {
    /// Every project file, sorted.
    pub(crate) files: Vec<String>,
    /// Every resolved dependency, sorted, every occurrence kept.
    pub(crate) dependencies: Vec<Dependency>,
    /// Each tangle's member files, sorted, and the tangles sorted by first member.
    pub(crate) tangles: Vec<Vec<String>>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Level {
    #[expect(dead_code, reason = "config sets warn levels (#46)")]
    Warn,
    #[default]
    Error,
}

/// One place where a rule's check fails.
#[derive(Debug, Default)]
pub(crate) struct Violation {
    pub(crate) rule: &'static str,
    // shortcut: always `Error`, every rule runs at `recommended`'s level until config sets levels (#46).
    pub(crate) level: Level,
    pub(crate) path: String,
    pub(crate) line: Option<usize>,
    pub(crate) column: Option<usize>,
    pub(crate) message: String,
    /// The baseline entries this violation needs, each a `(path, key)` pair
    /// (SPEC.md §9.2). Most rules set one at `path`. A tangle sets one per
    /// inner file pair, from-file and to-file.
    #[expect(dead_code, reason = "the baseline reads keys (#66)")]
    pub(crate) key: Vec<(String, String)>,
    /// A tangle's member files, sorted. Empty for any other violation.
    pub(crate) members: Vec<String>,
    /// Other places the violation points to. For a tangle, every dependency
    /// inside it, sorted.
    pub(crate) related: Vec<Related>,
}

impl Violation {
    /// The report order: path, line, column, rule, then message.
    pub(crate) fn cmp_report_order(&self, other: &Self) -> Ordering {
        (&self.path, self.line, self.column, self.rule, &self.message).cmp(&(
            &other.path,
            other.line,
            other.column,
            other.rule,
            &other.message,
        ))
    }
}

#[derive(Debug)]
pub(crate) struct Related {
    pub(crate) path: String,
    pub(crate) line: usize,
    /// The file a related dependency points to.
    pub(crate) to: Option<String>,
    pub(crate) note: String,
}

/// Every failure the library returns. `main.rs` maps each one to exit 2.
#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// `gdarch.toml` is invalid at a position.
    Config {
        /// The config file, as given or found.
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
}

/// Why a command-line path locates no single project.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum PathProblem {
    /// The path doesn't exist.
    Missing,
    /// No folder at or above the path holds a `project.godot`.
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
            Self::NoProject => f.write_str("is in no folder with a project.godot"),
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
            Self::Path { path, problem } => write!(f, "{} {problem}", path.display()),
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
