//! Private members read on another object, and signals named by a string.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_access::collapsed;
use super::signals::name_literal;
use super::{node_span, token_span};
use crate::model::{PrivateAccess, SignalByName, SignalMethod};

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
        span: node_span(tree, node)?,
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
