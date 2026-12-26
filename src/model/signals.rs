//! The signal facts of a script: connections, emits and relays, unresolved.
use serde::Serialize;

use super::Span;

/// A `connect()` or `emit_signal()` call whose first argument is a string
/// or `StringName` literal, on any receiver.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SignalByName {
    /// The signal name the literal holds.
    pub(crate) signal: String,
    pub(crate) method: SignalMethod,
    pub(crate) span: Span,
}

/// The method a [`SignalByName`] call names its signal to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SignalMethod {
    Connect,
    EmitSignal,
}

impl SignalMethod {
    /// The method called `name`, if it takes a signal name first.
    pub(crate) fn of(name: &str) -> Option<Self> {
        match name {
            "connect" => Some(Self::Connect),
            "emit_signal" => Some(Self::EmitSignal),
            _ => None,
        }
    }
}

impl std::fmt::Display for SignalMethod {
    /// The method's name as a script writes it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Connect => "connect",
            Self::EmitSignal => "emit_signal",
        })
    }
}

/// A signal connection or emit in a script: `x.died.connect(h)`,
/// `x.connect("died", h)`, `died.emit()` or `emit_signal("died")`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SignalUse {
    pub(crate) kind: SignalUseKind,
    /// The object the signal belongs to, whitespace collapsed: `$Player` in
    /// `$Player.died.connect(h)`. `None` for `self`, written or implied.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) receiver: Option<String>,
    /// What the receiver is, as far as the script tells. `None` when it is
    /// dynamic: an untyped parameter or another call. An index is kept as a
    /// [`Step::Element`], which no connection resolves.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) object: Option<Object>,
    pub(crate) signal: String,
    pub(crate) span: Span,
}

/// An object as a script names it: where it starts, then each member or
/// element read on it in turn. `shortcuts.profile_option_button` starts at
/// the type of `shortcuts` and reads `profile_option_button`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub(crate) struct Object {
    pub(crate) start: Start,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) steps: Vec<Step>,
}

/// One thing a script reads on an [`Object`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    /// The member with this name: `hud` in `game.hud`.
    Member(String),
    /// An element of a collection: `[0]` in `game.huds[0]`.
    Element,
}

/// Where an [`Object`] starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Start {
    /// The object of the class the code sits in: `self`, which a bare
    /// member name is read on. `class` is the inner class, as
    /// `Outer.Inner`, or `None` for the file.
    Own { class: Option<String> },
    /// What a local, a parameter or a value holds.
    Held(Origin),
}

impl Default for Start {
    /// The file's own object.
    fn default() -> Self {
        Self::Own { class: None }
    }
}

/// What a variable's declared type or value says it holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Origin {
    /// An object of the type named `Foo` or `Foo.Inner`: a project class or
    /// an engine one.
    Class(String),
    /// A typed collection: `Array[Foo]`, or `Dictionary[Key, Foo]`.
    Collection {
        /// `Array` or `Dictionary`.
        class: String,
        /// The type of its elements, `Foo`.
        element: String,
    },
    /// The node a lookup finds, by the line and text of its [`NodeAccess`].
    ///
    /// [`NodeAccess`]: crate::model::NodeAccess
    Lookup { line: usize, text: String },
    /// An engine object that a getter such as `get_tree()` returns.
    Engine,
}

impl Origin {
    /// A `Callable`: a method read as a value, a lambda or `Callable(x, "y")`.
    pub(crate) fn callable() -> Self {
        Self::Class("Callable".to_string())
    }
}

/// A class member variable whose declaration says what it holds.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct MemberType {
    /// The inner class it belongs to, as `Outer.Inner`, or `None` for the file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) class: Option<String>,
    pub(crate) name: String,
    pub(crate) origin: Origin,
}

/// Whether a [`SignalUse`] connects or emits its signal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum SignalUseKind {
    /// A connection to the handler it names.
    Connect(Handler),
    Emit,
}

/// The callable a connection runs when the signal fires.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Handler {
    /// A method by name, `_on_died` or `hud.show_death`. `receiver` is the
    /// object it is called on, whitespace collapsed, and `None` for `self`.
    Method {
        #[serde(skip_serializing_if = "Option::is_none")]
        receiver: Option<String>,
        /// What the receiver is, as on [`SignalUse::object`].
        #[serde(skip_serializing_if = "Option::is_none")]
        object: Option<Object>,
        name: String,
    },
    /// The `emit` of one of the script's own signals, `died.emit`.
    Emit(String),
    /// A lambda or any other expression.
    Other,
}

/// A function whose whole body emits one of the script's own signals,
/// `func _on_died(): died.emit()`.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Relay {
    pub(crate) function: String,
    pub(crate) signal: String,
}
