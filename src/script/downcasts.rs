//! The type names that a script tests, casts or assigns an existing value to.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::kept_types::{holder, sole_name};
use super::node_access::node_access;
use super::objects::{declaration_of, declared_type, is_member_variable, unparenthesized};
use super::token_span;
use crate::model::Downcast;

/// The downcast that the type `node` makes: `Foo` in `x is Foo`, in `x as Foo`
/// when `x` creates or loads nothing, or in a local `var y: Foo = x`. A type
/// argument of a test or a cast, as in `x is Array[Foo]`, counts too. A dotted
/// type doesn't, as in `kept_type`.
pub(super) fn downcast(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Downcast> {
    let written = ast::Type::cast(node.clone())?;
    let name = sole_name(&written)?;
    let holder = holder(node)?;
    let is_downcast = match holder.kind() {
        SyntaxKind::TYPE_TEST => true,
        SyntaxKind::CAST => casts_existing_value(&holder),
        _ => return local_downcast(tree, &written, &name),
    };
    is_downcast.then(|| Downcast {
        span: token_span(tree, &name),
        from: None,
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
            method.base(),
            Some(ast::Expr::Name(base)) if base.name().is_some_and(|n| n.text() == "ResourceLoader")
        ),
        _ => false,
    }
}

/// The downcast of a local variable typed `written`, by its name `name`, when
/// its value is a node lookup or a variable whose declaration writes a type.
// shortcut: a call, an element and a variable with no written type pass, since
// their type isn't in one declaration. Use `Resolver` if a project needs them.
fn local_downcast(tree: &SyntaxTree, written: &ast::Type, name: &SyntaxToken) -> Option<Downcast> {
    let holder = written.syntax().parent()?;
    let var = ast::Var::cast(holder).filter(|var| !is_member_variable(var.syntax()))?;
    let value = unparenthesized(var.initializer()?)?;
    let span = token_span(tree, name);
    if node_access(tree, value.syntax()).is_some() {
        return Some(Downcast { span, from: None });
    }
    let from = sole_name(&declared_type(&declaration_of(&value)?)?)?;
    (!is_constant(tree, from.text())).then(|| Downcast {
        span,
        from: Some(token_span(tree, &from)),
    })
}

/// Whether the file declares a constant `name`, which may stand for any class.
fn is_constant(tree: &SyntaxTree, name: &str) -> bool {
    let nodes = tree.root().descendants();
    let mut constants = nodes.filter_map(ast::Const::cast);
    constants.any(|constant| constant.name().is_some_and(|n| n.text() == name))
}
