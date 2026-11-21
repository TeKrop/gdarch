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
    pub(crate) kind: FileKind,
    pub(crate) bytes: Vec<u8>,
}

/// The kind of a file gdarch reads, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    /// A `.gd` script.
    Script,
    /// A `.tscn` scene or a `.tres` resource, which share one text format.
    Scene,
    /// A `.uid` file, which holds the uid of the file it sits next to.
    Uid,
}

impl FileKind {
    /// The kind of the file at `path`, or `None` for a file gdarch doesn't read.
    pub(crate) fn of(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "gd" => Some(Self::Script),
            "tscn" | "tres" => Some(Self::Scene),
            "uid" => Some(Self::Uid),
            _ => None,
        }
    }
}

/// The uid a `.uid` file gives: `player.gd.uid` holds the uid of `player.gd`.
#[derive(Debug)]
pub(crate) struct UidFile {
    pub(crate) uid: String,
    /// The file the uid names, not the `.uid` file itself.
    pub(crate) path: String,
}

/// What one `.gd` file declares and references, unresolved.
#[derive(Debug, Serialize)]
pub(crate) struct ScriptFacts {
    pub(crate) path: String,
    pub(crate) declarations: Vec<Declaration>,
    pub(crate) references: Vec<Reference>,
    /// The first error gdsyntax found. The facts above are what it recovered.
    pub(crate) parse_error: Option<ParseError>,
}

/// Where and why a file first failed to parse.
#[derive(Debug, Serialize)]
pub(crate) struct ParseError {
    /// 1-based.
    pub(crate) line: usize,
    /// 1-based.
    pub(crate) column: usize,
    pub(crate) message: String,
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
    /// The inner class it sits in, as `Outer.Inner`, or `None` at file level
    /// and in scenes. An inner class's own `extends` sits in that class.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) class: Option<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Target {
    /// A path as written: `res://`, `uid://` or relative to the file's folder.
    Path(String),
    /// A name in type position that no scope in the file declares: an
    /// `extends` target, a type hint, or the type after `is` or `as`. An
    /// `extends` keeps every part of a dotted name, as in `Outer.Inner`.
    Class(String),
    /// Any other name that no scope in the file declares, used as a value:
    /// `Board.new()`, `foo(Board)`, `position`. It may name a class, an
    /// autoload, an inherited member or a global name.
    Value(String),
    /// An inner class of the script at a path, as in `extends
    /// "res://x.gd".Inner`. `class` keeps every part after the path.
    PathClass { path: String, class: String },
    /// The argument of a `load()` that is not a string literal.
    Expression,
    /// An `ExtResource("id")` with an id that no `ext_resource` declares.
    Undeclared(String),
    /// An `ext_resource` entry in a scene or resource. Its `path` is
    /// `res://` or relative to the file's folder.
    Resource { uid: Option<String>, path: String },
}

