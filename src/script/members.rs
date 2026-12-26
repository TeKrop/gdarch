//! Private members read on another object, and signals, methods and
//! properties named by a string.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_access::collapsed;
use super::objects::{call_receiver, own, untyped_variable};
use super::signals::name_literal;
use super::token_span;
use crate::model::{MemberByName, MemberMethod, PrivateAccess, SignalByName, SignalMethod};

/// The private member `node` reads, when it is `x._name` and `x` isn't `self`.
/// `super._name()` parses as its own call, so it never gets here.
pub(super) fn private_access(tree: &SyntaxTree, node: &SyntaxNode) -> Option<PrivateAccess> {
    let attribute = ast::AttributeExpr::cast(node.clone())?;
    let name = attribute
        .name()
        .filter(|name| name.text().starts_with('_'))?;
    if matches!(attribute.base()?, ast::Expr::SelfExpr(_)) {
        return None;
    }
    Some(PrivateAccess {
        name: name.text().to_string(),
        text: collapsed(node),
        span: token_span(tree, &name),
    })
}

/// The signal `node` names by a string, when it is `connect("x", ...)` or
/// `emit_signal("x")` with a string or `StringName` literal first.
pub(super) fn signal_by_name(tree: &SyntaxTree, node: &SyntaxNode) -> Option<SignalByName> {
    let call = ast::CallExpr::cast(node.clone())?;
    let name = match call.callee()? {
        ast::Expr::Name(name) => name.name()?,
        ast::Expr::Attribute(attribute) => attribute.name()?,
        _ => return None,
    };
    let method = SignalMethod::of(name.text())?;
    Some(SignalByName {
        signal: name_literal(&call.arguments().next()?)?,
        method,
        span: token_span(tree, &name),
    })
}

/// The method or property `node` names by a string, when it is `call("x")`,
/// `callv`, `call_deferred`, `set` or `get` with a string or `StringName`
/// literal first.
pub(super) fn member_by_name(tree: &SyntaxTree, node: &SyntaxNode) -> Option<MemberByName> {
    let call = ast::CallExpr::cast(node.clone())?;
    let (name, base) = match call.callee()? {
        ast::Expr::Name(name) => (name.name()?, None),
        ast::Expr::Attribute(attribute) => (attribute.name()?, Some(attribute.base()?)),
        _ => return None,
    };
    let method = MemberMethod::of(name.text())?;
    let member = name_literal(&call.arguments().next()?)?;
    // `receiver` and `untyped` each walk scopes, so find them last: most calls
    // are no match.
    let receiver = match &base {
        Some(base) => call_receiver(tree, base),
        None => Some(own(node, Vec::new())),
    };
    Some(MemberByName {
        method,
        member,
        receiver,
        untyped: base.as_ref().is_some_and(untyped_variable),
        span: token_span(tree, &name),
    })
}
