//! The node lookups of a script: `$` and `%` paths, lookup calls such as
//! `get_node()`, and `get_tree().root`.
use gdsyntax::ast::{self, AstNode, BinaryOp, UnaryOp};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_span;
use crate::model::{NodeAccess, NodeAccessKind, ResultUse};

/// The node lookup `node` is: a `$` or `%` path, a lookup call such as
/// `get_node()`, or `get_tree().root`.
pub(super) fn node_access(tree: &SyntaxTree, node: &SyntaxNode) -> Option<NodeAccess> {
    let lookup = lookup(node)?;
    let call = member_call(node);
    Some(NodeAccess {
        kind: lookup.kind,
        receiver: lookup.receiver,
        path: lookup.path,
        text: collapsed(node),
        span: node_span(tree, node)?,
        used_as: used_as(node),
        member_call: call.as_ref().map(|call| collapsed(call.syntax())),
        member_call_method: call.as_ref().and_then(called_method),
    })
}

/// `node` with the parentheses around it, if any.
fn parenthesized(node: &SyntaxNode) -> SyntaxNode {
    let mut outer = node.clone();
    while let Some(paren) = outer
        .parent()
        .filter(|p| p.kind() == SyntaxKind::PAREN_EXPR)
    {
        outer = paren;
    }
    outer
}

/// The call that ends the member chain read on the lookup `node`:
/// `root.add_child(x)` or `root.add_child.call_deferred(x)` for `root`.
fn member_call(node: &SyntaxNode) -> Option<ast::CallExpr> {
    let is_attribute = |node: &SyntaxNode| node.kind() == SyntaxKind::ATTRIBUTE;
    let mut chain = parenthesized(node).parent().filter(is_attribute)?;
    while let Some(outer) = chain.parent().filter(is_attribute) {
        chain = outer;
    }
    let call = ast::CallExpr::cast(chain.parent()?)?;
    (call.callee()?.syntax() == &chain).then_some(call)
}

/// The method `call` calls on its member chain: `call_deferred` in
/// `root.add_child.call_deferred(x)`.
fn called_method(call: &ast::CallExpr) -> Option<String> {
    let callee = ast::AttributeExpr::cast(call.callee()?.syntax().clone())?;
    Some(callee.name()?.text().to_string())
}

/// What the expression around the lookup `node` does with its result.
fn used_as(node: &SyntaxNode) -> ResultUse {
    let outer = parenthesized(node);
    let Some(parent) = outer.parent() else {
        return ResultUse::Value;
    };
    if let Some(attribute) = ast::AttributeExpr::cast(parent.clone()) {
        return attribute.name().map_or(ResultUse::Value, |name| {
            ResultUse::Member(name.text().to_string())
        });
    }
    if is_null_test_or_comparison(&parent, &outer) {
        ResultUse::Tested
    } else {
        ResultUse::Value
    }
}

/// Whether `parent` only tests its child `child` for null or compares it.
fn is_null_test_or_comparison(parent: &SyntaxNode, child: &SyntaxNode) -> bool {
    if let Some(unary) = ast::UnaryExpr::cast(parent.clone()) {
        return unary.op() == Some(UnaryOp::Not);
    }
    if let Some(binary) = ast::BinaryExpr::cast(parent.clone()) {
        use BinaryOp::{And, Equal, NotEqual, Or};
        return matches!(binary.op(), Some(And | Or | Equal | NotEqual));
    }
    condition(parent).is_some_and(|condition| condition.syntax() == child)
}

/// The condition of `node` when it is an `if`, an `elif` or `x if c else y`.
fn condition(node: &SyntaxNode) -> Option<ast::Expr> {
    match node.kind() {
        SyntaxKind::IF_STMT => ast::IfStmt::cast(node.clone())?.condition(),
        SyntaxKind::ELIF_CLAUSE => ast::ElifClause::cast(node.clone())?.condition(),
        SyntaxKind::TERNARY_EXPR => ast::TernaryExpr::cast(node.clone())?.condition(),
        _ => None,
    }
}

