//! Signal connections and emits, and the functions that only re-emit a signal.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::node_access::collapsed;
use super::objects::object;
use super::{node_span, token_span};
use crate::model::{Handler, Object, Relay, SignalUse, SignalUseKind};

/// The connection or emit `node` makes, when it is a `connect()`, `emit()`
/// or `emit_signal()` call, or an `await` of a signal.
pub(super) fn signal_use(tree: &SyntaxTree, node: &SyntaxNode) -> Option<SignalUse> {
    if let Some(awaited) = ast::AwaitExpr::cast(node.clone()) {
        return awaited_signal(tree, &awaited);
    }
    let call = ast::CallExpr::cast(node.clone())?;
    let (parsed, method) = parsed_use(tree, &call)?;
    let (receiver, object) = receiver_parts(tree, parsed.base.as_ref());
    Some(SignalUse {
        kind: parsed.kind,
        receiver,
        object,
        signal: parsed.signal,
        span: token_span(tree, &method),
    })
}

/// The signal `awaited` waits for, as a connection with no named handler:
/// the code after the `await` runs when the signal fires. Awaiting a
/// coroutine call reads no signal.
fn awaited_signal(tree: &SyntaxTree, awaited: &ast::AwaitExpr) -> Option<SignalUse> {
    let (base, signal) = signal_of(&awaited.operand()?)?;
    let (receiver, object) = receiver_parts(tree, base.as_ref());
    Some(SignalUse {
        kind: SignalUseKind::Connect(Handler::Other),
        receiver,
        object,
        signal,
        span: node_span(tree, awaited.syntax())?,
    })
}

