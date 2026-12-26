//! What the objects a script names hold, from type hints, values and node
//! lookups: the receivers of its signal connections and its member variables.
use gdsyntax::ast::{self, AstNode};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::{Direction, TextSize};
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use super::node_access::node_access;
use crate::model::{MemberType, Object, Origin, Start, Step};

/// The functions that return an engine object. Every member read on that
/// object counts as the engine's too.
const ENGINE_GETTERS: [&str; 3] = ["get_tree", "get_viewport", "get_window"];

/// What `expr` is as a receiver. `None` when the script can't tell.
pub(super) fn object(tree: &SyntaxTree, expr: &ast::Expr) -> Option<Object> {
    match expr {
        ast::Expr::SelfExpr(_) => Some(own(expr.syntax(), Vec::new())),
        ast::Expr::Paren(paren) => object(tree, &paren.inner()?),
        ast::Expr::Name(name) => bare_name(tree, name),
        ast::Expr::Attribute(attribute) => read_member(tree, attribute),
        ast::Expr::Subscript(element) => read_element(tree, element),
        _ => Some(held(origin(tree, expr)?)),
    }
}

/// What `expr` is as the receiver of a call. A member of the class the
/// code sits in, `hud` or `self.hud`, counts as what its declaration says
/// it holds, and a name that class doesn't declare stays a member of its
/// object. `None` when the script can't tell, as for a local constant.
pub(super) fn call_receiver(tree: &SyntaxTree, expr: &ast::Expr) -> Option<Object> {
    let object = object(tree, expr)?;
    let (Start::Own { .. }, [Step::Member(member)]) = (&object.start, object.steps.as_slice())
    else {
        return Some(object);
    };
    let Some(declaration) = class_member(expr.syntax(), member) else {
        return Some(object);
    };
    Some(held(declared(tree, &declaration)?))
}

/// Whether the code at `at` sees a local `const` or a `match` binding `name`:
/// a constant declared earlier in a block around it, or a binding of a `match`
/// branch around it.
fn is_local_constant(at: &SyntaxNode, name: &str) -> bool {
    for node in at.ancestors() {
        // A function or a member variable ends the walk: past it are members.
        if node.parent().is_some_and(|parent| is_class_body(&parent)) {
            return false;
        }
        let mut earlier = node.siblings(Direction::Prev).skip(1);
        if binds(&node, name) || earlier.any(|sibling| is_constant_named(&sibling, name)) {
            return true;
        }
    }
    false
}

/// Whether `node` is a `match` branch whose own pattern binds `name`.
fn binds(node: &SyntaxNode, name: &str) -> bool {
    if node.kind() != SyntaxKind::MATCH_BRANCH {
        return false;
    }
    let patterns = node.children().filter(|n| n.kind() != SyntaxKind::SUITE);
    let mut bindings = patterns
        .flat_map(|pattern| pattern.descendants())
        .filter_map(ast::BindPattern::cast);
    bindings.any(|binding| binding.name().is_some_and(|n| n.text() == name))
}

/// Whether `node` is a `const` that declares `name`.
fn is_constant_named(node: &SyntaxNode, name: &str) -> bool {
    let constant = ast::Const::cast(node.clone());
    constant
        .and_then(|constant| constant.name())
        .is_some_and(|token| token.text() == name)
}

/// Whether `expr` names a variable the script declares with no type: a
/// parameter, local or loop variable in scope, or a member variable of the
/// class the code sits in, bare or through `self`.
pub(super) fn untyped_variable(expr: &ast::Expr) -> bool {
    declaration_of(expr).is_some_and(|declaration| is_untyped(&declaration))
}

/// The declaration of the variable `expr` names, bare or through `self`:
/// a local or parameter in scope, else a member variable of the class the
/// code sits in.
pub(super) fn declaration_of(expr: &ast::Expr) -> Option<SyntaxNode> {
    match expr {
        ast::Expr::Paren(paren) => declaration_of(&paren.inner()?),
        ast::Expr::Name(name) => {
            let token = name.name()?;
            let text = token.text();
            let at = name.syntax();
            local(at, text).or_else(|| {
                let member = class_member(at, text)?;
                (!is_local_constant(at, text)).then_some(member)
            })
        }
        ast::Expr::Attribute(attribute) => {
            let ast::Expr::SelfExpr(_) = unparenthesized(attribute.base()?)? else {
                return None;
            };
            class_member(attribute.syntax(), attribute.name()?.text())
        }
        _ => None,
    }
}

