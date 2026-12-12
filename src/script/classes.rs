//! The names a script writes where code can name a class, which the
//! `class` matcher of `[[forbid]]` reads (SPEC.md §3.1).
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::{Scope, token_span};
use crate::model::WrittenName;

/// The dotted name `node` writes where code can name a class: a type, an
/// `extends`, or a name an expression starts with. `None` for any other
/// node, and for a name a function's local or parameter hides. A
/// declaration's own name is a token, not a node, so it never gets here.
pub(super) fn written_name(
    tree: &SyntaxTree,
    node: &SyntaxNode,
    scopes: &[Scope],
) -> Option<WrittenName> {
    // Fast path: this runs on every node of every script.
    let names = match node.kind() {
        SyntaxKind::TYPE => type_names(node)?,
        SyntaxKind::EXTENDS => ast::Extends::cast(node.clone())?.names().collect(),
        SyntaxKind::NAME_REF => expression_names(node, scopes)?,
        _ => return None,
    };
    if names.is_empty() {
        return None;
    }
    Some(WrittenName {
        text: names
            .iter()
            .map(SyntaxToken::text)
            .collect::<Vec<_>>()
            .join("."),
        spans: names.iter().map(|name| token_span(tree, name)).collect(),
    })
}

/// The names of the type `node`, as `Base.Inner`. `None` for `void`. A
/// typed collection's element types are type nodes of their own.
fn type_names(node: &SyntaxNode) -> Option<Vec<SyntaxToken>> {
    let names: Vec<SyntaxToken> = ast::Type::cast(node.clone())?.names().collect();
    let void = names.first()?.kind() == SyntaxKind::VOID_KW;
    (!void).then_some(names)
}

/// The name the name reference `node` writes, then each name read on it up
/// to a called one: `GameLog.Kind.MOVE`, and `GameLog` in `GameLog.new()`.
/// A called bare name is the name alone: `Vector2` in `Vector2(1, 2)`
/// builds a builtin type, and the rule tells it from a function such as
/// `print`. `None` for a name a function's local or parameter hides, or for the
/// key of a Lua-style dictionary entry, `{Timer = 1}`, which names no value.
fn expression_names(node: &SyntaxNode, scopes: &[Scope]) -> Option<Vec<SyntaxToken>> {
    let first = ast::NameRef::cast(node.clone())?.name()?;
    let hidden = scopes
        .iter()
        .any(|scope| scope.local && scope.names.contains(first.text()));
    if hidden || super::is_lua_key(node) {
        return None;
    }
    let mut names = vec![first];
    if is_callee(node) {
        return Some(names);
    }
    let mut base = node.clone();
    while let Some(attribute) = base.parent().filter(|parent| is_base_of(parent, &base)) {
        let read = ast::AttributeExpr::cast(attribute.clone());
        let Some(name) = read.and_then(|read| read.name()) else {
            break;
        };
        if is_callee(&attribute) {
            break;
        }
        names.push(name);
        base = attribute;
    }
    Some(names)
}

/// Whether `parent` is an attribute read on `base`: `base.name`.
fn is_base_of(parent: &SyntaxNode, base: &SyntaxNode) -> bool {
    parent.kind() == SyntaxKind::ATTRIBUTE && parent.first_child().as_ref() == Some(base)
}

/// Whether `node` is the callee of the call it sits in.
fn is_callee(node: &SyntaxNode) -> bool {
    node.parent()
        .is_some_and(|parent| parent.kind() == SyntaxKind::CALL)
        && node.prev_sibling().is_none()
}
