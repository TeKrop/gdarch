//! The calls of a script, which the `call` matcher of `[[forbid]]` reads
//! (SPEC.md §3.1).
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_span;
use super::signals::name_literal;
use crate::model::{Call, Segment, SegmentKind, is_name_char};

/// The call `node` is, with its receiver chain as written. `None` for a
/// node that isn't a call, and for a call with no name to match, such as
/// `super()` or `callbacks[0]()`.
pub(super) fn call(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Call> {
    // Fast path: this runs on every node of every script.
    if node.kind() != SyntaxKind::CALL {
        return None;
    }
    let call = ast::CallExpr::cast(node.clone())?;
    let mut chain = Chain::default();
    if call.is_super() {
        chain.super_chain(node)?;
    } else {
        chain.walk(&call.callee()?);
    }
    // The callee is the last segment, a name the code calls here.
    let callee = chain.segments.pop()?;
    (callee.kind == SegmentKind::Name).then_some(())?;
    Some(Call {
        key: chain.key,
        receiver: chain.segments.into_boxed_slice(),
        span: node_span(tree, node)?,
    })
}

/// The emit `call` makes of a named signal, as a call whose callee is the
/// signal: `x.sig` for `x.sig.emit()`, and for `x.emit_signal("sig")` with a
/// literal name (SPEC.md §6.3). `node` is the call's syntax node.
pub(super) fn emit(node: &SyntaxNode, call: &Call) -> Option<Call> {
    match call.callee() {
        "emit" => signal_emit(call),
        "emit_signal" => named_emit(node, call),
        _ => None,
    }
}

/// The `x.sig.emit()` call `call` as an emit of `x.sig`, when the signal is
/// a name: `$Anim.emit()` and `get_signal().emit()` name no signal.
fn signal_emit(call: &Call) -> Option<Call> {
    let (signal, receiver) = call.receiver.split_last()?;
    if signal.kind != SegmentKind::Name {
        return None;
    }
    Some(Call {
        key: call.key[..signal.end].to_string(),
        receiver: receiver.into(),
        span: call.span,
    })
}

/// The `x.emit_signal("sig")` call `call` as an emit of `x.sig`, when its
/// first argument is a string or `StringName` literal.
fn named_emit(node: &SyntaxNode, call: &Call) -> Option<Call> {
    let first = ast::CallExpr::cast(node.clone())?.arguments().next()?;
    let signal = name_literal(&first)?;
    // The key keeps the receiver chain and its `.`, and drops the callee.
    let mut key = call.key.strip_suffix("emit_signal")?.to_string();
    key.push_str(&signal);
    Some(Call {
        key,
        receiver: call.receiver.clone(),
        span: call.span,
    })
}

/// A call's key as [`Chain::walk`] writes it, with the segments in it.
#[derive(Default)]
struct Chain {
    key: String,
    segments: Vec<Segment>,
}

impl Chain {
    /// Writes the segments of `expr`, outermost first. A leading `self`
    /// writes none, and an expression no entry can write is one segment of
    /// its text.
    fn walk(&mut self, expr: &ast::Expr) {
        match expr {
            ast::Expr::SelfExpr(_) => {}
            ast::Expr::Name(name) => match name.name() {
                Some(name) => self.push_name(name.text()),
                None => self.push_written(expr.syntax()),
            },
            ast::Expr::Attribute(attribute) => match (attribute.base(), attribute.name()) {
                (Some(base), Some(name)) => {
                    self.walk(&base);
                    self.push_name(name.text());
                }
                _ => self.push_written(expr.syntax()),
            },
            ast::Expr::Call(call) => self.walk_call(call),
            _ => self.push_written(expr.syntax()),
        }
    }

    /// Writes the segments of `call`'s callee with its last one called,
    /// when that one is a name: `get_tree()`, `a.get_tree()`, `super.make()`.
    /// Otherwise the whole call is one written segment, as `callbacks[0]()`
    /// or `super()`.
    fn walk_call(&mut self, call: &ast::CallExpr) {
        let (key_len, segments_len) = (self.key.len(), self.segments.len());
        if call.is_super() {
            // `super()` writes no segment here, so it falls to the written one.
            let _ = self.super_chain(call.syntax());
        } else if let Some(callee) = call.callee() {
            self.walk(&callee);
        }
        let last = self.segments[segments_len..].last_mut();
        if let Some(last) = last.filter(|last| last.kind == SegmentKind::Name) {
            last.kind = SegmentKind::Called;
            self.key.push_str("()");
            last.end = self.key.len();
            return;
        }
        self.key.truncate(key_len);
        self.segments.truncate(segments_len);
        self.push_written(call.syntax());
    }

    /// Writes the segments of the `super.f()` call `node`: `super`, then the
    /// name after it, since such a call has no callee expression. `None` for
    /// `super()`, which has no name.
    fn super_chain(&mut self, node: &SyntaxNode) -> Option<()> {
        let name = node
            .children_with_tokens()
            .filter_map(NodeOrToken::into_token)
            .find(|token| token.kind() == SyntaxKind::IDENTIFIER)?;
        self.push(SegmentKind::Written, |key| key.push_str("super"));
        self.push_name(name.text());
        Some(())
    }

    /// Writes a name segment the code doesn't call.
    fn push_name(&mut self, name: &str) {
        self.push(SegmentKind::Name, |key| key.push_str(name));
    }

    /// Writes `node` as a segment no entry can write. A leading `self.`
    /// of the chain's first segment doesn't count (SPEC.md §6.3).
    fn push_written(&mut self, node: &SyntaxNode) {
        self.push(SegmentKind::Written, |key| push_written(node, key));
        if let [first] = self.segments.as_mut_slice()
            && self.key.starts_with("self.")
        {
            self.key.drain(.."self.".len());
            first.end = self.key.len();
        }
    }

    /// Writes a segment of `kind` whose text `write` appends, after a `.`
    /// when a segment comes before it.
    fn push(&mut self, kind: SegmentKind, write: impl FnOnce(&mut String)) {
        if !self.segments.is_empty() {
            self.key.push('.');
        }
        write(&mut self.key);
        let end = self.key.len();
        self.segments.push(Segment { kind, end });
    }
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