/// Whether `declaration` gives its variable no type: no `: Type`, no
/// `:=`, no typed array to loop over and no name or member chain as its
/// value, which may hold a `Callable`.
fn is_untyped(declaration: &SyntaxNode) -> bool {
    declared_type(declaration).is_none()
        && !infers_type(declaration)
        && !may_hold_callable(declaration)
}

/// Whether `declaration` takes its type from a value or a loop: a `var` or
/// parameter with `:=`, or a loop variable over a typed array.
pub(super) fn infers_type(declaration: &SyntaxNode) -> bool {
    if let Some(var) = ast::Var::cast(declaration.clone()) {
        return var.is_inferred();
    }
    if let Some(each) = ast::ForStmt::cast(declaration.clone()) {
        return element_type(&each).is_some();
    }
    // A parameter's `:` always starts its type or `:=`.
    let mut tokens = declaration.children_with_tokens();
    tokens.any(|element| element.kind() == SyntaxKind::COLON)
}

/// Whether `declaration` is a `var` whose value may hold a `Callable`: a
/// member chain such as `gen.set_parameter`, or a bare name such as a method
/// `spawn`.
fn may_hold_callable(declaration: &SyntaxNode) -> bool {
    let value = ast::Var::cast(declaration.clone())
        .and_then(|var| var.initializer())
        .and_then(unparenthesized);
    matches!(value, Some(ast::Expr::Attribute(_) | ast::Expr::Name(_)))
}

/// `expr` without the parentheses around it, at any depth. `None` when a
/// pair of parentheses holds nothing.
pub(super) fn unparenthesized(expr: ast::Expr) -> Option<ast::Expr> {
    match expr {
        ast::Expr::Paren(paren) => unparenthesized(paren.inner()?),
        expr => Some(expr),
    }
}

/// The class member variable `node` declares, with what it holds, when its
/// declaration says.
pub(super) fn member_type(tree: &SyntaxTree, node: &SyntaxNode) -> Option<MemberType> {
    let var = ast::Var::cast(node.clone()).filter(|_| is_member_variable(node))?;
    Some(MemberType {
        class: class_of(node),
        name: var.name()?.text().to_string(),
        origin: declared(tree, node)?,
    })
}

/// An object that starts at what a variable or value holds, with nothing
/// read on it yet.
const fn held(origin: Origin) -> Object {
    Object {
        start: Start::Held(origin),
        steps: Vec::new(),
    }
}

/// The object of the class that `at` sits in, with `steps` read on it.
pub(super) fn own(at: &SyntaxNode, steps: Vec<Step>) -> Object {
    Object {
        start: Start::Own {
            class: class_of(at),
        },
        steps,
    }
}

/// The inner class that `node` sits in, as `Outer.Inner`, or `None` for the
/// file.
fn class_of(node: &SyntaxNode) -> Option<String> {
    let mut classes: Vec<String> = node
        .ancestors()
        .filter_map(ast::Class::cast)
        .filter_map(|class| Some(class.name()?.text().to_string()))
        .collect();
    classes.reverse();
    (!classes.is_empty()).then(|| classes.join("."))
}

/// `attribute` as one more member read on its base's object. A member of an
/// engine getter's object stays the engine's.
fn read_member(tree: &SyntaxTree, attribute: &ast::AttributeExpr) -> Option<Object> {
    let mut object = object(tree, &attribute.base()?)?;
    if object.start != Start::Held(Origin::Engine) {
        let name = attribute.name()?.text().to_string();
        object.steps.push(Step::Member(name));
    }
    Some(object)
}

/// `element` as one more element read on its base's object. `None` on an
/// engine getter's object, since gdarch doesn't know what it holds.
fn read_element(tree: &SyntaxTree, element: &ast::SubscriptExpr) -> Option<Object> {
    let mut object = object(tree, &element.base()?)?;
    if object.start == Start::Held(Origin::Engine) {
        return None;
    }
    object.steps.push(Step::Element);
    Some(object)
}

/// The bare name `name`: what the local or parameter that declares it
/// holds, else a member of the object of the class it sits in. `None` for a
/// local constant.
fn bare_name(tree: &SyntaxTree, name: &ast::NameRef) -> Option<Object> {
    let text = name.name()?.text().to_string();
    match local(name.syntax(), &text) {
        Some(declaration) => local_object(tree, &declaration),
        None if is_local_constant(name.syntax(), &text) => None,
        None => Some(own(name.syntax(), vec![Step::Member(text)])),
    }
}