impl Target {
    /// The target as the file writes it. `None` for a `load()` argument that
    /// is not a string literal.
    pub(crate) fn to_written(&self) -> Option<String> {
        match self {
            Self::Path(path) | Self::PathClass { path, .. } | Self::Resource { path, .. } => {
                Some(path.clone())
            }
            Self::Class(name) | Self::Value(name) => Some(name.clone()),
            Self::Undeclared(id) => Some(format!("ExtResource(\"{id}\")")),
            Self::Expression => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Mechanism {
    Extends,
    ClassRef,
    Preload,
    Load,
    Autoload,
    Attaches,
    Instances,
    ResourceRef,
}

impl Mechanism {
    pub(crate) const fn as_str(self) -> &'static str {
        match self {
            Self::Extends => "extends",
            Self::ClassRef => "class-ref",
            Self::Preload => "preload",
            Self::Load => "load",
            Self::Autoload => "autoload",
            Self::Attaches => "attaches",
            Self::Instances => "instances",
            Self::ResourceRef => "resource-ref",
        }
    }
}

/// What one `.tscn` or `.tres` file holds, unresolved.
#[derive(Debug, Default, Serialize)]
pub(crate) struct SceneFacts {
    pub(crate) path: String,
    /// The `uid` in the file's own header.
    pub(crate) uid: Option<String>,
    pub(crate) ext_resources: Vec<ExtResource>,
    pub(crate) sub_resources: Vec<SubResource>,
    /// Root first, in file order.
    pub(crate) nodes: Vec<SceneNode>,
    /// The `script` of a `.tres` file's `[resource]` section.
    pub(crate) script: Option<ScriptValue>,
    pub(crate) connections: Vec<Connection>,
    /// The node paths of `[editable path=]` entries.
    pub(crate) editable: Vec<String>,
    /// `NodePath(...)` property values on nodes.
    pub(crate) node_paths: Vec<NodePathValue>,
    /// The root node instances another scene.
    pub(crate) inherited: bool,
    /// The first syntax error. A broken section is skipped up to the next
    /// `[` line, and the facts hold the rest.
    pub(crate) parse_error: Option<ParseError>,
    /// `attaches` for each `script`, `instances` for each `instance=` and
    /// `instance_placeholder=`, and
    /// `resource-ref` for every other `ExtResource(...)` in a property, of
    /// any file type: `graph` keeps only scenes and resources.
    pub(crate) references: Vec<Reference>,
}

impl SceneFacts {
    /// The `ext_resource` entry with `id`.
    pub(crate) fn ext_resource(&self, id: &str) -> Option<&ExtResource> {
        self.ext_resources.iter().find(|entry| entry.id == id)
    }
}

/// An `[ext_resource]` entry: a file the scene loads, by `uid` and `path`.
#[derive(Debug, Serialize)]
pub(crate) struct ExtResource {
    pub(crate) id: String,
    pub(crate) uid: Option<String>,
    pub(crate) path: String,
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    pub(crate) line: usize,
}

/// A `[sub_resource]` entry: a resource stored inside the file.
#[derive(Debug, Serialize)]
pub(crate) struct SubResource {
    pub(crate) id: String,
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    pub(crate) line: usize,
    pub(crate) script: Option<ScriptValue>,
    /// `script/source`: the code of a built-in script.
    pub(crate) source: Option<String>,
}

/// A `script` value: `ExtResource("id")`, `SubResource("id")` or `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ScriptValue {
    Ext(String),
    Sub(String),
    /// `script = null`: clears the script an inherited scene's root would get.
    Null,
}

/// A `[node]` entry of the scene tree.
#[derive(Debug, Serialize)]
pub(crate) struct SceneNode {
    pub(crate) name: String,
    /// As written: `None` for the root, `.` for its children.
    pub(crate) parent: Option<String>,
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    /// The `ext_resource` id of `instance=ExtResource(...)`.
    pub(crate) instance: Option<String>,
    pub(crate) groups: Vec<String>,
    pub(crate) unique_name: bool,
    pub(crate) script: Option<ScriptValue>,
    pub(crate) line: usize,
}

/// A `[connection]` entry: a signal the scene connects in the editor.
#[derive(Debug, Serialize)]
pub(crate) struct Connection {
    pub(crate) signal: String,
    pub(crate) from: String,
    pub(crate) to: String,
    pub(crate) method: String,
    pub(crate) flags: Option<u32>,
    /// How many values `binds=[...]` holds.
    pub(crate) binds: usize,
    pub(crate) unbinds: Option<u32>,
    pub(crate) line: usize,
}

/// A node property set to a `NodePath(...)`, an exported node path.
#[derive(Debug, Serialize)]
pub(crate) struct NodePathValue {
    /// The node holding the property, as a path from the root: `.` for the root.
    pub(crate) node: String,
    pub(crate) property: String,
    pub(crate) path: String,
    pub(crate) line: usize,
}

/// What `project.godot` declares, unresolved.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ProjectSettings {
    /// Every `[autoload]` entry, in file order.
    pub(crate) autoloads: Vec<Autoload>,
    /// The names of the `[global_group]` entries.
    pub(crate) global_groups: Vec<String>,
    /// `application/run/main_scene`: a `res://` or `uid://` path.
    pub(crate) main_scene: Option<String>,
}

/// An `[autoload]` entry: `Name="*res://x.gd"`.
#[derive(Debug, Serialize)]
pub(crate) struct Autoload {
    pub(crate) name: String,
    /// The `res://` or `uid://` path, without the `*`.
    pub(crate) path: String,
    /// The `*` marker: scripts reach the autoload by its name.
    pub(crate) singleton: bool,
    pub(crate) line: usize,
}

/// A file under `addons/`: rules count dependencies into it but never flag it.
pub(crate) fn is_external(path: &str) -> bool {
    path.starts_with("addons/")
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

/// A reference gdarch can't resolve (SPEC.md §4.4).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Unresolved {
    pub(crate) from: String,
    pub(crate) line: usize,
    pub(crate) mechanism: Mechanism,
    /// As the file writes it. `None` for a `load()` argument that is not a
    /// string literal.
    pub(crate) target: Option<String>,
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
    /// Every reference that names a class, file or `ext_resource` gdarch
    /// can't find, or `load()`s a path that is no literal, sorted.
    pub(crate) unresolved: Vec<Unresolved>,
    /// One per `class_name` or uid that an earlier file in path order
    /// already declares.
    pub(crate) warnings: Vec<Warning>,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(
    test,
    derive(schemars::JsonSchema),
    schemars(rename_all = "snake_case")
)]
pub(crate) enum Level {
    Warn,
    #[default]
    Error,
}

