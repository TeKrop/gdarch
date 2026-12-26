//! The project files a script names by a whole path.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::{string_literal, token_span};
use crate::model::{ResourcePath, is_resource_path};

/// The path `node` writes when it is a complete `res://` or `uid://`
/// string literal. A string that `%` or `+` builds a path from names no
/// file by itself.
pub(super) fn resource_path(tree: &SyntaxTree, node: &SyntaxNode) -> Option<ResourcePath> {
    let (path, token) = string_literal(&ast::Expr::cast(node.clone())?)?;
    let built = node
        .parent()
        .and_then(ast::BinaryExpr::cast)
        .and_then(|binary| binary.op())
        .is_some_and(|op| matches!(op, ast::BinaryOp::Add | ast::BinaryOp::Modulo));
    (is_resource_path(&path) && !built).then(|| ResourcePath {
        path,
        span: token_span(tree, &token),
    })
}
