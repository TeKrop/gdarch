//! The calls, emits and writes of a script, which the `call`, `emit` and
//! `write` matchers of `[[forbid]]` read (SPEC.md §3.1).
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_span;
use super::signals::name_literal;
use crate::model::{Call, Segment, SegmentKind, Span, is_name_char};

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
    chain.walk_callee(&call)?;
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
    let first = first_argument(node)?;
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

/// The write `node` makes of a named field, as a call whose callee is the
/// field (SPEC.md §6.1): `a.b` for `a.b[0] = 1`, `a.b.append(1)`,
/// `a.b.set(0, 1)` and `a.set("b", 1)`. `call` is the call `node` is, if it is one.
pub(super) fn write(tree: &SyntaxTree, node: &SyntaxNode, call: Option<&Call>) -> Option<Call> {
    let Some(call) = call else {
        return assignment(tree, node);
    };
    match call.callee() {
        "set" if has_index(node) => Chain::receiver(node)?.into_write(call.span),
        "set" | "set_deferred" => named_write(node, call),
        method if is_mutating(method) => Chain::receiver(node)?.into_write(call.span),
        _ => None,
    }
}

/// The write of its target that `node` makes, over the target alone, when
/// `node` is an assignment.
fn assignment(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Call> {
    // Fast path: this runs on every node of every script.
    if node.kind() != SyntaxKind::ASSIGNMENT {
        return None;
    }
    let target = ast::Assignment::cast(node.clone())?.target()?;
    let mut chain = Chain::without_brackets();
    chain.walk(&target);
    chain.into_write(node_span(tree, target.syntax())?)
}

/// The `x.set("field", v)` or `x.set_deferred("field", v)` call `call` as a
/// write of `x.field`, when its first argument is a string or `StringName`
/// literal.
fn named_write(node: &SyntaxNode, call: &Call) -> Option<Call> {
    let first = first_argument(node)?;
    let field = name_literal(&first)?;
    let mut chain = Chain::receiver(node)?;
    chain.push_name(&field);
    chain.into_write(call.span)
}

/// The first argument of the call `node`.
fn first_argument(node: &SyntaxNode) -> Option<ast::Expr> {
    ast::CallExpr::cast(node.clone())?.arguments().next()
}

/// Whether the first argument of the call `node` is an integer literal.
/// `Object.set` takes a property name, so such a `set()` is a container's.
fn has_index(node: &SyntaxNode) -> bool {
    let Some(ast::Expr::Literal(literal)) = first_argument(node) else {
        return false;
    };
    literal
        .token()
        .is_some_and(|token| token.kind() == SyntaxKind::INT)
}

/// Whether `method` changes the `Array`, `Dictionary` or `Packed*Array` it
/// is called on, from the list in SPEC.md §6.1.
fn is_mutating(method: &str) -> bool {
    matches!(
        method,
        "append"
            | "append_array"
            | "assign"
            | "bswap16"
            | "bswap32"
            | "bswap64"
            | "clear"
            | "encode_double"
            | "encode_float"
            | "encode_half"
            | "encode_s16"
            | "encode_s32"
            | "encode_s64"
            | "encode_s8"
            | "encode_u16"
            | "encode_u32"
            | "encode_u64"
            | "encode_u8"
            | "encode_var"
            | "erase"
            | "fill"
            | "get_or_add"
            | "insert"
            | "merge"
            | "pop_at"
            | "pop_back"
            | "pop_front"
            | "push_back"
            | "push_front"
            | "remove_at"
            | "resize"
            | "reverse"
            | "shuffle"
            | "sort"
            | "sort_custom"
    )
}

/// A call's key as [`Chain::walk`] writes it, with the segments in it.
#[derive(Default)]
struct Chain {
    key: String,
    segments: Vec<Segment>,
    brackets: Brackets,
}

/// What a chain does with an index or parentheses around a receiver.
#[derive(Default, PartialEq, Eq)]
enum Brackets {
    /// `a[0]` and `(a)` are segments no entry can write, for a call.
    #[default]
    Kept,
    /// `a[0]` and `(a)` are `a`, for a write (SPEC.md §6.1).
    Dropped,
}

impl Chain {
    /// An empty chain for a write.
    fn without_brackets() -> Self {
        Self {
            brackets: Brackets::Dropped,
            ..Self::default()
        }
    }

    /// The chain of the receiver of the call `node`, for a write: empty for
    /// a call with no receiver or on `self`.
    fn receiver(node: &SyntaxNode) -> Option<Self> {
        let call = ast::CallExpr::cast(node.clone())?;
        let mut chain = Self::without_brackets();
        chain.walk_callee(&call)?;
        chain.segments.pop()?;
        let end = chain.segments.last().map_or(0, |segment| segment.end);
        chain.key.truncate(end);
        Some(chain)
    }

    /// The write at `span` of the field the chain ends with. `None` when it
    /// ends with no name, as `get_items()` or `$Board`.
    fn into_write(mut self, span: Span) -> Option<Call> {
        let field = self.segments.pop()?;
        (field.kind == SegmentKind::Name).then(|| Call {
            key: self.key,
            receiver: self.segments.into_boxed_slice(),
            span,
        })
    }

    /// What `expr` indexes or wraps, when the chain drops brackets.
    fn unwrapped(&self, expr: &ast::Expr) -> Option<ast::Expr> {
        if self.brackets == Brackets::Kept {
            return None;
        }
        match expr {
            ast::Expr::Subscript(subscript) => subscript.base(),
            ast::Expr::Paren(paren) => paren.inner(),
            _ => None,
        }
    }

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
            _ => match self.unwrapped(expr) {
                Some(inner) => self.walk(&inner),
                None => self.push_written(expr.syntax()),
            },
        }
    }

    /// Writes the segments of `call`'s callee. `None` for a call with no
    /// callee to write, such as `super()`.
    fn walk_callee(&mut self, call: &ast::CallExpr) -> Option<()> {
        if call.is_super() {
            return self.super_chain(call.syntax());
        }
        self.walk(&call.callee()?);
        Some(())
    }

    /// Writes the segments of `call`'s callee with its last one called,
    /// when that one is a name: `get_tree()`, `a.get_tree()`, `super.make()`.
    /// Otherwise the whole call is one written segment, as `super()`, or
    /// `callbacks[0]()` when the chain keeps brackets.
    fn walk_call(&mut self, call: &ast::CallExpr) {
        let (key_len, segments_len) = (self.key.len(), self.segments.len());
        // `super()` writes no segment here, so it falls to the written one.
        let _ = self.walk_callee(call);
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
