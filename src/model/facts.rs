//! The facts discovery and the parsers read from each file, unresolved.
use std::collections::BTreeSet;
use std::iter;

use serde::Serialize;

use super::{Comments, MemberType, Object, Relay, SignalByName, SignalUse};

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
    /// An `.import` file, which holds the uid of the file it imports.
    Import,
}

impl FileKind {
    /// Whether the file is no vertex and only gives the uid of another file.
    pub(crate) const fn gives_uid(self) -> bool {
        matches!(self, Self::Uid | Self::Import)
    }

    /// The kind of the file at `path`, or `None` for a file gdarch doesn't read.
    pub(crate) fn of(path: &str) -> Option<Self> {
        match path.rsplit_once('.')?.1 {
            "gd" => Some(Self::Script),
            "tscn" | "tres" => Some(Self::Scene),
            "uid" => Some(Self::Uid),
            "import" => Some(Self::Import),
            _ => None,
        }
    }
}

/// Whether the file at `path` is a `.tres` resource, which [`FileKind::of`]
/// counts as a [`FileKind::Scene`].
pub(crate) fn is_tres(path: &str) -> bool {
    path.rsplit_once('.')
        .is_some_and(|(_, extension)| extension == "tres")
}

/// The uid a `.uid` file gives: `player.gd.uid` holds the uid of `player.gd`.
#[derive(Debug)]
pub(crate) struct UidFile {
    pub(crate) uid: String,
    /// The file the uid names, not the `.uid` file itself.
    pub(crate) path: String,
}

/// The facts extracted from the project files, unresolved.
#[derive(Debug, Default)]
pub(crate) struct Facts {
    /// One per `.gd` file.
    pub(crate) scripts: Vec<ScriptFacts>,
    /// One per `.tscn` and `.tres` file.
    pub(crate) scenes: Vec<SceneFacts>,
    /// One per `.uid` or `.import` file that names a uid.
    pub(crate) uid_files: Vec<UidFile>,
    /// Every complete `res://` or `uid://` path an `.import` file writes,
    /// such as a model's external material.
    pub(crate) import_paths: Vec<String>,
}

/// A type name that a script gives a value it already has: in `x is Foo`, in
/// `x as Foo` or in a local `var y: Foo = x`.
#[derive(Debug, Clone, Copy, Serialize)]
pub(crate) struct ExistingValueType {
    /// The span of the [`Reference`] the name makes, if any.
    pub(crate) span: Span,
    /// The type name that the declaration of `x` writes, only for a local
    /// `var y: Foo = x`. `port-only-use` passes when it names an adapter.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) declared_as: Option<Span>,
}

/// What one `.gd` file declares and references, unresolved.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ScriptFacts {
    pub(crate) path: String,
    pub(crate) declarations: Vec<Declaration>,
    pub(crate) references: Vec<Reference>,
    pub(crate) node_accesses: Vec<NodeAccess>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) private_accesses: Vec<PrivateAccess>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) signals_by_name: Vec<SignalByName>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) members_by_name: Vec<MemberByName>,
    /// Every signal connection and emit, by property or by name.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) signal_uses: Vec<SignalUse>,
    /// The class member variables whose declaration says what they hold.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) member_types: Vec<MemberType>,
    /// The spans of the names that give a member variable, a parameter or a
    /// return value its type, written or inferred with `:=`. Each span is that
    /// of the [`Reference`] the name makes, if any.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) kept_types: Vec<Span>,
    /// The type names that the script tests, casts or assigns an existing
    /// value to.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) existing_value_types: Vec<ExistingValueType>,
    /// The functions whose whole body is one emit of a signal of the script.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) relays: Vec<Relay>,
    /// Complete `res://` and `uid://` string literals, which
    /// `missing-resource-path` checks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) resource_paths: Vec<ResourcePath>,
    /// Every call expression with a callee an entry can name, which the
    /// `call` matcher reads (SPEC.md §6.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) calls: Vec<Call>,
    /// Every emit of a named signal, as a call whose callee is the signal,
    /// which the `emit` matcher reads (SPEC.md §6.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) emits: Vec<Call>,
    /// Every write of a field, as a call whose callee is the field and whose
    /// span is the one SPEC.md §6.3 gives, which the `write` matcher reads
    /// (SPEC.md §6.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) writes: Vec<Call>,
    /// Every dotted name written where code can name a class, which the
    /// `class` matcher reads (SPEC.md §6.1).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) class_names: Vec<WrittenName>,
    /// The first error gdsyntax found. The facts above are what it recovered.
    pub(crate) parse_error: Option<ParseError>,
    /// What suppressions read, left out of the facts snapshots.
    #[serde(skip)]
    pub(crate) comments: Comments,
}

