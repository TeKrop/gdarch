//! The type names that a script tests, casts or assigns an existing value to.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::node_access::node_access;
use super::objects::{
    declaration_of, declared_type, hides_class, holder, is_member_variable, sole_name,
    unparenthesized,
};
use super::token_span;
use crate::model::ExistingValueType;

/// The type `node` that a script gives an existing value: `Foo` in `x is Foo`,
/// in `x as Foo` when `x` creates or loads nothing, or in a local
/// `var y: Foo = x`. A type argument of a test or a cast, as in
/// `x is Array[Foo]`, counts too. A dotted type doesn't, as in `kept_type`.
pub(super) fn existing_value_type(
    tree: &SyntaxTree,
    node: &SyntaxNode,
) -> Option<ExistingValueType> {
    let written = ast::Type::cast(node.clone())?;
    let name = sole_name(&written)?;
    let holder = holder(node)?;
    let has_value = match holder.kind() {
        SyntaxKind::TYPE_TEST => true,
        SyntaxKind::CAST => casts_existing_value(&holder),
        _ => return local_type(tree, &written, &name),
    };
    has_value.then(|| ExistingValueType {
        span: token_span(tree, &name),
        declared_as: None,
    })
}

/// Whether the cast `node` takes a value that it doesn't create or load.
fn casts_existing_value(node: &SyntaxNode) -> bool {
    let operand = ast::CastExpr::cast(node.clone()).and_then(|cast| cast.operand());
    operand
        .and_then(unparenthesized)
        .is_some_and(|value| !creates(&value))
}

/// Whether `value` creates or loads an object: `Foo.new()`,
/// `scene.instantiate()`, `preload()`, `load()` or a `ResourceLoader` load.
fn creates(value: &ast::Expr) -> bool {
    let callee = match value {
        ast::Expr::Preload(_) => return true,
        ast::Expr::Call(call) => call.callee(),
        _ => None,
    };
    match callee {
        Some(ast::Expr::Name(function)) => function.name().is_some_and(|n| n.text() == "load"),
        Some(ast::Expr::Attribute(method)) => is_creating_method(&method),
        _ => false,
    }
}

/// Whether calling `method` creates or loads an object.
fn is_creating_method(method: &ast::AttributeExpr) -> bool {
    let Some(name) = method.name() else {
        return false;
    };
    match name.text() {
        "new" | "instantiate" => true,
        "load" | "load_threaded_get" => matches!(
            method.base().and_then(unparenthesized),
            Some(ast::Expr::Name(base)) if base.name().is_some_and(|n| n.text() == "ResourceLoader")
        ),
        _ => false,
    }
}

/// The type `written`, by its name `name`, of a local variable whose value is
/// a node lookup or a variable whose declaration writes a type.
// shortcut: a call, a cast, an element, a variable with no written type, a dotted
// type, `Variant`, a constant and an inner class give `None`, since one declaration
// doesn't tell their class. Use `Resolver` if a project needs them. The script's own
// class gives `None` too: the graph has no dependency of a script on itself.
fn local_type(
    tree: &SyntaxTree,
    written: &ast::Type,
    name: &SyntaxToken,
) -> Option<ExistingValueType> {
    let holder = written.syntax().parent()?;
    let var = ast::Var::cast(holder).filter(|var| !is_member_variable(var.syntax()))?;
    let value = unparenthesized(var.initializer()?)?;
    let span = token_span(tree, name);
    if node_access(tree, value.syntax()).is_some() {
        return Some(ExistingValueType {
            span,
            declared_as: None,
        });
    }
    let declaration = declaration_of(&value)?;
    let declared_as = sole_name(&declared_type(&declaration)?)?;
    if declared_as.text() == "Variant" || is_own_class(tree, declared_as.text()) {
        return None;
    }
    (!hides_class(&declaration, declared_as.text())).then(|| ExistingValueType {
        span,
        declared_as: Some(token_span(tree, &declared_as)),
    })
}

/// Whether `name` is the `class_name` of the script.
fn is_own_class(tree: &SyntaxTree, name: &str) -> bool {
    let own = tree.file().class_name().and_then(|class| class.name());
    own.is_some_and(|own| own.text() == name)
}
