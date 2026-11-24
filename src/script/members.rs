//! Private members read on another object, and signals named by a string.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::line;
use super::node_access::collapsed;
use crate::model::{PrivateAccess, SignalByName};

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
        line: line(tree, &name),
    })
}

/// The signal `node` names by a string, when it is `connect("x", ...)` or
/// `emit_signal("x")` with a string or `StringName` literal first.
pub(super) fn signal_by_name(tree: &SyntaxTree, node: &SyntaxNode) -> Option<SignalByName> {
    let call = ast::CallExpr::cast(node.clone())?;
    let method = match call.callee()? {
        ast::Expr::Name(name) => name.name()?,
        ast::Expr::Attribute(attribute) => attribute.name()?,
        _ => return None,
    };
    if !matches!(method.text(), "connect" | "emit_signal") {
        return None;
    }
    let Some(ast::Expr::Literal(literal)) = call.arguments().next() else {
        return None;
    };
    let token = literal
        .token()
        .filter(|t| matches!(t.kind(), SyntaxKind::STRING | SyntaxKind::STRING_NAME))?;
    Some(SignalByName {
        signal: gdsyntax::literal::string_value(token.text())?,
        method: method.text().to_string(),
        line: line(tree, &method),
    })
}
