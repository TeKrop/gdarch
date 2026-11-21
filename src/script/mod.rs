//! The gdsyntax adapter: turns one `.gd` file into owned, unresolved facts.
//! This is the only module that names gdsyntax.
use std::collections::HashSet;

use gdsyntax::ast::{self, AstNode, Member};
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::WalkEvent;
use gdsyntax::{SyntaxNode, SyntaxToken, SyntaxTree};

use crate::model::{
    Declaration, DeclarationKind, Mechanism, ParseError, Reference, ScriptFacts, Target,
};

/// Facts about the script at project-relative `path`.
pub(crate) fn extract(path: &str, bytes: &[u8]) -> ScriptFacts {
    let tree = gdsyntax::parse_bytes(bytes);
    let mut facts = ScriptFacts {
        path: path.to_string(),
        declarations: Vec::new(),
        references: Vec::new(),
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
    // One per enclosing file, class, enum or function.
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
            scopes.push(scope(&node, classes.len()));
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
    scopes: &[Scope],
) -> Option<(Mechanism, Target, SyntaxToken)> {
    let callee = call.callee().and_then(|callee| match callee {
        ast::Expr::Name(name) => name.name(),
        _ => None,
    })?;
    if callee.text() != "load" || shadowed(scopes, "load") {
        return None;
    }
    let literal = call.arguments().next().as_ref().and_then(string_literal);
    Some(match literal {
        Some((path, token)) => (Mechanism::Load, Target::Path(path), token),
        None => (Mechanism::Load, Target::Expression, callee),
    })
}

fn shadowed(scopes: &[Scope], name: &str) -> bool {
    let depth = scopes.last().map_or(0, |scope| scope.depth);
    scopes.iter().any(|scope| scope.hides(name, depth))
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
/// project classes inside it.
struct Scope {
    /// How many inner classes enclose it.
    depth: usize,
    names: HashSet<String>,
    /// The names of `names` that an inner class inside it still sees: its
    /// constants, enums and inner classes. Godot rejects the other members
    /// there.
    seen_inside: HashSet<String>,
}

impl Scope {
    /// Whether it hides `name` in a scope that `depth` inner classes enclose.
    fn hides(&self, name: &str, depth: usize) -> bool {
        let names = if depth == self.depth {
            &self.names
        } else {
            &self.seen_inside
        };
        names.contains(name)
    }
}

/// The scope `node` opens, inside `depth` inner classes.
fn scope(node: &SyntaxNode, depth: usize) -> Scope {
    let members: Option<Vec<Member>> = ast::SourceFile::cast(node.clone())
        .map(|file| file.members().collect())
        .or_else(|| ast::ClassBody::cast(node.clone()).map(|body| body.members().collect()));
    let Some(members) = members else {
        return Scope {
            depth,
            names: scope_names(node),
            seen_inside: HashSet::new(),
        };
    };
    let seen_inside = members.iter().filter(|member| {
        matches!(
            member,
            Member::Const(_) | Member::Enum(_) | Member::Class(_)
        )
    });
    Scope {
        depth,
        names: token_texts(members.iter().flat_map(member_names)),
        seen_inside: token_texts(seen_inside.flat_map(member_names)),
    }
}

/// The text of each token, as a set.
fn token_texts(tokens: impl Iterator<Item = SyntaxToken>) -> HashSet<String> {
    tokens.map(|token| token.text().to_string()).collect()
}

/// The names an enum or function declares. A named enum's values are bare
/// names only in its own value expressions.
// shortcut: a function's locals hide a name in the whole function, not only
// after their declaration. Upgrade if a false negative shows up in a corpus.
fn scope_names(node: &SyntaxNode) -> HashSet<String> {
    match ast::Enum::cast(node.clone()) {
        Some(enumeration) => token_texts(enumeration.values().filter_map(|value| value.name())),
        None => token_texts(node.descendants().filter_map(local_name)),
    }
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
    fn extract_hides_only_an_enclosing_class_constants_enums_and_inner_classes() {
        let source = b"const C = 1\nenum E { X }\nenum { U }\nclass Other:\n\tpass\nvar v = 1\n\
            static var sv = 1\nsignal sig\nfunc f(): pass\nclass Out:\n\tconst OC = 1\n\tvar ov = 1\n\
            \tclass In:\n\t\tvar w = 1\n\t\tfunc g(): return [C, E, U, Other, v, sv, sig, f, OC, ov, w]\n";
        let facts = extract("a.gd", source);
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert_eq!(
            targets,
            [
                r#"Value("v")"#,
                r#"Value("sv")"#,
                r#"Value("sig")"#,
                r#"Value("f")"#,
                r#"Value("ov")"#,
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
