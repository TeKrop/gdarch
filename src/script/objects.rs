//! What the objects a script names hold, from type hints, values and node
//! lookups: the receivers of its signal connections and its member variables.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::TextSize;
use gdsyntax::{SyntaxNode, SyntaxTree};

use super::node_access::node_access;
use crate::model::{MemberType, Object, Origin};

/// The functions that return an engine object. Every member read on that
/// object counts as the engine's too.
const ENGINE_GETTERS: [&str; 3] = ["get_tree", "get_viewport", "get_window"];

/// What `expr` is as a receiver. `None` when the script can't tell.
pub(super) fn object(tree: &SyntaxTree, expr: &ast::Expr) -> Option<Object> {
    match expr {
        ast::Expr::SelfExpr(_) => Some(Object::default()),
        ast::Expr::Paren(paren) => object(tree, &paren.inner()?),
        ast::Expr::Name(name) => named(tree, name),
        ast::Expr::Attribute(attribute) => member(tree, attribute),
        _ => Some(started(origin(tree, expr)?)),
    }
}

/// The class member variable `node` declares, with what it holds, when its
/// declaration says.
pub(super) fn member_type(tree: &SyntaxTree, node: &SyntaxNode) -> Option<MemberType> {
    let var = ast::Var::cast(node.clone())?;
    node.parent().filter(is_class_body)?;
    let mut classes: Vec<String> = node
        .ancestors()
        .filter_map(ast::Class::cast)
        .filter_map(|class| Some(class.name()?.text().to_string()))
        .collect();
    classes.reverse();
    Some(MemberType {
        class: (!classes.is_empty()).then(|| classes.join(".")),
        name: var.name()?.text().to_string(),
        origin: declared(tree, node)?,
    })
}

/// An object that starts at `origin`, with no member read on it yet.
const fn started(origin: Origin) -> Object {
    Object {
        start: Some(origin),
        members: Vec::new(),
    }
}

/// `attribute` as one more member read on its base's object. A member of an
/// engine getter's object stays the engine's.
fn member(tree: &SyntaxTree, attribute: &ast::AttributeExpr) -> Option<Object> {
    let mut object = object(tree, &attribute.base()?)?;
    if object.start != Some(Origin::Engine) {
        object.members.push(attribute.name()?.text().to_string());
    }
    Some(object)
}

/// The bare name `name`: what the local or parameter that declares it
/// holds, else a member of the script's own object. Inside an inner class,
/// that member could be the inner class's or the file's, so gdarch infers
/// nothing.
fn named(tree: &SyntaxTree, name: &ast::NameRef) -> Option<Object> {
    let text = name.name()?.text().to_string();
    if let Some(declaration) = local(name.syntax(), &text) {
        return local_object(tree, &declaration);
    }
    let in_class = name
        .syntax()
        .ancestors()
        .any(|n| n.kind() == SyntaxKind::CLASS);
    (!in_class).then(|| Object {
        start: None,
        members: vec![text],
    })
}

/// What the local or parameter `declaration` holds. An untyped local
/// holds what its value names, as in `var project := Global.project`.
fn local_object(tree: &SyntaxTree, declaration: &SyntaxNode) -> Option<Object> {
    if let Some(origin) = declared(tree, declaration) {
        return Some(started(origin));
    }
    let var = ast::Var::cast(declaration.clone())?;
    var.declared_type().is_none().then_some(())?;
    object(tree, &var.initializer()?)
}

/// What the value `expr` holds: `Foo.new()`, `x as Foo`, a node lookup or
/// an engine getter's object.
fn origin(tree: &SyntaxTree, expr: &ast::Expr) -> Option<Origin> {
    match expr {
        ast::Expr::Paren(paren) => origin(tree, &paren.inner()?),
        ast::Expr::Cast(cast) => type_origin(&cast.target_type()?),
        ast::Expr::GetNode(get) => lookup(tree, get.syntax()),
        ast::Expr::Call(call) => call_origin(tree, call),
        _ => None,
    }
}

/// What the call `call` returns: an engine getter's object, a new object of
/// a class, or a node lookup's node.
fn call_origin(tree: &SyntaxTree, call: &ast::CallExpr) -> Option<Origin> {
    let base = match call.callee()? {
        ast::Expr::Name(name) if ENGINE_GETTERS.contains(&name.name()?.text()) => {
            return Some(Origin::Engine);
        }
        ast::Expr::Attribute(attribute) => attribute,
        _ => return lookup(tree, call.syntax()),
    };
    let (Some(on), Some(method)) = (base.base(), base.name()) else {
        return None;
    };
    if let ast::Expr::Name(class) = &on
        && method.text() == "new"
    {
        return Some(Origin::Class(class.name()?.text().to_string()));
    }
    // `get_tree()` returns the engine's tree whatever node it is called on.
    let on_engine = object(tree, &on).is_some_and(|object| object.start == Some(Origin::Engine));
    if on_engine || ENGINE_GETTERS.contains(&method.text()) {
        return Some(Origin::Engine);
    }
    lookup(tree, call.syntax())
}

