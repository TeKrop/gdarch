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
        let Some(name) = member.name() else { continue };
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
    for event in tree.root().preorder() {
        let node = match event {
            WalkEvent::Enter(node) => node,
            WalkEvent::Leave(node) if is_scope(&node) => {
                scopes.pop();
                continue;
            }
            WalkEvent::Leave(_) => continue,
        };
        if is_scope(&node) {
            scopes.push(scope_names(&node));
        }
        if let Some((mechanism, target, token)) = reference(&node, &scopes) {
            out.push(Reference {
                mechanism,
                target,
                line: line(tree, &token),
            });
        }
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
        return (!called && !shadowed(scopes, name.text())).then(|| value_reference(name));
    }
    if let Some(preload) = ast::PreloadExpr::cast(node.clone()) {
        let (path, token) = preload.path().as_ref().and_then(string_literal)?;
        return Some((Mechanism::Preload, Target::Path(path), token));
    }
    ast::CallExpr::cast(node.clone()).and_then(|call| load_reference(&call, scopes))
}

fn extends_reference(extends: &ast::Extends) -> Option<(Mechanism, Target, SyntaxToken)> {
    if let Some(path) = extends.path() {
        let value = gdsyntax::literal::string_value(path.text())?;
        return Some((Mechanism::Extends, Target::Path(value), path));
    }
    extends.names().next().map(|name| {
        let class = Target::Class(name.text().to_string());
        (Mechanism::Extends, class, name)
    })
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

fn is_scope(node: &SyntaxNode) -> bool {
    use SyntaxKind::{CLASS_BODY, FUNC, LAMBDA, SOURCE_FILE};
    matches!(node.kind(), SOURCE_FILE | CLASS_BODY | FUNC | LAMBDA)
}

/// The names a file, class body or function declares, which hide project
/// classes inside it.
// shortcut: a function's locals hide a name in the whole function, not only
// after their declaration. Upgrade if a false negative shows up in a corpus.
fn scope_names(node: &SyntaxNode) -> HashSet<String> {
    let tokens: Vec<SyntaxToken> = if let Some(file) = ast::SourceFile::cast(node.clone()) {
        file.members().filter_map(|m| m.name()).collect()
    } else if let Some(body) = ast::ClassBody::cast(node.clone()) {
        body.members().filter_map(|m| m.name()).collect()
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