/// What the local or parameter `declaration` holds. An untyped local
/// holds what its value names, as in `var project := Global.project`.
fn local_object(tree: &SyntaxTree, declaration: &SyntaxNode) -> Option<Object> {
    if let Some(origin) = declared(tree, declaration) {
        return Some(held(origin));
    }
    let var = ast::Var::cast(declaration.clone())?;
    var.declared_type().is_none().then_some(())?;
    object(tree, &var.initializer()?)
}

/// What the value `expr` holds: `Foo.new()`, `x as Foo`, a node lookup, an
/// engine getter's object or a lambda.
fn origin(tree: &SyntaxTree, expr: &ast::Expr) -> Option<Origin> {
    match expr {
        ast::Expr::Paren(paren) => origin(tree, &paren.inner()?),
        ast::Expr::Cast(cast) => type_origin(&cast.target_type()?),
        ast::Expr::GetNode(get) => lookup(tree, get.syntax()),
        ast::Expr::Call(call) => call_origin(tree, call),
        ast::Expr::Lambda(_) => Some(Origin::callable()),
        _ => None,
    }
}

/// What the call `call` returns: an engine getter's object, a new object of
/// a class, a `Callable` or a node lookup's node.
fn call_origin(tree: &SyntaxTree, call: &ast::CallExpr) -> Option<Origin> {
    match call.callee()? {
        ast::Expr::Name(name) if ENGINE_GETTERS.contains(&name.name()?.text()) => {
            Some(Origin::Engine)
        }
        ast::Expr::Name(name) if name.name()?.text() == "Callable" => Some(Origin::callable()),
        ast::Expr::Attribute(method) => method_origin(tree, call, &method),
        _ => lookup(tree, call.syntax()),
    }
}

/// What the method call `call`, whose callee is `method`, returns.
fn method_origin(
    tree: &SyntaxTree,
    call: &ast::CallExpr,
    method: &ast::AttributeExpr,
) -> Option<Origin> {
    let (on, name) = (method.base()?, method.name()?);
    if let ast::Expr::Name(class) = &on
        && name.text() == "new"
    {
        return Some(Origin::Class(class.name()?.text().to_string()));
    }
    // `get_tree()` returns the engine's tree whatever node it is called on.
    let on_engine = object(tree, &on).is_some_and(|o| o.start == Start::Held(Origin::Engine));
    if on_engine || ENGINE_GETTERS.contains(&name.text()) {
        return Some(Origin::Engine);
    }
    lookup(tree, call.syntax())
}

