//! Signal connections and emits, and the functions that only re-emit a signal.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::line;
use super::node_access::collapsed;
use crate::model::{Handler, Relay, SignalUse, SignalUseKind};

/// The connection or emit `node` makes, when it is a `connect()`, `emit()`
/// or `emit_signal()` call.
pub(super) fn signal_use(tree: &SyntaxTree, node: &SyntaxNode) -> Option<SignalUse> {
    let call = ast::CallExpr::cast(node.clone())?;
    let (kind, receiver, signal, method) = parsed_use(&call)?;
    Some(SignalUse {
        kind,
        receiver,
        signal,
        line: line(tree, &method),
    })
}

/// The function `node` declares, with the signal it emits, when its whole
/// body is one emit of a signal of the script.
pub(super) fn relay(node: &SyntaxNode) -> Option<Relay> {
    let func = ast::Func::cast(node.clone())?;
    Some(Relay {
        signal: one_emit(&func.body()?)?,
        function: func.name()?.text().to_string(),
    })
}

/// The signal of the script that `body` emits, when that is all it does.
fn one_emit(body: &ast::Suite) -> Option<String> {
    let mut statements = body.statements();
    let (Some(ast::Stmt::Expr(statement)), None) = (statements.next(), statements.next()) else {
        return None;
    };
    let Some(ast::Expr::Call(call)) = statement.expr() else {
        return None;
    };
    match parsed_use(&call)? {
        (SignalUseKind::Emit, None, signal, _) => Some(signal),
        _ => None,
    }
}

/// What `call` does with a signal: its kind, the receiver of the signal,
/// the signal's name and the method's name token. A `connect()` or
/// `emit_signal()` with a string literal first names the signal by it, and
/// any other `connect()` or `emit()` is called on the signal itself.
fn parsed_use(
    call: &ast::CallExpr,
) -> Option<(SignalUseKind, Option<String>, String, SyntaxToken)> {
    let (base, method) = callee(call)?;
    let mut arguments = call.arguments();
    let first = arguments.next();
    let named = first.as_ref().and_then(name_literal);
    let on_object = base.as_ref().and_then(receiver);
    let (kind, receiver, signal) = match (method.text(), named) {
        ("connect", Some(signal)) => (connect(arguments.next()), on_object, signal),
        ("emit_signal", Some(signal)) => (SignalUseKind::Emit, on_object, signal),
        ("connect", None) => with_signal(connect(first), &base?)?,
        ("emit", _) => with_signal(SignalUseKind::Emit, &base?)?,
        _ => return None,
    };
    Some((kind, receiver, signal, method))
}

/// A connection to the callable `handler`.
fn connect(handler: Option<ast::Expr>) -> SignalUseKind {
    SignalUseKind::Connect(self::handler(handler))
}

/// `kind`, with the receiver and the name of the signal `expr` reads.
fn with_signal(
    kind: SignalUseKind,
    expr: &ast::Expr,
) -> Option<(SignalUseKind, Option<String>, String)> {
    let (receiver, signal) = signal_of(expr)?;
    Some((kind, receiver, signal))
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

/// The receiver and name of the signal `expr` reads: `died` or `$Player.died`.
fn signal_of(expr: &ast::Expr) -> Option<(Option<String>, String)> {
    match expr {
        ast::Expr::Name(name) => Some((None, name.name()?.text().to_string())),
        ast::Expr::Attribute(attribute) => Some((
            receiver(&attribute.base()?),
            attribute.name()?.text().to_string(),
        )),
        _ => None,
    }
}

/// The handler a connection's callable `expr` names. `bind()` and
/// `unbind()` keep the callable they are called on, and a lambda whose
/// whole body is one emit of a signal of the script re-emits it.
fn handler(expr: Option<ast::Expr>) -> Handler {
    match expr {
        Some(ast::Expr::Name(name)) => name.name().map_or(Handler::Other, |name| Handler::Method {
            receiver: None,
            name: name.text().to_string(),
        }),
        Some(ast::Expr::Attribute(attribute)) => attribute_handler(&attribute),
        Some(ast::Expr::Lambda(lambda)) => lambda
            .body()
            .and_then(|body| one_emit(&body))
            .map_or(Handler::Other, Handler::Emit),
        Some(ast::Expr::Call(call)) => match call.callee() {
            Some(ast::Expr::Attribute(bound)) if is_binding(&bound) => handler(bound.base()),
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
fn attribute_handler(attribute: &ast::AttributeExpr) -> Handler {
    let (Some(base), Some(name)) = (attribute.base(), attribute.name()) else {
        return Handler::Other;
    };
    if name.text() != "emit" {
        return Handler::Method {
            receiver: receiver(&base),
            name: name.text().to_string(),
        };
    }
    match signal_of(&base) {
        Some((None, signal)) => Handler::Emit(signal),
        _ => Handler::Other,
    }
}
