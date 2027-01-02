//! The gdsyntax adapter: turns one `.gd` file into owned, unresolved facts.
//! This is the only module that names gdsyntax.
use std::collections::HashSet;
use std::iter;

use gdsyntax::ast::{self, AstNode, Member};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::WalkEvent;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use crate::model::{
    Declaration, DeclarationKind, Mechanism, ParseError, Reference, ScriptFacts, Span, Target,
    WrittenName, class_path, without_bom,
};

mod calls;
mod classes;
mod comments;
mod existing_values;
mod kept_types;
mod members;
mod node_access;
mod objects;
mod resource_paths;
mod signals;

/// Facts about the script at project-relative `path`.
pub(crate) fn extract(path: &str, bytes: &[u8]) -> ScriptFacts {
    let tree = gdsyntax::parse_bytes(without_bom(bytes));
    let mut facts = ScriptFacts {
        path: path.to_string(),
        parse_error: tree.errors().into_iter().next().map(|error| ParseError {
            line: error.start.line,
            column: error.start.column,
            message: error.message,
        }),
        comments: comments::comments(&tree),
        ..ScriptFacts::default()
    };
    let file = tree.file();
    if let Some(name) = file.class_name().and_then(|class_name| class_name.name()) {
        facts
            .declarations
            .push(declaration(&tree, DeclarationKind::ClassName, &name, None));
    }
    declarations(&tree, file.members(), None, &mut facts.declarations);
    references(&tree, &mut facts.references, &mut facts.class_names);
    for node in tree.root().descendants() {
        node_facts(&tree, &node, &mut facts);
    }
    facts
}

/// Adds what `node` itself holds to `facts`: a node access, a signal use,
/// a name in a string, a member variable type, the name of a kept type, a
/// type of an existing value, a resource path, a call, an emit or a write.
fn node_facts(tree: &SyntaxTree, node: &SyntaxNode, facts: &mut ScriptFacts) {
    facts
        .node_accesses
        .extend(node_access::node_access(tree, node));
    facts
        .private_accesses
        .extend(members::private_access(tree, node));
    facts
        .signals_by_name
        .extend(members::signal_by_name(tree, node));
    facts
        .members_by_name
        .extend(members::member_by_name(tree, node));
    facts.signal_uses.extend(signals::signal_use(tree, node));
    facts.relays.extend(signals::relay(tree, node));
    facts.member_types.extend(objects::member_type(tree, node));
    facts.kept_types.extend(kept_types::kept_type(tree, node));
    facts
        .existing_value_types
        .extend(existing_values::existing_value_type(tree, node));
    facts
        .resource_paths
        .extend(resource_paths::resource_path(tree, node));
    let call = calls::call(tree, node);
    facts
        .emits
        .extend(call.as_ref().and_then(|call| calls::emit(node, call)));
    facts.writes.extend(calls::write(tree, node, call.as_ref()));
    facts.calls.extend(call);
}

/// Where `token` sits.
fn token_span(tree: &SyntaxTree, token: &SyntaxToken) -> Span {
    between(tree, token, token)
}

/// Where `node` sits, from its first to its last token that isn't trivia.
/// `None` for a node with no such token.
fn node_span(tree: &SyntaxTree, node: &SyntaxNode) -> Option<Span> {
    // Walk in from both ends: a full walk would cost the whole subtree, and
    // calls nest.
    let range = node.text_range();
    let forward = iter::successors(node.first_token(), SyntaxToken::next_token);
    let mut forward = forward.take_while(|token| token.text_range().end() <= range.end());
    let first = forward.find(|token| !token.kind().is_trivia())?;
    let backward = iter::successors(node.last_token(), SyntaxToken::prev_token);
    let mut backward = backward.take_while(|token| token.text_range().start() >= range.start());
    let last = backward.find(|token| !token.kind().is_trivia())?;
    Some(between(tree, &first, &last))
}

/// From the start of `first` to the end of `last`.
fn between(tree: &SyntaxTree, first: &SyntaxToken, last: &SyntaxToken) -> Span {
    let start = tree.position(first.text_range().start().into());
    let end = tree.position(last.text_range().end().into());
    Span {
        line: start.line,
        column: start.column,
        end_line: end.line,
        end_column: end.column,
    }
}

fn declaration(
    tree: &SyntaxTree,
    kind: DeclarationKind,
    name: &SyntaxToken,
    class: Option<&str>,
) -> Declaration {
    Declaration {
        kind,
        name: name.text().to_string(),
        span: token_span(tree, name),
        public: !name.text().starts_with('_'),
        class: class.map(str::to_string),
        literal: None,
    }
}

fn declarations(
    tree: &SyntaxTree,
    members: impl Iterator<Item = Member>,
    class: Option<&str>,
    out: &mut Vec<Declaration>,
) {
    for member in members {
        let Some(name) = member.name() else {
            let values = unnamed_enum_values(&member).into_iter();
            out.extend(
                values.map(|value| declaration(tree, DeclarationKind::Const, &value, class)),
            );
            continue;
        };
        let kind = match &member {
            Member::Var(var) if var.is_static() => DeclarationKind::StaticVar,
            Member::Var(_) if member.annotations().any(|a| is_export(&a)) => {
                DeclarationKind::ExportVar
            }
            Member::Var(_) => DeclarationKind::Var,
            Member::Const(_) => DeclarationKind::Const,
            Member::Signal(_) => DeclarationKind::Signal,
            Member::Enum(_) => DeclarationKind::Enum,
            Member::Func(func) if func.is_static() => DeclarationKind::StaticFunc,
            Member::Func(_) => DeclarationKind::Func,
            Member::Class(_) => DeclarationKind::Class,
            _ => continue,
        };
        out.push(Declaration {
            literal: const_literal(&member),
            ..declaration(tree, kind, &name, class)
        });
        let Member::Class(inner) = member else {
            continue;
        };
        let Some(body) = inner.body() else { continue };
        let path = class_path(class, name.text());
        declarations(tree, body.members(), Some(&path), out);
    }
}