/// A complete `res://` or `uid://` string as a file writes it, which makes
/// no dependency.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct ResourcePath {
    pub(crate) path: String,
    pub(crate) span: Span,
}

/// A `key = value` property line in a `[node]`, `[sub_resource]` or
/// `[resource]` section, for the `scene_property` matcher (SPEC.md §3.2).
#[derive(Debug, Serialize)]
pub(crate) struct SceneProperty {
    /// The key as Godot stores it, with any quotes removed.
    pub(crate) key: String,
    /// The key to the end of the value.
    pub(crate) span: Span,
}

/// A dotted name written where code can name a class (SPEC.md §3.1): a
/// type, an `extends`, or the name an expression starts with and the names
/// read on it, up to a called one. The `class` matcher tells which part is
/// a class from what the project declares.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct WrittenName {
    /// The names joined by `.`, as `GameLog.Kind.MOVE`.
    pub(crate) text: String,
    /// Where each name sits, in order: one span per `.`-separated name of
    /// `text`.
    pub(crate) spans: Box<[Span]>,
}

/// A call, emit or write as the script writes it (SPEC.md §3.1). The callee
/// of an emit is the signal, and the callee of a write is the field.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Call {
    /// The narrowest `call`, `emit` or `write` entry that matches it, its
    /// baseline key (SPEC.md §6.3): the receiver chain without a leading
    /// `self.`, then the callee. `get_node().play` for `self.get_node("A").play()`.
    pub(crate) key: String,
    /// Each segment of the receiver chain in `key`, outermost first.
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    pub(crate) receiver: Box<[Segment]>,
    /// The whole call, from the receiver to the closing parenthesis. For an
    /// assignment, its target with the indexes, without the value.
    pub(crate) span: Span,
}

/// One segment of a call's receiver chain: what it is and where it ends in
/// the call's key. One string per call, not per segment, keeps the facts small.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) struct Segment {
    pub(crate) kind: SegmentKind,
    /// The byte just past the segment in the key, its `()` included.
    pub(crate) end: usize,
}

/// What a receiver segment is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub(crate) enum SegmentKind {
    /// A name the code doesn't call: `tween` in `tween.play()`.
    Name,
    /// A name the code calls, written with `()` in the key: `get_tree()`.
    Called,
    /// A receiver no entry can write, such as `$Anim`, `%Name`, `a[0]` or
    /// `super`, as written with comments, arguments and the whitespace
    /// between symbols dropped: `get_node()[0]` for `get_node("A") [0]`.
    Written,
}

impl Call {
    /// The name the key ends with: `play` in `get_node().play`.
    pub(crate) fn callee(&self) -> &str {
        let start = self.receiver.last().map_or(0, |segment| segment.end + 1);
        &self.key[start..]
    }

    /// Each receiver segment with its text, outermost first: a name without
    /// its `()`, or the written text.
    pub(crate) fn segments(&self) -> impl Iterator<Item = (SegmentKind, &str)> {
        let ends = self.receiver.iter().map(|segment| segment.end + 1);
        let starts = iter::once(0).chain(ends);
        let segments = self.receiver.iter().zip(starts);
        segments.map(|(segment, start)| (segment.kind, segment.text(&self.key, start)))
    }
}

