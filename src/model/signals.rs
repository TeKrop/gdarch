//! The signal facts of a script: connections, emits and relays, unresolved.
use serde::Serialize;

/// A `connect()` or `emit_signal()` call whose first argument is a string
/// or `StringName` literal, on any receiver.
#[derive(Debug, Clone, Serialize)]
pub(crate) struct SignalByName {
    /// The signal name the literal holds.
    pub(crate) signal: String,
    pub(crate) method: SignalMethod,
    pub(crate) line: usize,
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
    pub(crate) signal: String,
    pub(crate) line: usize,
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
