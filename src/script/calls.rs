//! The calls of a script, which the `call` matcher of `[[forbid]]` reads
//! (SPEC.md §3.1).
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_span;
use crate::model::{Call, Segment, is_name_char};

/// The call `node` is, with its receiver chain as written. `None` for a
/// node that isn't a call, and for a call with no name to match, such as
/// `super()` or `callbacks[0]()`.
pub(super) fn call(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Call> {
    // Fast path: this runs on every node of every script.
    if node.kind() != SyntaxKind::CALL {
        return None;
    }
    let call = ast::CallExpr::cast(node.clone())?;
    let mut receiver = if call.is_super() {
        super_chain(node)?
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

/// The segments of the `super.f()` call `node`: `super`, then the name
/// after it, since such a call has no callee expression. `None` for
/// `super()`, which has no name.
fn super_chain(node: &SyntaxNode) -> Option<Vec<Segment>> {
    let name = node
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token)
        .find(|token| token.kind() == SyntaxKind::IDENTIFIER)?;
    Some(vec![
        Segment::Written("super".to_string()),
        name_segment(name.text()),
    ])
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
    let mut text = String::new();
    push_written(expr.syntax(), &mut text);
    Segment::Written(text)
}

/// Appends the text of `node` as a key writes it (SPEC.md §6.3): trivia
/// dropped, `()` for each argument list, and a space between two tokens
/// only where both sides are identifier characters, so `a [ 0 ]` gives
/// `a[0]` and `not x` stays `not x`.
fn push_written(node: &SyntaxNode, text: &mut String) {
    for child in node.children_with_tokens() {
        match child {
            NodeOrToken::Node(list) if list.kind() == SyntaxKind::ARG_LIST => {
                push_token(text, "()");
            }
            NodeOrToken::Node(child) => push_written(&child, text),
            NodeOrToken::Token(token) if !token.kind().is_trivia() => {
                push_token(text, token.text());
            }
            NodeOrToken::Token(_) => {}
        }
    }
}

/// Appends `token` to `text`, after a space when both the end of `text`
/// and the start of `token` are identifier characters.
fn push_token(text: &mut String, token: &str) {
    if text.ends_with(is_name_char) && token.starts_with(is_name_char) {
        text.push(' ');
    }
    text.push_str(token);
}
