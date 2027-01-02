//! Every fact type, and the library's `Error`. This module imports only
//! `GodotVersion` from `engine`.
mod analysis;
mod baseline;
mod comments;
mod error;
mod facts;
mod node_path;
mod signals;
mod violation;

pub(crate) use analysis::{
    ClassDepth, Confidence, Dependency, InheritedScene, ListedFiles, Load, MissingPath, Project,
    Reach, Scene, SignalFlow, Tangles, TargetGodot, Unresolved, Uses, is_external, is_imported,
    shortest_cycle,
};
pub(crate) use baseline::{Amount, BaselineEntry, STALE_RULE, StaleEntry, allows_found};
pub(crate) use comments::{Comment, Comments};
pub use error::{Error, PathProblem, Position, Warning};
pub(crate) use facts::{
    Autoload, Call, Connection, Declaration, DeclarationKind, Editable, ExistingValueType,
    ExtResource, Facts, FileKind, Mechanism, MemberByName, MemberCall, MemberMethod, NodeAccess,
    NodeAccessKind, NodePathValue, OnDisk, PROJECT_GODOT, ParseError, PrivateAccess,
    ProjectSettings, Reference, ResourcePath, ResultUse, SceneFacts, SceneNode, SceneProperty,
    SceneSection, ScriptFacts, ScriptValue, Segment, SegmentKind, SourceFile, Span, SubResource,
    Target, UidFile, WrittenName, class_path, is_name_char, is_resource_path, is_tres, without_bom,
};
pub(crate) use node_path::{node_path, walk, without_property};
pub(crate) use signals::{
    Handler, MemberType, Object, Origin, Relay, SignalByName, SignalMethod, SignalUse,
    SignalUseKind, Start, Step,
};
pub(crate) use violation::{
    Family, MemberKind, MemberPair, Related, RuleInfo, RuleOrigin, Violation, in_focus, is_inside,
};
pub use violation::{Level, Summary};