/// The string of `member` when it is a `const` that one string literal
/// sets.
fn const_literal(member: &Member) -> Option<String> {
    let Member::Const(constant) = member else {
        return None;
    };
    let (value, _) = string_literal(&constant.initializer()?)?;
    Some(value)
}

/// The values of `member` when it is an unnamed `enum { A, B }`, which
/// declares them as constants of its class.
fn unnamed_enum_values(member: &Member) -> Vec<SyntaxToken> {
    match member {
        Member::Enum(enumeration) if enumeration.name().is_none() => enumeration
            .values()
            .filter_map(|value| value.name())
            .collect(),
        _ => Vec::new(),
    }
}

/// The names `member` declares in its class: its own, or an unnamed enum's
/// values.
fn member_names(member: &Member) -> Vec<SyntaxToken> {
    member
        .name()
        .map_or_else(|| unnamed_enum_values(member), |name| vec![name])
}

fn is_export(annotation: &ast::Annotation) -> bool {
    annotation
        .name()
        .is_some_and(|name| name.text().starts_with("@export"))
}

/// Adds the references of `tree` to `out`: `extends`, class names that no
/// enclosing scope declares, and `preload`/`load` with a literal path or a
/// constant. Adds each name it writes where code can name a class to
/// `class_names`.
fn references(tree: &SyntaxTree, out: &mut Vec<Reference>, class_names: &mut Vec<WrittenName>) {
    // The names each enclosing class or function declares.
    let mut scopes: Vec<Scope> = Vec::new();
    // The names of the enclosing inner classes, outermost first.
    let mut classes: Vec<String> = Vec::new();
    for event in tree.root().preorder() {
        let node = match event {
            WalkEvent::Enter(node) => node,
            WalkEvent::Leave(node) => {
                leave(&node, &mut scopes, &mut classes);
                continue;
            }
        };
        if is_scope(&node) {
            scopes.push(Scope {
                names: scope_names(&node),
                local: is_local_scope(&node),
            });
        }
        if let Some(class) = ast::Class::cast(node.clone()) {
            let name = class
                .name()
                .map_or_else(String::new, |name| name.text().to_string());
            classes.push(name);
        }
        class_names.extend(classes::written_name(tree, &node, &scopes));
        if let Some((mechanism, target, token)) = reference(&node, &scopes) {
            out.push(Reference {
                mechanism,
                target,
                span: token_span(tree, &token),
                class: (!classes.is_empty()).then(|| classes.join(".")),
            });
        }
    }
}

/// Pops the scope or the inner class that `node` opened, if any.
fn leave(node: &SyntaxNode, scopes: &mut Vec<Scope>, classes: &mut Vec<String>) {
    if is_scope(node) {
        scopes.pop();
    }
    if node.kind() == SyntaxKind::CLASS {
        classes.pop();
    }
}

/// The reference `node` makes, with the token whose line it reports.
fn reference(node: &SyntaxNode, scopes: &[Scope]) -> Option<(Mechanism, Target, SyntaxToken)> {
    if let Some(extends) = ast::Extends::cast(node.clone()) {
        return extends_reference(&extends);
    }
    if let Some(name) = ast::Type::cast(node.clone()).and_then(|t| t.names().next()) {
        let named = name.kind() != SyntaxKind::VOID_KW && !shadowed(scopes, name.text());
        return named.then(|| class_reference(name));
    }
    if let Some(name) = ast::NameRef::cast(node.clone()).and_then(|n| n.name()) {
        // A called name is a function: GDScript never calls a class.
        let called = node.parent().is_some_and(|p| p.kind() == SyntaxKind::CALL)
            && node.prev_sibling().is_none();
        let kept = !called && !is_lua_key(node) && !shadowed(scopes, name.text());
        return kept.then(|| value_reference(name));
    }
    if let Some(preload) = ast::PreloadExpr::cast(node.clone()) {
        let argument = preload.path()?;
        let (target, token) = path_or_constant(&argument, scopes)?;
        return Some((Mechanism::Preload, target, token));
    }
    ast::CallExpr::cast(node.clone()).and_then(|call| load_reference(&call, scopes))
}

fn extends_reference(extends: &ast::Extends) -> Option<(Mechanism, Target, SyntaxToken)> {
    let names: Vec<SyntaxToken> = extends.names().collect();
    let class = names
        .iter()
        .map(SyntaxToken::text)
        .collect::<Vec<_>>()
        .join(".");
    if let Some(path) = extends.path() {
        let value = gdsyntax::literal::string_value(path.text())?;
        let target = if class.is_empty() {
            Target::Path(value)
        } else {
            Target::PathClass { path: value, class }
        };
        return Some((Mechanism::Extends, target, path));
    }
    Some((
        Mechanism::Extends,
        Target::Class(class),
        names.first()?.clone(),
    ))
}

/// Whether `node` is the key of a Lua-style dictionary entry, `{key = 1}`,
/// which names no value.
fn is_lua_key(node: &SyntaxNode) -> bool {
    let lua_entry = node
        .parent()
        .and_then(ast::DictEntry::cast)
        .is_some_and(|entry| entry.is_lua_style());
    lua_entry && node.prev_sibling().is_none()
}

fn class_reference(name: SyntaxToken) -> (Mechanism, Target, SyntaxToken) {
    (
        Mechanism::ClassRef,
        Target::Class(name.text().to_string()),
        name,
    )
}

fn value_reference(name: SyntaxToken) -> (Mechanism, Target, SyntaxToken) {
    (
        Mechanism::ClassRef,
        Target::Value(name.text().to_string()),
        name,
    )
}

fn load_reference(
    call: &ast::CallExpr,
    scopes: &[Scope],
) -> Option<(Mechanism, Target, SyntaxToken)> {
    let (callee, engine_name) = call.callee().and_then(load_callee)?;
    if shadowed(scopes, engine_name) {
        return None;
    }
    let argument = call.arguments().next();
    let (target, token) = argument
        .and_then(|argument| path_or_constant(&argument, scopes))
        .unwrap_or((Target::Expression, callee));
    Some((Mechanism::Load, target, token))
}