impl Level {
    /// The word `[rules]` and presets write for the level.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
        }
    }

    /// The word the text formats print, and the GitHub annotation command.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warning",
        }
    }
}

/// One place where a rule's check fails.
#[derive(Debug, Default)]
pub(crate) struct Violation {
    pub(crate) rule: &'static str,
    /// The engine sets it from the level config resolved for the rule.
    pub(crate) level: Level,
    pub(crate) path: String,
    pub(crate) line: Option<usize>,
    pub(crate) column: Option<usize>,
    pub(crate) message: String,
    /// The baseline entries this violation needs, each a `(path, key)` pair
    /// (SPEC.md §9.2). Most rules set one at `path`. A tangle sets one per
    /// inner file pair, from-file and to-file.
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

    /// Whether the violation's path or a related path lies inside `focus`,
    /// project paths to files or folders. An empty `focus` is the whole project.
    pub(crate) fn touches(&self, focus: &[String]) -> bool {
        let related = self.related.iter().map(|related| related.path.as_str());
        let mut paths = std::iter::once(self.path.as_str()).chain(related);
        focus.is_empty()
            || paths.any(|path| {
                let mut focus_paths = focus.iter();
                focus_paths.any(|focus_path| is_inside(path, focus_path))
            })
    }
}

/// Whether the project path `path` is `focus` or lies in the folder `focus`.
/// The empty `focus` is the root, which holds every path.
pub(crate) fn is_inside(path: &str, focus: &str) -> bool {
    focus.is_empty()
        || path
            .strip_prefix(focus)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[derive(Debug, Default)]
pub(crate) struct Related {
    pub(crate) path: String,
    pub(crate) line: usize,
    /// The file a related dependency points to. Reporters print it before
    /// `note`, which then holds only the mechanism.
    pub(crate) to: Option<String>,
    pub(crate) note: String,
}

/// The counts the two summary lines of the text output print, and the
/// `summary` of the `json` document.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(schemars::JsonSchema))]
#[non_exhaustive]
pub struct Summary {
    /// Reported violations at `error` level.
    pub errors: usize,
    /// Reported violations at `warn` level.
    pub warnings: usize,
    /// Violations the baseline hides.
    pub baselined: usize,
    /// Project files analyzed: the sum of `gd`, `tscn` and `tres`.
    pub files: usize,
    /// `.gd` scripts analyzed.
    pub gd: usize,
    /// `.tscn` scenes analyzed.
    pub tscn: usize,
    /// `.tres` resources analyzed.
    pub tres: usize,
    /// Scripts, scenes and resources that failed to parse, whose facts are partial.
    pub unparsed: usize,
    /// References whose target gdarch couldn't resolve.
    pub unresolved: usize,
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
    /// `gdarch rule` got an ID that names no built-in rule.
    UnknownRule {
        /// The ID as given.
        id: String,
    },
}

/// A problem that doesn't stop the run or change the exit code: one in the
/// config file, or a focus path that is no project file.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Warning {
    /// The config file, as given or found, or the focus path as given.
    pub path: PathBuf,
    /// Where in the config file. `None` for a focus path.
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

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            path,
            position,
            message,
        } = self;
        let path = path.display();
        match position {
            Some(Position { line, column }) => write!(f, "{path}:{line}:{column}: {message}"),
            // Reads as one sentence, like `Error::Path`.
            None => write!(f, "{path} {message}"),
        }
    }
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
            Self::UnknownRule { id } => {
                write!(
                    f,
                    "no built-in rule is called `{id}`, `gdarch rule` lists them"
                )
            }
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Config { .. } | Self::Path { .. } | Self::UnknownRule { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_external_matches_only_the_root_addons_folder() {
        assert!(is_external("addons/dialog/dialog.gd"));
        assert!(!is_external("game/addons/dialog.gd"));
        assert!(!is_external("addons.gd"));
        assert!(!is_external("addons_old/dialog.gd"));
    }

    #[test]
    fn a_violation_touches_the_focus_through_its_path_or_a_related_path() {
        let violation = Violation {
            path: "game/board.gd".to_string(),
            related: vec![Related {
                path: "ui/hud.gd".to_string(),
                ..Related::default()
            }],
            ..Violation::default()
        };
        let touches = |focus: &[&str]| {
            let focus: Vec<String> = focus.iter().map(ToString::to_string).collect();
            violation.touches(&focus)
        };
        assert!(touches(&[]), "no focus is the whole project");
        assert!(touches(&[""]), "the root is the whole project");
        assert!(touches(&["game/board.gd"]));
        assert!(touches(&["game"]));
        assert!(touches(&["ui"]), "a related path counts");
        assert!(touches(&["other.gd", "ui/hud.gd"]));
        assert!(!touches(&["game/b"]), "a focus path ends at a `/`");
        assert!(!touches(&["game/board"]));
        assert!(!touches(&["other.gd"]));
    }
}