impl Segment {
    /// The segment's text in `key`, where it starts at `start`: a name
    /// without its `()`, or the written text.
    fn text<'k>(&self, key: &'k str, start: usize) -> &'k str {
        let text = &key[start..self.end];
        match self.kind {
            SegmentKind::Called => text.strip_suffix("()").unwrap_or(text),
            SegmentKind::Name | SegmentKind::Written => text,
        }
    }
}

/// Whether `c` can be part of a name: a letter, a digit or `_`. It uses the
/// Unicode alphanumeric classes, like `config::is_identifier`.
pub(crate) fn is_name_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

/// `bytes` without a leading UTF-8 byte order mark, which Godot skips
/// (`core/string/ustring.cpp`, 4.7-stable, lines 1756-1765; 4.8-stable, lines 1761-1770), so it takes no
/// column.
pub(crate) fn without_bom(bytes: &[u8]) -> &[u8] {
    bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes)
}

/// Whether `text` is a whole `res://` or `uid://` path. A bare `uid://` is
/// a prefix to test for, and a `%` makes the text a format template, so
/// neither names a file. A literal `%` in a real path is not checked.
pub(crate) fn is_resource_path(text: &str) -> bool {
    let named = text
        .strip_prefix("res://")
        .or_else(|| text.strip_prefix("uid://"));
    named.is_some_and(|name| !name.is_empty() && !text.contains('%'))
}

/// Where a token or entry sits in its file: 1-based lines and character
/// columns, the end one past the last character, as ruff's `end_location`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
pub(crate) struct Span {
    pub(crate) line: usize,
    pub(crate) column: usize,
    pub(crate) end_line: usize,
    pub(crate) end_column: usize,
}

#[cfg(test)]
impl Span {
    /// A span at the start of 1-based `line`, for tests that only care about the line.
    pub(crate) const fn on_line(line: usize) -> Self {
        Self {
            line,
            column: 1,
            end_line: line,
            end_column: 1,
        }
    }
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

/// The path of the inner class `name` declared in the class `outer`, as
/// `Outer.Inner`, or `name` for one declared at file level.
pub(crate) fn class_path(outer: Option<&str>, name: &str) -> String {
    outer.map_or_else(|| name.to_string(), |outer| format!("{outer}.{name}"))
}

#[derive(Debug, Clone, Serialize)]
pub(crate) struct Declaration {
    pub(crate) kind: DeclarationKind,
    pub(crate) name: String,
    pub(crate) span: Span,
    /// No leading `_`.
    pub(crate) public: bool,
    /// The inner class it sits in, as `Outer.Inner`, or `None` at file level.
    pub(crate) class: Option<String>,
    /// The string of a `const` that one string literal sets, which a
    /// `load(Class.NAME)` follows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) literal: Option<String>,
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

impl DeclarationKind {
    /// Whether it is a `func` or a `static func`.
    pub(crate) const fn is_method(self) -> bool {
        matches!(self, Self::Func | Self::StaticFunc)
    }