/// The lookup `node` makes, if it is a node lookup.
fn lookup(node: &SyntaxNode) -> Option<Lookup> {
    if let Some(get) = ast::GetNodeExpr::cast(node.clone()) {
        let kind = if get.is_unique() {
            NodeAccessKind::Unique
        } else {
            NodeAccessKind::Dollar
        };
        return Some(Lookup {
            kind,
            receiver: None,
            path: written_path(&get),
        });
    }
    if let Some(call) = ast::CallExpr::cast(node.clone()) {
        return call_access(&call);
    }
    let attribute = ast::AttributeExpr::cast(node.clone())?;
    let base = attribute.base().filter(is_get_tree_call)?;
    attribute.name().filter(|name| name.text() == "root")?;
    Some(Lookup {
        kind: NodeAccessKind::TreeRoot,
        receiver: Some(collapsed(base.syntax())),
        path: None,
    })
}

/// What a node lookup is, before its text and line: the fields of
/// [`NodeAccess`] that differ by the kind of expression.
struct Lookup {
    kind: NodeAccessKind,
    receiver: Option<String>,
    path: Option<String>,
}

/// The lookup a call makes, if it looks a node up.
fn call_access(call: &ast::CallExpr) -> Option<Lookup> {
    let (name, receiver) = match call.callee()? {
        ast::Expr::Name(name) => (name.name()?, None),
        ast::Expr::Attribute(attribute) => (attribute.name()?, Some(attribute.base()?)),
        _ => return None,
    };
    if name.text() == "get_root" && receiver.as_ref().is_some_and(is_get_tree_call) {
        return Some(Lookup {
            kind: NodeAccessKind::TreeRoot,
            receiver: receiver.map(|base| collapsed(base.syntax())),
            path: None,
        });
    }
    let kind = NodeAccessKind::of_method(name.text())?;
    let mut path = None;
    if kind.takes_path() {
        path = call.arguments().next().as_ref().and_then(path_literal);
    }
    Some(Lookup {
        kind,
        receiver: receiver.map(|base| collapsed(base.syntax())),
        path,
    })
}

/// Whether `expr` is a `get_tree()` call, on `self` or on another node.
fn is_get_tree_call(expr: &ast::Expr) -> bool {
    let ast::Expr::Call(call) = expr else {
        return false;
    };
    let name = match call.callee() {
        Some(ast::Expr::Name(name)) => name.name(),
        Some(ast::Expr::Attribute(attribute)) => attribute.name(),
        _ => None,
    };
    name.is_some_and(|name| name.text() == "get_tree")
}

/// The value of a string or `^"..."` node path literal.
fn path_literal(expr: &ast::Expr) -> Option<String> {
    let ast::Expr::Literal(literal) = expr else {
        return None;
    };
    let token = literal
        .token()
        .filter(|t| matches!(t.kind(), SyntaxKind::STRING | SyntaxKind::NODE_PATH))?;
    gdsyntax::literal::string_value(token.text())
}

/// The text of `node` with each run of whitespace, line breaks and comments
/// between its tokens as one space. Strings keep their own spaces.
pub(super) fn collapsed(node: &SyntaxNode) -> String {
    let mut text = String::new();
    for token in node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token)
    {
        if !token.kind().is_trivia() {
            text.push_str(token.text());
        } else if !text.is_empty() && !text.ends_with(' ') {
            text.push(' ');
        }
    }
    text.truncate(text.trim_end().len());
    text
}

/// The path of `$Path`, `$"Path"` or `%Name` as `get_node()` would take
/// it: quotes dropped and `%` kept, so `$%A/%B` gives `%A/%B`.
fn written_path(get: &ast::GetNodeExpr) -> Option<String> {
    let tokens = get
        .syntax()
        .children_with_tokens()
        .filter_map(NodeOrToken::into_token);
    let mut path = String::new();
    for token in tokens.filter(|t| !t.kind().is_trivia() && t.kind() != SyntaxKind::DOLLAR) {
        if token.kind() == SyntaxKind::STRING {
            path.push_str(&gdsyntax::literal::string_value(token.text())?);
        } else {
            path.push_str(token.text());
        }
    }
    Some(path)
}