/// A load argument as a literal path target, else as a constant target,
/// with the token whose line it reports.
fn path_or_constant(argument: &ast::Expr, scopes: &[Scope]) -> Option<(Target, SyntaxToken)> {
    string_literal(argument)
        .map(|(path, token)| (Target::Path(path), token))
        .or_else(|| constant(argument, scopes))
}

/// A `Class.NAME` or a bare `NAME` argument, as a constant target with its
/// first name token. `None` when a declaration hides the class, or a local
/// hides the bare name. A class member doesn't hide a bare name: it is the
/// constant the resolver looks for.
fn constant(argument: &ast::Expr, scopes: &[Scope]) -> Option<(Target, SyntaxToken)> {
    match argument {
        ast::Expr::Name(name) => bare_constant(name.name()?, scopes),
        ast::Expr::Attribute(attribute) => class_constant(attribute, scopes),
        _ => None,
    }
}

/// A bare `NAME` as a constant target. `None` when a parameter or local
/// hides it.
fn bare_constant(name: SyntaxToken, scopes: &[Scope]) -> Option<(Target, SyntaxToken)> {
    let local = scopes
        .iter()
        .any(|scope| scope.local && scope.names.contains(name.text()));
    (!local).then(|| (Target::Constant(name.text().to_string()), name))
}

/// A `Class.NAME` as a constant target with the class's token. `None` when
/// the base is no plain name, or a declaration hides the class.
fn class_constant(
    attribute: &ast::AttributeExpr,
    scopes: &[Scope],
) -> Option<(Target, SyntaxToken)> {
    let Some(ast::Expr::Name(base)) = attribute.base() else {
        return None;
    };
    let (class, constant) = (base.name()?, attribute.name()?);
    let written = format!("{}.{}", class.text(), constant.text());
    (!shadowed(scopes, class.text())).then_some((Target::Constant(written), class))
}

/// The function's name token when `callee` is `load`, `ResourceLoader.load`
/// or `ResourceLoader.load_threaded_request`, and the name a script
/// declaration would shadow (`load` or `ResourceLoader`).
fn load_callee(callee: ast::Expr) -> Option<(SyntaxToken, &'static str)> {
    match callee {
        ast::Expr::Name(name) => name
            .name()
            .filter(|n| n.text() == "load")
            .map(|n| (n, "load")),
        ast::Expr::Attribute(attribute) => {
            let Some(ast::Expr::Name(base)) = attribute.base() else {
                return None;
            };
            if base.name().is_none_or(|b| b.text() != "ResourceLoader") {
                return None;
            }
            let method = attribute
                .name()
                .filter(|m| matches!(m.text(), "load" | "load_threaded_request"))?;
            Some((method, "ResourceLoader"))
        }
        _ => None,
    }
}

fn shadowed(scopes: &[Scope], name: &str) -> bool {
    scopes.iter().any(|scope| scope.names.contains(name))
}

/// The names a file, class body, enum or function declares.
struct Scope {
    names: HashSet<String>,
    /// A function's scope, whose names are its parameters and locals.
    local: bool,
}

/// Whether `node` opens a function's scope.
fn is_local_scope(node: &SyntaxNode) -> bool {
    use SyntaxKind::{FUNC, GETTER, LAMBDA, SETTER};
    matches!(node.kind(), FUNC | LAMBDA | SETTER | GETTER)
}

fn string_literal(expr: &ast::Expr) -> Option<(String, SyntaxToken)> {
    let ast::Expr::Literal(literal) = expr else {
        return None;
    };
    let token = literal.token().filter(|t| t.kind() == SyntaxKind::STRING)?;
    Some((gdsyntax::literal::string_value(token.text())?, token))
}

fn is_scope(node: &SyntaxNode) -> bool {
    use SyntaxKind::{CLASS_BODY, ENUM, FUNC, GETTER, LAMBDA, SETTER, SOURCE_FILE};
    matches!(
        node.kind(),
        SOURCE_FILE | CLASS_BODY | ENUM | FUNC | LAMBDA | SETTER | GETTER
    )
}

/// The names a file, class body, enum or function declares, which hide
/// project classes inside it. A named enum's values are bare names only in
/// its own value expressions.
// shortcut: a function's locals hide a name in the whole function, not only
// after their declaration, and a nested lambda's parameters and locals hide it
// in the enclosing function too. Upgrade if a false negative shows up in a corpus.
fn scope_names(node: &SyntaxNode) -> HashSet<String> {
    if let Some(file) = ast::SourceFile::cast(node.clone()) {
        texts(file.members().flat_map(|m| member_names(&m)))
    } else if let Some(body) = ast::ClassBody::cast(node.clone()) {
        texts(body.members().flat_map(|m| member_names(&m)))
    } else if let Some(enumeration) = ast::Enum::cast(node.clone()) {
        texts(enumeration.values().filter_map(|value| value.name()))
    } else {
        texts(node.descendants().filter_map(local_name))
    }
}

/// The text of each of `tokens`.
fn texts(tokens: impl Iterator<Item = SyntaxToken>) -> HashSet<String> {
    tokens.map(|token| token.text().to_string()).collect()
}

/// The name a parameter, local `var` or `const`, `for` variable or `match`
/// binding declares.
fn local_name(n: SyntaxNode) -> Option<SyntaxToken> {
    if let Some(param) = ast::Param::cast(n.clone()) {
        param.name()
    } else if let Some(var) = ast::Var::cast(n.clone()) {
        var.name()
    } else if let Some(constant) = ast::Const::cast(n.clone()) {
        constant.name()
    } else if let Some(each) = ast::ForStmt::cast(n.clone()) {
        each.variable()
    } else {
        ast::BindPattern::cast(n).and_then(|bind| bind.name())
    }
}

#[cfg(test)]
mod tests {
    #![expect(clippy::disallowed_methods, reason = "the test reads its fixture")]

