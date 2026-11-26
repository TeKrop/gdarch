//! Every fact type, and the library's `Error`. This module imports nothing
//! from the crate.
mod analysis;
mod error;
mod facts;
mod node_path;
mod violation;

pub(crate) use analysis::{
    ClassDepth, Confidence, Dependency, InheritedScene, MissingPath, Project, Scene, Script,
    Unresolved, is_external, is_imported,
};
pub use error::{Error, PathProblem, Position, Warning};
pub(crate) use facts::{
    Autoload, Connection, Declaration, DeclarationKind, Editable, ExtResource, FileKind, Mechanism,
    NodeAccess, NodeAccessKind, NodePathValue, PROJECT_GODOT, ParseError, PrivateAccess,
    ProjectSettings, Reference, ResourcePath, ResultUse, SceneFacts, SceneNode, ScriptFacts,
    ScriptValue, SignalByName, SignalMethod, SourceFile, SubResource, Target, UidFile, class_path,
    is_resource_path,
};
pub(crate) use node_path::{node_path, walk, without_property};
pub use violation::Summary;
pub(crate) use violation::{Level, MemberKind, Related, Violation, is_inside};