/// The function `node` declares, with the signal it emits, when its whole
/// body is one emit of a signal of the script.
pub(super) fn relay(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Relay> {
    let func = ast::Func::cast(node.clone())?;
    Some(Relay {
        signal: one_emit(tree, &func.body()?)?,
        function: func.name()?.text().to_string(),
    })
}

/// The signal of the script that `body` emits, when that is all it does.
fn one_emit(tree: &SyntaxTree, body: &ast::Suite) -> Option<String> {
    let mut statements = body.statements();
    let (Some(ast::Stmt::Expr(statement)), None) = (statements.next(), statements.next()) else {
        return None;
    };
    let Some(ast::Expr::Call(call)) = statement.expr() else {
        return None;
    };
    let parsed = parsed_use(tree, &call)?.0;
    let on_self = parsed.base.as_ref().and_then(receiver).is_none();
    (parsed.kind == SignalUseKind::Emit && on_self).then_some(parsed.signal)
}

/// What a call does with a signal, before the line is known.
struct Parsed {
    kind: SignalUseKind,
    /// The expression of the object the signal belongs to, or `None` for
    /// an implied `self`.
    base: Option<ast::Expr>,
    signal: String,
}

/// What `call` does with a signal, and the method's name token. A `connect()` or
/// `emit_signal()` with a string literal first names the signal by it, and
/// any other `connect()` or `emit()` is called on the signal itself.
fn parsed_use(tree: &SyntaxTree, call: &ast::CallExpr) -> Option<(Parsed, SyntaxToken)> {
    let (base, method) = callee(call)?;
    let mut arguments = call.arguments();
    let first = arguments.next();
    let named_signal = first.as_ref().and_then(name_literal);
    let named = |kind, signal| Parsed {
        kind,
        base: base.clone(),
        signal,
    };
    let parsed = match (method.text(), named_signal) {
        ("connect", Some(signal)) => named(connect(tree, arguments.next()), signal),
        ("emit_signal", Some(signal)) => named(SignalUseKind::Emit, signal),
        ("connect", None) => with_signal(connect(tree, first), &base?)?,
        ("emit", _) => with_signal(SignalUseKind::Emit, &base?)?,
        _ => return None,
    };
    Some((parsed, method))
}

/// A connection to the callable `handler`.
fn connect(tree: &SyntaxTree, handler: Option<ast::Expr>) -> SignalUseKind {
    SignalUseKind::Connect(self::handler(tree, handler))
}

/// `kind`, with the object and the name of the signal `expr` reads.
fn with_signal(kind: SignalUseKind, expr: &ast::Expr) -> Option<Parsed> {
    let (base, signal) = signal_of(expr)?;
    Some(Parsed { kind, base, signal })
}

/// The object `call` is made on, if any, and the method's name token.
fn callee(call: &ast::CallExpr) -> Option<(Option<ast::Expr>, SyntaxToken)> {
    match call.callee()? {
        ast::Expr::Name(name) => Some((None, name.name()?)),
        ast::Expr::Attribute(attribute) => Some((attribute.base(), attribute.name()?)),
        _ => None,
    }
}

/// The signal name a string or `StringName` literal `expr` holds.
pub(super) fn name_literal(expr: &ast::Expr) -> Option<String> {
    let ast::Expr::Literal(literal) = expr else {
        return None;
    };
    let token = literal
        .token()
        .filter(|t| matches!(t.kind(), SyntaxKind::STRING | SyntaxKind::STRING_NAME))?;
    gdsyntax::literal::string_value(token.text())
}

/// `expr` as a receiver, whitespace collapsed, or `None` for `self`.
fn receiver(expr: &ast::Expr) -> Option<String> {
    (!matches!(expr, ast::Expr::SelfExpr(_))).then(|| collapsed(expr.syntax()))
}

/// The object `base` names, an implied `self` when `None`: as written,
/// whitespace collapsed and `None` for `self`, and what it is.
fn receiver_parts(tree: &SyntaxTree, base: Option<&ast::Expr>) -> (Option<String>, Option<Object>) {
    base.map_or((None, Some(Object::default())), |base| {
        (receiver(base), object(tree, base))
    })
}

/// The object's expression and the name of the signal `expr` reads: `died`
/// or `$Player.died`.
fn signal_of(expr: &ast::Expr) -> Option<(Option<ast::Expr>, String)> {
    match expr {
        ast::Expr::Name(name) => Some((None, name.name()?.text().to_string())),
        ast::Expr::Attribute(attribute) => Some((
            Some(attribute.base()?),
            attribute.name()?.text().to_string(),
        )),
        _ => None,
    }
}

/// The handler a connection's callable `expr` names. `bind()` and
/// `unbind()` keep the callable they are called on, and a lambda whose
/// whole body is one emit of a signal of the script re-emits it.
fn handler(tree: &SyntaxTree, expr: Option<ast::Expr>) -> Handler {
    match expr {
        Some(ast::Expr::Name(name)) => name.name().map_or(Handler::Other, |name| Handler::Method {
            receiver: None,
            object: Some(Object::default()),
            name: name.text().to_string(),
        }),
        Some(ast::Expr::Attribute(attribute)) => attribute_handler(tree, &attribute),
        Some(ast::Expr::Lambda(lambda)) => lambda
            .body()
            .and_then(|body| one_emit(tree, &body))
            .map_or(Handler::Other, Handler::Emit),
        Some(ast::Expr::Call(call)) => match call.callee() {
            Some(ast::Expr::Attribute(bound)) if is_binding(&bound) => handler(tree, bound.base()),
            _ => Handler::Other,
        },
        _ => Handler::Other,
    }
}

/// Whether `attribute` is a `bind` or `unbind` method.
fn is_binding(attribute: &ast::AttributeExpr) -> bool {
    attribute
        .name()
        .is_some_and(|name| matches!(name.text(), "bind" | "unbind"))
}

/// The handler `attribute` names: an own signal's `emit`, or a method on
/// its base.
fn attribute_handler(tree: &SyntaxTree, attribute: &ast::AttributeExpr) -> Handler {
    let (Some(base), Some(name)) = (attribute.base(), attribute.name()) else {
        return Handler::Other;
    };
    if name.text() != "emit" {
        return Handler::Method {
            receiver: receiver(&base),
            object: object(tree, &base),
            name: name.text().to_string(),
        };
    }
    match signal_of(&base) {
        Some((owner, signal)) if owner.as_ref().and_then(receiver).is_none() => {
            Handler::Emit(signal)
        }
        _ => Handler::Other,
    }
}
