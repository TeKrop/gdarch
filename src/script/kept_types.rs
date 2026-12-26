//! The type names that say what a script keeps: the types of its member
//! variables, parameters and return values.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::objects::{declared_type, infers_type, is_member_variable};
use super::{string_literal, token_span};
use crate::model::Span;

/// Where `node` names the type of a member variable, a parameter or a return
/// value, written or inferred with `:=`. A type argument, as in
/// `Array[Foo]`, counts too. A dotted type, as in `Foo.Mode`, doesn't: it is
/// an enum or an inner class of `Foo`, not `Foo`.
pub(super) fn kept_type(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Span> {
    let name = match ast::Type::cast(node.clone()) {
        Some(written) => sole_name(&written).filter(|_| is_kept(node))?,
        None => created_class(node).filter(|_| types_its_holder(node))?,
    };
    (name.kind() != SyntaxKind::VOID_KW).then(|| token_span(tree, &name))
}

/// The name of `written`, or `None` for a dotted type.
pub(super) fn sole_name(written: &ast::Type) -> Option<SyntaxToken> {
    let mut names = written.names();
    let name = names.next()?;
    names.next().is_none().then_some(name)
}

/// The class that `node` creates an object of: `Foo` in `Foo.new()`, or the
/// path in `preload("res://foo.gd").new()`.
fn created_class(node: &SyntaxNode) -> Option<SyntaxToken> {
    let ast::Expr::Attribute(method) = ast::CallExpr::cast(node.clone())?.callee()? else {
        return None;
    };
    method.name().filter(|name| name.text() == "new")?;
    match method.base()? {
        ast::Expr::Name(class) => class.name(),
        ast::Expr::Preload(preload) => Some(string_literal(&preload.path()?)?.1),
        _ => None,
    }
}

/// The node that the type `written` belongs to, past the type it is an
/// argument of, if any.
pub(super) fn holder(written: &SyntaxNode) -> Option<SyntaxNode> {
    let mut around = written.ancestors();
    around.find(|n| !matches!(n.kind(), SyntaxKind::TYPE | SyntaxKind::TYPE_ARGS))
}

/// Whether the type `written` is, or is an argument of, the type of a member
/// variable, a parameter or a return value.
fn is_kept(written: &SyntaxNode) -> bool {
    let Some(holder) = holder(written) else {
        return false;
    };
    match holder.kind() {
        SyntaxKind::RETURN_TYPE => true,
        SyntaxKind::CAST => types_its_holder(&holder),
        _ => is_member_or_parameter(&holder),
    }
}

/// Whether a member variable or a parameter takes its type from `value`, as
/// in `var store := Foo.new()`.
fn types_its_holder(value: &SyntaxNode) -> bool {
    let mut around = value.ancestors().skip(1);
    let Some(holder) = around.find(|n| n.kind() != SyntaxKind::PAREN_EXPR) else {
        return false;
    };
    is_member_or_parameter(&holder) && declared_type(&holder).is_none() && infers_type(&holder)
}

/// Whether `node` declares a member variable or a parameter.
fn is_member_or_parameter(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::PARAM || is_member_variable(node)
}