    use super::*;
    use crate::model::{Object, Origin, Start};

    #[test]
    fn a_byte_order_mark_takes_no_column() {
        let facts = extract("a.gd", b"\xEF\xBB\xBFclass_name A\n");
        assert_eq!(facts.declarations[0].span.column, 12);
    }

    #[test]
    fn extract_reads_declarations_and_open_references() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/fixtures/facts/player.gd"
        );
        let facts = extract("player.gd", &std::fs::read(path).unwrap());
        insta::assert_json_snapshot!(facts);
    }

    #[test]
    fn extract_reports_where_a_broken_file_first_fails_to_parse() {
        let facts = extract("broken.gd", b"extends Base\nfunc (:\nvar x: Item\n");
        let error = facts.parse_error.expect("the file is broken");
        assert_eq!((error.line, error.column), (2, 1), "{}", error.message);
        assert!(extract("ok.gd", b"extends Base\n").parse_error.is_none());
    }

    /// Godot 4.8 moved its identifier tables to Unicode 18, which made U+0558
    /// and U+058B identifier characters (`core/string/char_range.cpp`,
    /// 4.7-stable line 65; 4.8-stable lines 65 and 67).
    #[test]
    fn a_unicode_18_identifier_parses() {
        let facts = extract("a.gd", "var \u{558}\u{58B} = 1\n".as_bytes());
        assert_eq!(facts.parse_error.map(|error| error.message), None);
    }

    #[test]
    fn extract_tells_names_in_type_position_from_names_used_as_values() {
        let source =
            b"extends Actor\nvar a: Health\nfunc f(p):\n\tif a is Boss: Rocket.new()\n\tload(p)\n";
        let facts = extract("a.gd", source);
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?} {:?}", r.mechanism, r.target))
            .collect();
        assert_eq!(
            targets,
            [
                r#"Extends Class("Actor")"#,
                r#"ClassRef Class("Health")"#,
                r#"ClassRef Class("Boss")"#,
                r#"ClassRef Value("Rocket")"#,
                "Load Expression",
            ]
        );
    }

    #[test]
    fn extract_records_the_inner_class_each_reference_sits_in() {
        let source =
            b"extends Outer.Base\nclass A extends B:\n\tclass C:\n\t\tvar x: D\n\tvar y = e\n";
        let facts = extract("a.gd", source);
        let found: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?} {:?}", r.target, r.class))
            .collect();
        assert_eq!(
            found,
            [
                r#"Class("Outer.Base") None"#,
                r#"Class("B") Some("A")"#,
                r#"Class("D") Some("A.C")"#,
                r#"Value("e") Some("A")"#,
            ]
        );
    }

    #[test]
    fn extract_declares_the_values_of_an_unnamed_enum_and_skips_lua_keys() {
        let source =
            b"enum { A, B }\nclass In:\n\tenum { C }\nvar d = {k = A, j = C}\nvar e = {B: v}\n";
        let facts = extract("a.gd", source);
        let declared: Vec<_> = facts
            .declarations
            .iter()
            .map(|d| format!("{:?} {} {:?}", d.kind, d.name, d.class))
            .collect();
        assert_eq!(
            declared,
            [
                "Const A None",
                "Const B None",
                "Class In None",
                r#"Const C Some("In")"#,
                "Var d None",
                "Var e None",
            ]
        );
        // `C` belongs to `In`, `v` to no one, and `k` and `j` are keys.
        let values: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert_eq!(values, [r#"Value("C")"#, r#"Value("v")"#]);
    }

    #[test]
    fn extract_hides_a_setter_parameter_and_keeps_a_dotted_path_extends() {
        let source =
            b"extends \"res://lib.gd\".Inner.Deep\nvar hp: int:\n\tset(value):\n\t\thp = value\n";
        let facts = extract("a.gd", source);
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert_eq!(
            targets,
            [
                r#"PathClass { path: "res://lib.gd", class: "Inner.Deep" }"#,
                r#"Class("int")"#,
            ]
        );
    }

    #[test]
    fn extract_hides_a_named_enum_value_inside_its_enum() {
        let facts = extract("a.gd", b"enum Flags { A = 1, B = A * 2 }\nvar c = A\n");
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert_eq!(targets, [r#"Value("A")"#], "only the use outside the enum");
    }

    fn loads(source: &[u8]) -> Vec<String> {
        extract("a.gd", source)
            .references
            .iter()
            .filter(|r| r.mechanism == Mechanism::Load)
            .map(|r| format!("{:?} {}", r.target, r.span.line))
            .collect()
    }

    #[test]
    fn extract_reads_resource_loader_calls_as_loads() {
        let source = b"func f():\n\tResourceLoader.load(\"res://a.tscn\")\n\tResourceLoader.load_threaded_request(\"res://b.tscn\")\n";
        assert_eq!(
            loads(source),
            [r#"Path("res://a.tscn") 2"#, r#"Path("res://b.tscn") 3"#]
        );
    }

    #[test]
    fn extract_counts_a_resource_loader_call_on_a_variable_as_unresolved() {
        let source =
            b"func f(p):\n\tResourceLoader.load(p)\n\tResourceLoader.load_threaded_request(p)\n";
        assert_eq!(loads(source), ["Expression 2", "Expression 3"]);
    }

    #[test]
    fn extract_keeps_a_constant_load_argument_unless_a_local_hides_it() {
        let source = b"const ICON = \"res://i.tres\"\nfunc f(Lib):\n\tload(Library.ADD)\n\tload(ICON)\n\tpreload(Library.ADD)\n\tload(Lib.ADD)\n\tvar ICON2 = 1\n\tload(ICON2)\n\tload(Library.A.B)\n";
        let facts = extract("a.gd", source);
        let found: Vec<_> = facts
            .references
            .iter()
            .filter(|r| matches!(r.mechanism, Mechanism::Load | Mechanism::Preload))
            .map(|r| format!("{:?} {:?} {}", r.mechanism, r.target, r.span.line))
            .collect();
        assert_eq!(
            found,
            [
                r#"Load Constant("Library.ADD") 3"#,
                r#"Load Constant("ICON") 4"#,
                r#"Preload Constant("Library.ADD") 5"#,
                "Load Expression 6",
                "Load Expression 8",
                "Load Expression 9",
            ]
        );
    }

    #[test]
    fn extract_records_the_literal_of_a_constant_one_string_literal_sets() {
        let source = b"const A = \"res://a.tres\"\nconst B: String = \"uid://b\"\nconst C = \"res://\" + \"c\"\nvar D = \"res://d\"\nclass In:\n\tconst E = \"e.tres\"\n";
        let facts = extract("a.gd", source);
        let values: Vec<_> = facts
            .declarations
            .iter()
            .map(|d| format!("{} {:?}", d.name, d.literal))
            .collect();
        assert_eq!(
            values,
            [
                r#"A Some("res://a.tres")"#,
                r#"B Some("uid://b")"#,
                "C None",
                "D None",
                "In None",
                r#"E Some("e.tres")"#,
            ]
        );
    }

    #[test]
    fn extract_skips_a_resource_loader_that_a_script_declares() {
        let member = b"var ResourceLoader\nfunc f():\n\tResourceLoader.load(\"res://a.tscn\")\n";
        let local =
            b"func f(ResourceLoader):\n\tResourceLoader.load_threaded_request(\"res://a.tscn\")\n";
        assert_eq!(loads(member), Vec::<String>::new());
        assert_eq!(loads(local), Vec::<String>::new());
    }

    #[test]
    fn extract_records_complete_resource_path_literals_but_not_built_ones() {
        let source = b"const A = preload(\"res://a.tscn\")\nvar b = \"uid://b\"\nvar c = \"res://c_%d.tscn\" % 1\nvar d = \"res://d/\" + name\nvar e = &\"res://e\"\nvar f = \"user://f\"\n";
        let paths: Vec<String> = extract("a.gd", source)
            .resource_paths
            .iter()
            .map(|path| format!("{} {}", path.path, path.span.line))
            .collect();
        assert_eq!(paths, ["res://a.tscn 1", "uid://b 2"]);
    }

    #[test]
    fn extract_skips_a_format_template_and_a_bare_scheme() {
        let source = b"var a = \"res://a/%s.png\"\nvar b = \"uid://\"\nvar c = \"uid://c\"\n";
        let paths: Vec<String> = extract("a.gd", source)
            .resource_paths
            .iter()
            .map(|path| path.path.clone())
            .collect();
        assert_eq!(paths, ["uid://c"]);
    }

    #[test]
    fn extract_makes_no_dependency_from_a_scene_change() {
        // A menu and the level it opens would form a false cycle.
        let source = b"func f():\n\tget_tree().change_scene_to_file(\"res://level.tscn\")\n";
        let facts = extract("a.gd", source);
        let paths: Vec<_> = facts
            .references
            .iter()
            .filter(|r| matches!(r.target, Target::Path(_)))
            .map(|r| format!("{:?} {:?}", r.mechanism, r.target))
            .collect();
        assert_eq!(paths, Vec::<String>::new());
    }

    fn accesses(source: &str) -> Vec<String> {
        let facts = extract("a.gd", source.as_bytes());
        let accesses = facts.node_accesses.iter();
        accesses
            .map(|a| {
                format!(
                    "{} {:?} {:?} {:?} {}",
                    a.span.line, a.kind, a.receiver, a.path, a.text
                )
            })
            .collect()
    }

    #[test]
    fn extract_records_each_node_lookup_with_its_receiver_and_path() {
        let source = "func f(path):\n\t$A/B\n\t%Hud.get_node(\"Label\")\n\tget_parent().get_parent()\n\tself.get_node_or_null(  \"../X\" )\n\thas_node(path)\n\tfind_child(\"x\")\n\towner.find_children(\"*\")\n\tget_tree().root\n\tget_tree().get_root()\n\t$\"../Y\"\n\t$%A/%B\n\tget_node(^\"C\")\n";
        assert_eq!(
            accesses(source),
            [
                r#"2 Dollar None Some("A/B") $A/B"#,
                r#"3 GetNode Some("%Hud") Some("Label") %Hud.get_node("Label")"#,
                r#"3 Unique None Some("%Hud") %Hud"#,
                r#"4 GetParent Some("get_parent()") None get_parent().get_parent()"#,
                "4 GetParent None None get_parent()",
                r#"5 GetNodeOrNull Some("self") Some("../X") self.get_node_or_null( "../X" )"#,
                "6 HasNode None None has_node(path)",
                r#"7 FindChild None None find_child("x")"#,
                r#"8 FindChildren Some("owner") None owner.find_children("*")"#,
                r#"9 TreeRoot Some("get_tree()") None get_tree().root"#,
                r#"10 TreeRoot Some("get_tree()") None get_tree().get_root()"#,
                r#"11 Dollar None Some("../Y") $"../Y""#,
                r#"12 Unique None Some("%A/%B") $%A/%B"#,
                r#"13 GetNode None Some("C") get_node(^"C")"#,
            ]
        );
    }

    fn uses(source: &str) -> Vec<String> {
        let facts = extract("a.gd", source.as_bytes());
        let accesses = facts.node_accesses.iter();
        accesses.map(|a| format!("{:?}", a.used_as)).collect()
    }

    #[test]
    fn extract_records_how_the_script_uses_a_lookup_result() {
        let source = "func f(a, b):\n\tif a.get_parent():\n\t\tpass\n\tvar s := a.get_parent() == b\n\tif not (a.get_parent()):\n\t\tpass\n\tif a.get_parent().visible:\n\t\tpass\n\ta.get_parent().remove_child(a)\n\t(a.get_parent() as Control).visible = true\n\tvar x = 1 if a.get_parent() else a.get_parent()\n";
        assert_eq!(
            uses(source),
            [
                "Tested",
                "Tested",
                "Tested",
                r#"Member("visible")"#,
                r#"Member("remove_child")"#,
                "Value",
                "Tested",
                "Value",
            ]
        );
    }

    #[test]
    fn extract_records_the_call_made_on_a_lookup_result() {
        let source = "func f(a, popup):\n\tget_tree().root.add_child( popup )\n\t(get_tree().get_root()).add_child(popup)\n\tget_tree().root.content_scale_factor = 2.0\n\ta.get_parent().add_child.call_deferred(popup)\n";
        let facts = extract("a.gd", source.as_bytes());
        let calls: Vec<_> = facts
            .node_accesses
            .iter()
            .map(|a| a.member_call.as_ref().map(|c| c.text.as_str()))
            .collect();
        assert_eq!(
            calls,
            [
                Some("get_tree().root.add_child( popup )"),
                Some("(get_tree().get_root()).add_child(popup)"),
                None,
                Some("a.get_parent().add_child.call_deferred(popup)"),
            ]
        );
    }

    #[test]
    fn extract_records_no_lookup_for_a_node_path_string_or_owner() {
        let source =
            "func f():\n\t$Child.target_path = \"..\"\n\towner.hide()\n\tvar p := ^\"../A\"\n";
        assert_eq!(accesses(source), [r#"2 Dollar None Some("Child") $Child"#]);
    }

    #[test]
    fn extract_collapses_whitespace_in_a_lookup_over_several_lines() {
        let source = "func f():\n\tget_node( # the label\n\t\t\"A  B\"\n\t)\n";
        assert_eq!(
            accesses(source),
            [r#"2 GetNode None Some("A  B") get_node( "A  B" )"#],
            "a comment goes and a string keeps its spaces"
        );
    }

    #[test]
    fn extract_records_private_members_read_on_another_object() {
        let source = "func f(hud):\n\thud._label.text = \"\"\n\thud . _refresh()\n\tself._own()\n\tsuper._ready()\n\t_own()\n\thud.label\n\tget_parent()._x\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .private_accesses
            .iter()
            .map(|access| {
                let at = format!("{}:{}", access.span.line, access.span.column);
                format!("{at} {} {}", access.name, access.text)
            })
            .collect();
        assert_eq!(
            found,
            [
                "2:6 _label hud._label",
                "3:8 _refresh hud . _refresh",
                "8:15 _x get_parent()._x"
            ]
        );
    }

    #[test]
    fn extract_records_connect_and_emit_signal_calls_with_a_literal_name() {
        let source = "func f(b):\n\tconnect(\"died\", _on_died)\n\tb.connect(&\"pressed\", _on_pressed)\n\temit_signal(\"died\", 1)\n\tb.pressed.connect(_on_pressed)\n\tconnect(name, _on_died)\n\tdied.emit()\n\tb.disconnect(\"pressed\", _on_pressed)\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .signals_by_name
            .iter()
            .map(|call| format!("{} {} {}", call.span.line, call.method, call.signal))
            .collect();
        assert_eq!(
            found,
            ["2 connect died", "3 connect pressed", "4 emit_signal died"]
        );
    }

    #[test]
    fn extract_records_members_named_by_a_literal_on_a_known_or_untyped_receiver() {
        let source = "var hud: Node\nfunc f(b, n: Node, d: Dictionary[String, int]):\n\tcall(\"spawn\")\n\tself.set(&\"visible\", false)\n\t$Child.call_deferred(\"hide\")\n\tn.callv(\"show\", [])\n\td.get(\"hp\")\n\thud.get(\"text\")\n\tb.call(\"spawn\")\n\tcall(name)\n\tset_deferred(\"visible\", true)\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .members_by_name
            .iter()
            .map(|call| format!("{} {} {}", call.span.line, call.method, call.member))
            .collect();
        assert_eq!(
            found,
            [
                "3 call spawn",
                "4 set visible",
                "5 call_deferred hide",
                "6 callv show",
                "7 get hp",
                "8 get text",
                "9 call spawn"
            ]
        );
        let on_line = |line| {
            let mut calls = facts.members_by_name.iter();
            calls
                .find(|call| call.span.line == line)
                .expect("a call on the line")
        };
        let (dictionary, untyped) = (&on_line(7).receiver, on_line(9).untyped);
        assert!(
            matches!(
                dictionary,
                Some(Object {
                    start: Start::Held(Origin::Collection { class, element }),
                    ..
                }) if class == "Dictionary" && element == "int"
            ),
            "`d.get()` runs on the parameter typed `Dictionary`, got {dictionary:?}"
        );
        assert!(
            untyped,
            "`b.call()` runs on the parameter declared with no type"
        );
    }

    #[test]
    fn extract_records_each_signal_connection_and_emit_with_its_receiver_and_handler() {
        let source = "func f(b):\n\t$Player.died.connect(_on_died)\n\tdied.connect(self.hit.emit)\n\tb.connect(\"pressed\", hud.refresh.bind(1))\n\tEvents.won.emit()\n\tself.emit_signal(\"won\")\n\tconnect(\"x\", func(): pass)\n\t$A.b.connect(func(): won.emit())\n\tb.disconnect(\"pressed\", f)\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .signal_uses
            .iter()
            .map(|used| {
                format!(
                    "{} {:?} {} {:?}",
                    used.span.line, used.receiver, used.signal, used.kind
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                r#"2 Some("$Player") died Connect(Method { receiver: None, object: Some(Object { start: Own { class: None }, steps: [] }), name: "_on_died" })"#,
                r#"3 None died Connect(Emit("hit"))"#,
                r#"4 Some("b") pressed Connect(Method { receiver: Some("hud"), object: Some(Object { start: Own { class: None }, steps: [Member("hud")] }), name: "refresh" })"#,
                r#"5 Some("Events") won Emit"#,
                "6 None won Emit",
                "7 None x Connect(Other)",
                r#"8 Some("$A") b Connect(Emit("won"))"#,
                "8 None won Emit",
            ]
        );
    }

    /// Each signal use of `source` as `line receiver -> object`.
    fn objects(source: &str) -> Vec<String> {
        let facts = extract("a.gd", source.as_bytes());
        let uses = facts.signal_uses.iter();
        uses.map(|used| {
            let receiver = used.receiver.as_deref().unwrap_or("self");
            format!("{} {receiver} -> {:?}", used.span.line, used.object)
        })
        .collect()
    }

    #[test]
    fn a_setter_parameter_has_the_type_of_its_property() {
        let untyped = |property: &str| {
            let source = format!("{property}:\n\tset(c):\n\t\tc.call(\"done\")\n");
            let facts = extract("a.gd", source.as_bytes());
            facts.members_by_name[0].untyped
        };
        assert!(!untyped("var a: Callable"));
        assert!(!untyped("var a := Foo.new()"));
        assert!(untyped("var a"));
        assert!(untyped("var a = Foo.new()"));
    }

    #[test]
    fn a_match_binding_hides_a_member_only_in_its_branch() {
        let untyped = |body: &str| {
            let source = format!("var s\nfunc f(x):\n\tmatch x:\n\t\tvar s: {body}\n");
            let facts = extract("a.gd", source.as_bytes());
            facts.members_by_name[0].untyped
        };
        assert!(!untyped("s.call(\"done\")"));
        assert!(untyped("pass\n\ts.call(\"done\")"));
    }

    #[test]
    fn a_setter_parameter_holds_nothing_its_untyped_property_starts_with() {
        let source = "var a = Foo.new():\n\tset(c):\n\t\tc.call(\"done\")\n";
        let facts = extract("a.gd", source.as_bytes());
        assert_eq!(facts.members_by_name[0].receiver, None);
    }

    /// A function that connects to signals on receivers of every kind.
    const RECEIVERS: &str = "func f(param: Hud, untyped, list: Array[Item]):
\tvar local := Foo.new()
\tvar cast = untyped as Qux
\tvar node = $D
\tvar timer := get_tree().create_timer(1)
\tmember.a.connect(h)
\tparam.a.connect(h)
\tuntyped.a.connect(h)
\tlocal.a.connect(h)
\tcast.a.connect(h)
\tnode.a.connect(h)
\ttimer.timeout.connect(h)
\tshortcuts.profile.a.connect(h)
\tfor item in list:
\t\titem.a.connect(h)
\tfor typed: Foo in untyped:
\t\ttyped.a.connect(h)
\tlist[0].a.connect(h)
\t(param as Bar).a.connect(h)
\tvar lambda = func(): param.a.connect(h)
\tself.param.a.connect(h)
\ta.connect(h)
func g(param):
\tparam.a.connect(h)
";

    #[test]
    fn extract_infers_each_receiver_from_locals_then_members() {
        let source = RECEIVERS;
        assert_eq!(
            objects(source),
            [
                r#"6 member -> Some(Object { start: Own { class: None }, steps: [Member("member")] })"#,
                r#"7 param -> Some(Object { start: Held(Class("Hud")), steps: [] })"#,
                "8 untyped -> None",
                r#"9 local -> Some(Object { start: Held(Class("Foo")), steps: [] })"#,
                r#"10 cast -> Some(Object { start: Held(Class("Qux")), steps: [] })"#,
                r#"11 node -> Some(Object { start: Held(Lookup { line: 4, text: "$D" }), steps: [] })"#,
                "12 timer -> Some(Object { start: Held(Engine), steps: [] })",
                r#"13 shortcuts.profile -> Some(Object { start: Own { class: None }, steps: [Member("shortcuts"), Member("profile")] })"#,
                r#"15 item -> Some(Object { start: Held(Class("Item")), steps: [] })"#,
                r#"17 typed -> Some(Object { start: Held(Class("Foo")), steps: [] })"#,
                r#"18 list[0] -> Some(Object { start: Held(Collection { class: "Array", element: "Item" }), steps: [Element] })"#,
                r#"19 (param as Bar) -> Some(Object { start: Held(Class("Bar")), steps: [] })"#,
                r#"20 param -> Some(Object { start: Held(Class("Hud")), steps: [] })"#,
                r#"21 self.param -> Some(Object { start: Own { class: None }, steps: [Member("param")] })"#,
                "22 self -> Some(Object { start: Own { class: None }, steps: [] })",
                "24 param -> None",
            ],
            "an untyped parameter hides the member of the same name"
        );
    }

    #[test]
    fn extract_sees_a_local_only_inside_its_block() {
        let source =
            "func f():\n\tif true:\n\t\tvar hud: Hud\n\t\thud.a.connect(h)\n\thud.a.connect(h)\n";
        assert_eq!(
            objects(source),
            [
                r#"4 hud -> Some(Object { start: Held(Class("Hud")), steps: [] })"#,
                r#"5 hud -> Some(Object { start: Own { class: None }, steps: [Member("hud")] })"#,
            ]
        );
    }

    #[test]
    fn extract_reads_a_bare_name_in_an_inner_class_on_that_class() {
        let source =
            "class Inner:\n\tfunc f():\n\t\tEvents.won.connect(h)\n\t\tself.hud.hit.connect(h)\n";
        assert_eq!(
            objects(source),
            [
                r#"3 Events -> Some(Object { start: Own { class: Some("Inner") }, steps: [Member("Events")] })"#,
                r#"4 self.hud -> Some(Object { start: Own { class: Some("Inner") }, steps: [Member("hud")] })"#,
            ]
        );
    }

    #[test]
    fn extract_reads_the_engine_getters_as_engine_objects() {
        let source = "func f():
\tget_tree().process_frame.connect(h)
\tget_tree().root.size_changed.connect(h)
\tget_tree().create_timer(1.0).timeout.connect(h)
\tget_viewport().size_changed.connect(h)
\tawait get_window().focus_entered
";
        let engine = "Some(Object { start: Held(Engine), steps: [] })";
        let objects = objects(source);
        let found: Vec<_> = objects
            .iter()
            .map(|o| o.split_once(" -> ").unwrap().1)
            .collect();
        assert_eq!(found, [engine; 5], "{objects:?}");
    }

    #[test]
    fn extract_records_what_each_typed_member_variable_holds() {
        let source = "var typed: Foo
@export var exported: Bar
@onready var ready_typed: Baz = $A
@onready var looked = %B
var made := Foo.new()
var cast := get_parent() as Qux
var untyped = 1
class Inner:
\tvar inner: Hud
func f():
\tvar local: Foo
";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .member_types
            .iter()
            .map(|member| format!("{:?} {} {:?}", member.class, member.name, member.origin))
            .collect();
        assert_eq!(
            found,
            [
                r#"None typed Class("Foo")"#,
                r#"None exported Class("Bar")"#,
                r#"None ready_typed Class("Baz")"#,
                r#"None looked Lookup { line: 4, text: "%B" }"#,
                r#"None made Class("Foo")"#,
                r#"None cast Class("Qux")"#,
                r#"Some("Inner") inner Class("Hud")"#,
            ]
        );
    }

    #[test]
    fn extract_records_an_awaited_signal_as_a_connection_and_skips_an_awaited_call() {
        let source = "func f():\n\tvar won: bool = await Events.combat_finished\n\tawait died\n\tawait load_level()\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .signal_uses
            .iter()
            .map(|used| {
                format!(
                    "{} {:?} {} {:?}",
                    used.span.line, used.receiver, used.signal, used.kind
                )
            })
            .collect();
        assert_eq!(
            found,
            [
                r#"2 Some("Events") combat_finished Connect(Other)"#,
                "3 None died Connect(Other)",
            ]
        );
    }

    #[test]
    fn extract_records_the_functions_whose_whole_body_is_one_emit() {
        let source = "signal hit\nfunc _a(_x):\n\thit.emit()\nfunc _b():\n\temit_signal(\"hit\", 1)\nfunc _c():\n\tprint(1)\n\thit.emit()\nfunc _d():\n\t$Hud.hit.emit()\n";
        let facts = extract("a.gd", source.as_bytes());
        let found: Vec<_> = facts
            .relays
            .iter()
            .map(|relay| format!("{} {}", relay.function, relay.signal))
            .collect();
        assert_eq!(found, ["_a hit", "_b hit"]);
    }

    #[test]
    fn extract_records_each_call_with_its_receiver_chain() {
        let source = "func f(timeout, a):\n\tself.get_tree().create_timer(1.0)\n\t$Anim.play()\n\tget_node(\"A\").play(\n\t\t1, # c\n\t)\n\ttimeout.connect(print)\n\ta [0].play()\n\tsuper.f()\n\tsuper()\n";
        let calls = extract("a.gd", source.as_bytes()).calls;
        insta::assert_json_snapshot!(calls);
    }

    #[test]
    fn extract_records_each_emit_with_its_receiver_chain() {
        let source = "signal finished\nfunc f(tween, name):\n\ttween.finished.emit()\n\ttween.emit_signal(\"finished\", 1)\n\tself.finished.emit()\n\tself.emit_signal(&\"finished\")\n\ttween.emit_signal(name)\n\t$Anim.emit()\n\tget_signal().emit()\n";
        let emits = extract("a.gd", source.as_bytes()).emits;
        insta::assert_json_snapshot!(emits);
    }

    /// Each write SPEC.md §6.1 counts, and no write for a declaration, a
    /// comparison, a computed name or index, a call with no receiver or a
    /// receiver with no name.
    #[test]
    fn extract_records_each_write_with_its_written_chain() {
        let source = r#"var x = 1
func f(board, c, name):
	self.board.piles[1][0] = c
	a[0].b += 1
	(board.piles)[0] = c
	self.x |= 1
	$Board.stock = []
	get_tree().paused = true
	board.piles[2].append(c)
	$Board.stock.clear()
	board.set("piles", c)
	self.set_deferred(&"x", c)
	var g = func(): board.log = c
	x.set(name, c)
	append(c)
	self.append(c)
	get_items().append(c)
	get_items()[0] = c
	self["x"] = c
	board.piles.size()
	if board.piles == c: pass
	var d = {key = c}
	board.piles.set(0, c)
	(board.piles)[1].set(0x1F, c)
	set(0, c)
	self.set(0, c)
	board.piles.set(-1, c)
	board.piles.set(name, c)
	board.piles.set_deferred(0, c)
"#;
        let writes = extract("a.gd", source.as_bytes()).writes;
        insta::assert_json_snapshot!(writes);
    }

    /// Class names in every position SPEC.md §6.1 lists, and none for the
    /// names `class_name`, `class` and `enum` declare, a called name, or a
    /// name a local hides.
    #[test]
    fn extract_records_each_written_class_name_but_no_declaration() {
        let source = "class_name GameLog extends Node\n\
            enum Kind { MOVE }\n\
            class Entry extends GameLog:\n\
            \tvar kind: GameLog.Kind\n\
            func f(timer: Timer, items: Array[Area2D]) -> GameLog.Entry:\n\
            \tvar Local := 1\n\
            \tprint(Local, timer is Timer, timer as Timer)\n\
            \tvar e := GameLog.Entry.new()\n\
            \tTime.get_ticks_msec()\n\
            \tmatch Kind.MOVE:\n\
            \t\tGameLog.Kind.MOVE: pass\n\
            \tvar v := Vector2(1, 2)\n\
            \tvar d := [{Timer = 1}, {Timer: 2}]\n\
            \treturn Entry.new()\n";
        let names: Vec<String> = extract("game_log.gd", source.as_bytes())
            .class_names
            .iter()
            .map(|name| {
                let first = name.spans[0];
                format!("{}:{} {}", first.line, first.column, name.text)
            })
            .collect();
        insta::assert_debug_snapshot!(names);
    }

    #[test]
    fn extract_keeps_what_a_broken_file_still_has() {
        let facts = extract("broken.gd", b"extends Base\nfunc (:\nvar x: Item\n");
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert!(
            targets.contains(&r#"Class("Base")"#.to_string()),
            "{targets:?}"
        );
    }
}
