//! The gdsyntax adapter: turns one `.gd` file into owned, unresolved facts.
//! This is the only module that names gdsyntax.
use std::collections::HashSet;

use gdsyntax::ast::{self, AstNode, Member};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::{NodeOrToken, WalkEvent};
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use crate::model::{
    Declaration, DeclarationKind, Mechanism, NodeAccess, NodeAccessKind, ParseError, Reference,
    ScriptFacts, Target,
};

/// Facts about the script at project-relative `path`.
pub(crate) fn extract(path: &str, bytes: &[u8]) -> ScriptFacts {
    let tree = gdsyntax::parse_bytes(bytes);
    let mut facts = ScriptFacts {
        path: path.to_string(),
        declarations: Vec::new(),
        references: Vec::new(),
        node_accesses: Vec::new(),
        parse_error: tree.errors().into_iter().next().map(|error| ParseError {
            line: error.start.line,
            column: error.start.column,
            message: error.message,
        }),
    };
    let file = tree.file();
    if let Some(name) = file.class_name().and_then(|class_name| class_name.name()) {
        facts
            .declarations
            .push(declaration(&tree, DeclarationKind::ClassName, &name, None));
    }
    declarations(&tree, file.members(), None, &mut facts.declarations);
    references(&tree, &mut facts.references);
    let nodes = tree.root().descendants();
    facts.node_accesses = nodes.filter_map(|node| node_access(&tree, &node)).collect();
    facts
}

fn line(tree: &SyntaxTree, token: &SyntaxToken) -> usize {
    tree.position(token.text_range().start().into()).line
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
        line: line(tree, name),
        public: !name.text().starts_with('_'),
        class: class.map(str::to_string),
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
        out.push(declaration(tree, kind, &name, class));
        let Member::Class(inner) = member else {
            continue;
        };
        let Some(body) = inner.body() else { continue };
        let path = class.map_or_else(
            || name.text().to_string(),
            |outer| format!("{outer}.{name}"),
        );
        declarations(tree, body.members(), Some(&path), out);
    }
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

/// `extends`, class names that no enclosing scope declares, and
/// `preload`/`load` with a literal path.
fn references(tree: &SyntaxTree, out: &mut Vec<Reference>) {
    // One set of declared names per enclosing class or function.
    let mut scopes: Vec<HashSet<String>> = Vec::new();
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
            scopes.push(scope_names(&node));
        }
        if let Some(class) = ast::Class::cast(node.clone()) {
            let name = class
                .name()
                .map_or_else(String::new, |name| name.text().to_string());
            classes.push(name);
        }
        if let Some((mechanism, target, token)) = reference(&node, &scopes) {
            out.push(Reference {
                mechanism,
                target,
                line: line(tree, &token),
                class: (!classes.is_empty()).then(|| classes.join(".")),
            });
        }
    }
}

/// Pops the scope or the inner class that `node` opened, if any.
fn leave(node: &SyntaxNode, scopes: &mut Vec<HashSet<String>>, classes: &mut Vec<String>) {
    if is_scope(node) {
        scopes.pop();
    }
    if node.kind() == SyntaxKind::CLASS {
        classes.pop();
    }
}

/// The reference `node` makes, with the token whose line it reports.
fn reference(
    node: &SyntaxNode,
    scopes: &[HashSet<String>],
) -> Option<(Mechanism, Target, SyntaxToken)> {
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
        let (path, token) = preload.path().as_ref().and_then(string_literal)?;
        return Some((Mechanism::Preload, Target::Path(path), token));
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
    scopes: &[HashSet<String>],
) -> Option<(Mechanism, Target, SyntaxToken)> {
    let (callee, engine_name) = call.callee().and_then(load_callee)?;
    if shadowed(scopes, engine_name) {
        return None;
    }
    let literal = call.arguments().next().as_ref().and_then(string_literal);
    Some(match literal {
        Some((path, token)) => (Mechanism::Load, Target::Path(path), token),
        None => (Mechanism::Load, Target::Expression, callee),
    })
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

fn shadowed(scopes: &[HashSet<String>], name: &str) -> bool {
    scopes.iter().any(|s| s.contains(name))
}

fn string_literal(expr: &ast::Expr) -> Option<(String, SyntaxToken)> {
    let ast::Expr::Literal(literal) = expr else {
        return None;
    };
    let token = literal.token().filter(|t| t.kind() == SyntaxKind::STRING)?;
    Some((gdsyntax::literal::string_value(token.text())?, token))
}

/// The node lookup `node` is: a `$` or `%` path, a lookup call such as
/// `get_node()`, or `get_tree().root`.
fn node_access(tree: &SyntaxTree, node: &SyntaxNode) -> Option<NodeAccess> {
    let lookup = lookup(node)?;
    let mut first = node
        .descendants_with_tokens()
        .filter_map(NodeOrToken::into_token);
    let first = first.find(|token| !token.kind().is_trivia())?;
    Some(NodeAccess {
        kind: lookup.kind,
        receiver: lookup.receiver,
        path: lookup.path,
        text: collapsed(node),
        line: line(tree, &first),
    })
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
fn collapsed(node: &SyntaxNode) -> String {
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
// after their declaration. Upgrade if a false negative shows up in a corpus.
fn scope_names(node: &SyntaxNode) -> HashSet<String> {
    let tokens: Vec<SyntaxToken> = if let Some(file) = ast::SourceFile::cast(node.clone()) {
        file.members().flat_map(|m| member_names(&m)).collect()
    } else if let Some(body) = ast::ClassBody::cast(node.clone()) {
        body.members().flat_map(|m| member_names(&m)).collect()
    } else if let Some(enumeration) = ast::Enum::cast(node.clone()) {
        enumeration
            .values()
            .filter_map(|value| value.name())
            .collect()
    } else {
        node.descendants().filter_map(local_name).collect()
    };
    tokens.iter().map(|t| t.text().to_string()).collect()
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
            .map(|r| format!("{:?} {}", r.target, r.line))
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
    fn extract_skips_a_resource_loader_that_a_script_declares() {
        let member = b"var ResourceLoader\nfunc f():\n\tResourceLoader.load(\"res://a.tscn\")\n";
        let local =
            b"func f(ResourceLoader):\n\tResourceLoader.load_threaded_request(\"res://a.tscn\")\n";
        assert_eq!(loads(member), Vec::<String>::new());
        assert_eq!(loads(local), Vec::<String>::new());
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
                    a.line, a.kind, a.receiver, a.path, a.text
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
