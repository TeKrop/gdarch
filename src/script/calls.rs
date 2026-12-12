//! The calls of a script, which the `call` matcher of `[[forbid]]` reads
//! (SPEC.md §3.1).
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_access::collapsed;
use super::node_span;
use crate::model::{Call, Segment};

/// The call `node` is, with its receiver chain as written. `None` for a
/// node that isn't a call, and for a call with no name to match, such as
/// `super()` or `callbacks[0]()`.
pub(super) fn call(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Call> {
    if node.kind() != SyntaxKind::CALL {
        return None;
    }
    let call = ast::CallExpr::cast(node.clone())?;
    let mut receiver = if call.is_super() {
        // `super.f()` has no callee expression, only the name after `super`.
        let name = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|token| token.kind() == SyntaxKind::IDENTIFIER)?;
        vec![
            Segment::Written("super".to_string()),
            name_segment(name.text()),
        ]
    } else {
        chain(&call.callee()?)
    };
    let Some(Segment::Name {
        name: callee,
        called: false,
    }) = receiver.pop()
    else {
        return None;
    };
    Some(Call {
        receiver,
        callee,
        span: node_span(tree, node)?,
    })
}

/// The segments of `expr`, outermost first. A leading `self` adds none, and
/// an expression no entry can write is one segment of its text.
fn chain(expr: &ast::Expr) -> Vec<Segment> {
    match expr {
        ast::Expr::SelfExpr(_) => Vec::new(),
        ast::Expr::Name(name) => match name.name() {
            Some(name) => vec![name_segment(name.text())],
            None => vec![written(expr)],
        },
        ast::Expr::Attribute(attribute) => match (attribute.base(), attribute.name()) {
            (Some(base), Some(name)) => {
                let mut segments = chain(&base);
                segments.push(name_segment(name.text()));
                segments
            }
            _ => vec![written(expr)],
        },
        ast::Expr::Call(call) if !call.is_super() => {
            called(call).unwrap_or_else(|| vec![written(expr)])
        }
        _ => vec![written(expr)],
    }
}

/// The segments of `call` with its last one marked called, when its callee
/// ends with a name: `get_tree()`, `a.get_tree()`.
fn called(call: &ast::CallExpr) -> Option<Vec<Segment>> {
    let mut segments = chain(&call.callee()?);
    match segments.last_mut()? {
        Segment::Name { called, .. } if !*called => *called = true,
        _ => return None,
    }
    Some(segments)
}

/// A name segment the code doesn't call.
fn name_segment(name: &str) -> Segment {
    Segment::Name {
        name: name.to_string(),
        called: false,
    }
}

/// `expr` as a segment no entry can write.
fn written(expr: &ast::Expr) -> Segment {
    Segment::Written(collapsed(expr.syntax()))
}