/// The node lookup `node` makes, keyed as its node access.
fn lookup(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Origin> {
    let access = node_access(tree, node)?;
    Some(Origin::Lookup {
        line: access.line,
        text: access.text,
    })
}

/// An object of the type `written`, `Foo` or `Foo.Inner`.
fn type_origin(written: &ast::Type) -> Option<Origin> {
    let names: Vec<String> = written.names().map(|n| n.text().to_string()).collect();
    (!names.is_empty()).then(|| Origin::Class(names.join(".")))
}

/// What the parameter, variable or loop variable `declaration` holds: its
/// declared type, else what its value or its loop gives.
fn declared(tree: &SyntaxTree, declaration: &SyntaxNode) -> Option<Origin> {
    if let Some(each) = ast::ForStmt::cast(declaration.clone()) {
        let element = each.declared_type().or_else(|| element_type(&each))?;
        return type_origin(&element);
    }
    if let Some(written) = declared_type(declaration) {
        return type_origin(&written);
    }
    let value = ast::Var::cast(declaration.clone())
        .and_then(|var| var.initializer())
        .or_else(|| ast::Param::cast(declaration.clone())?.default_value())?;
    origin(tree, &value)
}

/// The type a parameter, variable or loop variable declares, if any.
fn declared_type(declaration: &SyntaxNode) -> Option<ast::Type> {
    let node = declaration.clone();
    ast::Var::cast(node.clone())
        .and_then(|var| var.declared_type())
        .or_else(|| ast::Param::cast(node.clone())?.declared_type())
        .or_else(|| ast::ForStmt::cast(node)?.declared_type())
}

/// `Foo` when `each` loops over a variable that declares `Array[Foo]`.
fn element_type(each: &ast::ForStmt) -> Option<ast::Type> {
    let ast::Expr::Name(name) = each.iterable()? else {
        return None;
    };
    let text = name.name()?.text().to_string();
    let declaration = local(name.syntax(), &text).or_else(|| class_member(name.syntax(), &text))?;
    declared_type(&declaration)?.arguments().next()
}

/// The declaration of the local or parameter `name` that `at` sees: the
/// last one before it in the innermost function or lambda that has one. A
/// lambda sees the locals of the functions around it.
// shortcut: a block's locals are seen after the block ends too. Upgrade if a
// corpus shows a wrong type from it.
fn local(at: &SyntaxNode, name: &str) -> Option<SyntaxNode> {
    let position = at.text_range().start();
    for scope in at.ancestors().filter(is_function) {
        let own = scope
            .descendants()
            .filter(|node| node.ancestors().find(is_function).as_ref() == Some(&scope));
        let declarations = own.filter(|node| declares(node, name, position));
        if let Some(found) = declarations.last() {
            return Some(found);
        }
        if scope.kind() == SyntaxKind::FUNC {
            return None;
        }
    }
    None
}

/// Whether `node` declares `name` for code at `position`: a parameter or
/// variable that ends before it, or a loop variable whose body holds it.
/// Each declaration's value sits before `position`, so reading it never
/// comes back to the same use.
fn declares(node: &SyntaxNode, name: &str, position: TextSize) -> bool {
    let ends_before = node.text_range().end() <= position;
    let token = if let Some(each) = ast::ForStmt::cast(node.clone()) {
        let in_body = each
            .body()
            .is_some_and(|body| body.syntax().text_range().contains(position));
        each.variable().filter(|_| in_body)
    } else if let Some(var) = ast::Var::cast(node.clone()) {
        var.name().filter(|_| ends_before)
    } else {
        ast::Param::cast(node.clone())
            .and_then(|param| param.name())
            .filter(|_| ends_before)
    };
    token.is_some_and(|token| token.text() == name)
}

/// The member variable `name` of the class whose body holds `at`.
fn class_member(at: &SyntaxNode, name: &str) -> Option<SyntaxNode> {
    let body = at.ancestors().find(is_class_body)?;
    let members = body.children().filter_map(ast::Var::cast);
    let mut named = members.filter(|var| var.name().is_some_and(|n| n.text() == name));
    named.next().map(|var| var.syntax().clone())
}

/// Whether `node` is a function or a lambda, whose locals a name can be.
fn is_function(node: &SyntaxNode) -> bool {
    matches!(node.kind(), SyntaxKind::FUNC | SyntaxKind::LAMBDA)
}

/// Whether `node` holds a class's members: the file, or an inner class body.
fn is_class_body(node: &SyntaxNode) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::SOURCE_FILE | SyntaxKind::CLASS_BODY
    )
}