    /// Whether it is a member variable without `@export`.
    pub(crate) const fn is_unexported_var(self) -> bool {
        matches!(self, Self::Var | Self::StaticVar)
    }
}

/// A use of another file, as the file writes it.
#[derive(Debug, Serialize)]
pub(crate) struct Reference {
    pub(crate) mechanism: Mechanism,
    pub(crate) target: Target,
    pub(crate) span: Span,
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
    /// A `load()` or `preload()` argument that names a constant, as
    /// `Class.NAME` or a bare `NAME` that no local hides.
    Constant(String),
    /// Any other argument of a `load()` that is not a string literal.
    Expression,
    /// An `ExtResource("id")` with an id that no `ext_resource` declares.
    Undeclared(String),
    /// An `ext_resource` entry in a scene or resource. Its `path` is
    /// `res://` or relative to the file's folder.
    Resource { uid: Option<String>, path: String },
}

impl Target {
    /// The target as the file writes it. `None` for a `load()` argument that
    /// is neither a string literal nor a constant.
    pub(crate) fn to_written(&self) -> Option<String> {
        match self {
            Self::Path(path) | Self::PathClass { path, .. } | Self::Resource { path, .. } => {
                Some(path.clone())
            }
            Self::Class(name) | Self::Value(name) | Self::Constant(name) => Some(name.clone()),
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
    /// A connection, from the connecting place to the file that declares
    /// the signal and to the file of the handler.
    SignalConnect,
    /// A script's node lookup that resolves to a file in a scene that attaches it.
    NodePath,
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
            Self::SignalConnect => "signal-connect",
            Self::NodePath => "node-path",
        }
    }
}

/// A node lookup in a script, as the script writes it (SPEC.md §3.1).
#[derive(Debug, Clone, Serialize)]
pub(crate) struct NodeAccess {
    pub(crate) kind: NodeAccessKind,
    /// The expression the lookup is called on, whitespace collapsed:
    /// `$Hud` in `$Hud.get_node("Label")`. `None` when `self` is implied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) receiver: Option<String>,
    /// The node path as written, in the syntax `get_node()` takes: `A/B` for
    /// `$A/B`, `$"A/B"` and `get_node("A/B")`, and `%A/B` for `%A/B`. `None`
    /// for a lookup without a literal path, and for every kind that takes no path.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) path: Option<String>,
    /// The whole lookup as written, receiver included, whitespace collapsed.
    pub(crate) text: String,
    pub(crate) span: Span,
    #[serde(skip_serializing_if = "ResultUse::is_value")]
    pub(crate) used_as: ResultUse,
    /// The call that ends the member chain read on the result. `None` when
    /// the chain ends without a call.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) member_call: Option<MemberCall>,
}

/// The call that ends the member chain read on a lookup's result.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MemberCall {
    /// The call as written, whitespace collapsed:
    /// `get_tree().root.add_child(popup)`.
    pub(crate) text: String,
    /// The method the call calls, the last name of the chain: `add_child`,
    /// or `call_deferred` in `get_tree().root.add_child.call_deferred(popup)`.
    pub(crate) method: String,
}

/// What the script does with the node a lookup returns, read from the
/// expression right around the lookup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ResultUse {
    /// Any use the other variants don't cover: stored, passed, cast or returned.
    Value,
    /// Only tested for null or compared: the condition of an `if`, `elif` or
    /// `x if c else y`, or an operand of `not`, `and`, `or`, `==` or `!=`.
    /// Parentheses around the lookup don't count.
    Tested,
    /// A method or property read on it, by name: `remove_child` in
    /// `a.get_parent().remove_child(a)`.
    Member(String),
}

impl ResultUse {
    const fn is_value(&self) -> bool {
        matches!(self, Self::Value)
    }
}

/// How a script looks a node up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NodeAccessKind {
    /// `$Path` or `$"Path"`.
    Dollar,
    /// `%Name`, a scene unique node.
    Unique,
    GetNode,
    GetNodeOrNull,
    HasNode,
    GetParent,
    FindChild,
    FindChildren,
    /// `get_tree().root` or `get_tree().get_root()`.
    TreeRoot,
}

impl NodeAccessKind {
    /// The kind of a call to the method `name`, if it looks a node up.
    pub(crate) fn of_method(name: &str) -> Option<Self> {
        Some(match name {
            "get_node" => Self::GetNode,
            "get_node_or_null" => Self::GetNodeOrNull,
            "has_node" => Self::HasNode,
            "get_parent" => Self::GetParent,
            "find_child" => Self::FindChild,
            "find_children" => Self::FindChildren,
            _ => return None,
        })
    }