/// The node lookup `node` makes, keyed as its node access.
fn lookup(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Origin> {
    let access = node_access(tree, node)?;
    Some(Origin::Lookup {
        line: access.span.line,
        text: access.text,
    })
}

/// An object of the type `written`: `Foo`, `Foo.Inner`, `Array[Foo]` or
/// `Dictionary[Key, Foo]`.
fn type_origin(written: &ast::Type) -> Option<Origin> {
    let class = type_name(written)?;
    let element = written.arguments().last();
    Some(match element.as_ref().and_then(type_name) {
        Some(element) => Origin::Collection { class, element },
        None => Origin::Class(class),
    })
}

/// The name `written` gives, without what is in its brackets.
fn type_name(written: &ast::Type) -> Option<String> {
    let names: Vec<String> = written.names().map(|n| n.text().to_string()).collect();
    (!names.is_empty()).then(|| names.join("."))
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
pub(super) fn declared_type(declaration: &SyntaxNode) -> Option<ast::Type> {
    ast::Var::cast(declaration.clone())
        .and_then(|var| var.declared_type())
        .or_else(|| ast::Param::cast(declaration.clone())?.declared_type())
        .or_else(|| ast::ForStmt::cast(declaration.clone())?.declared_type())
}

/// `Foo` when `each` loops over a variable that declares `Array[Foo]`,
/// bare or through `self`.
fn element_type(each: &ast::ForStmt) -> Option<ast::Type> {
    let declaration = declaration_of(&each.iterable()?)?;
    declared_type(&declaration)?.arguments().next()
}

/// The declaration of the local or parameter `name` that `at` sees: a
/// variable declared earlier in a block around it, a loop variable whose
/// body holds it, or a parameter of the function or a lambda around it. A
/// lambda sees the locals of the code around it.
fn local(at: &SyntaxNode, name: &str) -> Option<SyntaxNode> {
    let position = at.text_range().start();
    for node in at.ancestors() {
        if let Some(found) = scope_variable(&node, name, position) {
            return Some(found);
        }
        // A function or a member variable ends the walk: past it are members.
        if node.parent().is_some_and(|parent| is_class_body(&parent)) {
            return None;
        }
        let mut earlier = node.siblings(Direction::Prev).skip(1);
        if let Some(found) = earlier.find(|sibling| var_named(sibling, name)) {
            return Some(found);
        }
    }
    None
}

/// The declaration of the parameter or loop variable `name` that `node`
/// gives code at `position`: a parameter that ends before it, or a loop
/// variable whose body holds it. A setter's parameter gives its property
/// when that has a type, which Godot copies to the parameter
/// (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 1425-1428;
/// 4.8-stable, lines 1449-1452), else itself. Each
/// declaration's value sits before `position`, so reading it never comes
/// back to the same use.
fn scope_variable(node: &SyntaxNode, name: &str, position: TextSize) -> Option<SyntaxNode> {
    if let Some(each) = ast::ForStmt::cast(node.clone()) {
        let in_body = each.body()?.syntax().text_range().contains(position);
        let named = each
            .variable()
            .is_some_and(|variable| variable.text() == name);
        return (in_body && named).then(|| node.clone());
    }
    if let Some(setter) = ast::Setter::cast(node.clone()) {
        let params = setter.params()?;
        let mut params = params.params();
        let param = params.find(|param| param.name().is_some_and(|n| n.text() == name))?;
        let property = node.ancestors().find(|n| n.kind() == SyntaxKind::VAR)?;
        let is_typed = declared_type(&property).is_some() || infers_type(&property);
        return Some(if is_typed {
            property
        } else {
            param.syntax().clone()
        });
    }
    let params = ast::Func::cast(node.clone())
        .and_then(|func| func.params())
        .or_else(|| ast::LambdaExpr::cast(node.clone())?.params())?;
    let mut earlier = params
        .params()
        .filter(|param| param.syntax().text_range().end() <= position);
    let param = earlier.find(|param| param.name().is_some_and(|n| n.text() == name))?;
    Some(param.syntax().clone())
}

/// Whether `node` is a `var` statement that declares `name`.
fn var_named(node: &SyntaxNode, name: &str) -> bool {
    let var = ast::Var::cast(node.clone());
    var.and_then(|var| var.name())
        .is_some_and(|token| token.text() == name)
}

/// The member variable `name` of the class whose body holds `at`.
fn class_member(at: &SyntaxNode, name: &str) -> Option<SyntaxNode> {
    let body = at.ancestors().find(is_class_body)?;
    let members = body.children().filter_map(ast::Var::cast);
    let mut named = members.filter(|var| var.name().is_some_and(|n| n.text() == name));
    named.next().map(|var| var.syntax().clone())
}

/// Whether the code at `at` sees a constant or an inner class `name`, which
/// hides a project class of that name.
pub(super) fn hides_class(at: &SyntaxNode, name: &str) -> bool {
    let bodies = at.ancestors().filter(is_class_body);
    let mut members = bodies
        .flat_map(|body| body.children())
        .filter_map(constant_or_class);
    is_local_constant(at, name) || members.any(|member| member.text() == name)
}

/// The name `node` declares when it is a `const` or an inner class.
fn constant_or_class(node: SyntaxNode) -> Option<SyntaxToken> {
    match ast::Const::cast(node.clone()) {
        Some(constant) => constant.name(),
        None => ast::Class::cast(node)?.name(),
    }
}

/// The name of `written`, or `None` for a dotted type.
pub(super) fn sole_name(written: &ast::Type) -> Option<SyntaxToken> {
    let mut names = written.names();
    let name = names.next()?;
    names.next().is_none().then_some(name)
}

/// The node that the type `written` belongs to, past the type it is an
/// argument of, if any.
pub(super) fn holder(written: &SyntaxNode) -> Option<SyntaxNode> {
    let mut around = written.ancestors();
    around.find(|n| !matches!(n.kind(), SyntaxKind::TYPE | SyntaxKind::TYPE_ARGS))
}

/// Whether `node` declares a member variable of a class.
pub(super) fn is_member_variable(node: &SyntaxNode) -> bool {
    node.kind() == SyntaxKind::VAR && node.parent().is_some_and(|parent| is_class_body(&parent))
}

/// Whether `node` holds a class's members: the file, or an inner class body.
fn is_class_body(node: &SyntaxNode) -> bool {
    matches!(
        node.kind(),
        SyntaxKind::SOURCE_FILE | SyntaxKind::CLASS_BODY
    )
}