    /// Whether the lookup takes a node path: `$`, `%`, `get_node()`,
    /// `get_node_or_null()` and `has_node()`.
    pub(crate) const fn takes_path(self) -> bool {
        matches!(
            self,
            Self::Dollar | Self::Unique | Self::GetNode | Self::GetNodeOrNull | Self::HasNode
        )
    }
}

/// A member with a leading `_` read on another object: `hud._label` or
/// `hud._refresh()`. `self._x` and `super._x()` are no such access.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct PrivateAccess {
    /// The member name, `_label`.
    pub(crate) name: String,
    /// The receiver and the member as written, whitespace collapsed: `hud._label`.
    pub(crate) text: String,
    pub(crate) span: Span,
}

/// A method or property named by a string or `StringName` literal:
/// `call("spawn")`, `$Child.set("visible", v)` or `func f(x): x.call("go")`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MemberByName {
    /// The name the literal holds.
    pub(crate) member: String,
    pub(crate) method: MemberMethod,
    /// What the call is made on, when the script can tell, or the member
    /// chain that `graph` resolves through other scripts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) receiver: Option<Object>,
    /// Whether the call is made on a variable declared with no type: a
    /// parameter, local, loop variable or member variable of the class the
    /// code sits in, whose value is no name or member chain. It matters only
    /// when `receiver` is `None` or doesn't resolve.
    pub(crate) untyped: bool,
    pub(crate) span: Span,
}

/// The `Object` method a [`MemberByName`] call names its member to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum MemberMethod {
    Call,
    Callv,
    CallDeferred,
    Set,
    Get,
}

impl MemberMethod {
    const ALL: [Self; 5] = [
        Self::Call,
        Self::Callv,
        Self::CallDeferred,
        Self::Set,
        Self::Get,
    ];

    /// The method called `name`, if it takes a member name first.
    pub(crate) fn of(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|method| method.name() == name)
    }

    /// The method's name as a script writes it.
    const fn name(self) -> &'static str {
        match self {
            Self::Call => "call",
            Self::Callv => "callv",
            Self::CallDeferred => "call_deferred",
            Self::Set => "set",
            Self::Get => "get",
        }
    }

    /// What the name names: a method for the calls, a property for `set`
    /// and `get`.
    pub(crate) const fn member_kind(self) -> &'static str {
        if self.names_a_method() {
            "method"
        } else {
            "property"
        }
    }

    /// Whether the method names a method to call: `call`, `callv` and
    /// `call_deferred` do, `set` and `get` name a property.
    pub(crate) const fn names_a_method(self) -> bool {
        matches!(self, Self::Call | Self::Callv | Self::CallDeferred)
    }
}

impl std::fmt::Display for MemberMethod {
    /// The method's name as a script writes it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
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
    pub(crate) editable: Vec<Editable>,
    /// `NodePath(...)` property values on nodes.
    pub(crate) node_paths: Vec<NodePathValue>,
    /// Complete `res://` and `uid://` string values in properties, built-in
    /// script code aside, which `missing-resource-path` checks.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) resource_paths: Vec<ResourcePath>,
    /// Every property line of the `[node]`, `[sub_resource]` and
    /// `[resource]` sections, in file order.
    pub(crate) properties: Vec<SceneProperty>,
    /// Every section of a `.tscn`, in file order. Empty for a `.tres`.
    #[serde(skip)]
    pub(crate) sections: Vec<SceneSection>,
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

/// Where a section of a `.tscn` starts, and the node it is about.
#[derive(Debug)]
pub(crate) struct SceneSection {
    /// The line of its header.
    pub(crate) line: usize,
    /// The path from the scene root of the `[node]` itself, the `from` node
    /// of a `[connection]` or the node an `[editable]` names. `None` for any
    /// other section.
    pub(crate) node: Option<String>,
}

/// An `[ext_resource]` entry: a file the scene loads, by `uid` and `path`.
#[derive(Debug, Serialize)]
pub(crate) struct ExtResource {
    pub(crate) id: String,
    pub(crate) uid: Option<String>,
    pub(crate) path: String,
    #[serde(rename = "type")]
    pub(crate) kind: Option<String>,
    pub(crate) span: Span,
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
#[derive(Debug, Clone, Serialize)]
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
    pub(crate) span: Span,
}

impl SceneNode {
    /// The node's path from the scene root, as [`super::node_path`] writes it.
    pub(crate) fn path(&self) -> String {
        super::node_path(self.parent.as_deref(), &self.name)
    }
}

/// An `[editable path=]` entry: Editable Children is on for the instance at `path`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Editable {
    /// The instance's node path from the scene root.
    pub(crate) path: String,
    pub(crate) span: Span,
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
    pub(crate) span: Span,
}

/// A node property set to a `NodePath(...)`, an exported node path.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct NodePathValue {
    /// The node holding the property, as a path from the root: `.` for the root.
    pub(crate) node: String,
    pub(crate) property: String,
    pub(crate) path: String,
    pub(crate) span: Span,
}

/// The project settings file, as a project-relative path.
pub(crate) const PROJECT_GODOT: &str = "project.godot";

/// What `project.godot` declares, unresolved.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ProjectSettings {
    /// Every `[autoload]` entry, in file order.
    pub(crate) autoloads: Vec<Autoload>,
    /// The names of the `[global_group]` entries.
    pub(crate) global_groups: Vec<String>,
    /// `application/run/main_scene`: a `res://` or `uid://` path.
    pub(crate) main_scene: Option<ResourcePath>,
    /// Every complete `res://` or `uid://` path in any setting, such as a
    /// theme or a custom setting that names a scene, then
    /// `res://default_bus_layout.tres` when no setting names the bus layout.
    pub(crate) resource_paths: Vec<String>,
    /// `editor/script/templates_search_path`: the script templates folder, as
    /// a `res://` path.
    pub(crate) templates_search_path: Option<String>,
    /// `application/config/use_hidden_project_data_directory = false`: the
    /// project data folder is `godot/`, not `.godot/`.
    pub(crate) visible_data_folder: bool,
    /// The `config_version` above the first section: `4` in Godot 3, `5`
    /// from Godot 4.0. `None` when it is missing or no number.
    pub(crate) config_version: Option<u32>,
    /// The first `application/config/features` entry that is `<digits>.<digits>`,
    /// as written: the Godot version that last saved the project.
    pub(crate) declared_godot: Option<String>,
    /// The major and minor numbers of `declared_godot`.
    #[serde(skip)]
    pub(crate) declared_godot_number: Option<(u32, u32)>,
}

/// An `[autoload]` entry: `Name="*res://x.gd"`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Autoload {
    pub(crate) name: String,
    /// The `res://` or `uid://` path, without the `*`.
    pub(crate) path: String,
    /// The `*` marker: scripts reach the autoload by its name.
    pub(crate) singleton: bool,
    pub(crate) span: Span,
}

/// The files and folders on disk, beyond the project files.
#[derive(Debug, Default)]
pub(crate) struct OnDisk {
    /// The path of every file and folder the walk reached, of any kind,
    /// excluded or not, but not the hidden ones.
    pub(crate) existing: BTreeSet<String>,
    /// The path of every file and folder that Godot's editor scan skips: a
    /// `.gdignore` folder or a nested project, and what is below it. They are
    /// on disk, but not in `existing`.
    pub(crate) hidden: BTreeSet<String>,
    /// The path of every file the walk reached, excluded or below a
    /// `.gdignore` folder, but not inside a nested project: what a
    /// `[[companion]]` companion can be. It also tells why a project rule's
    /// glob reads nothing.
    pub(crate) files: BTreeSet<String>,
}
