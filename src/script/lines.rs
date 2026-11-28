//! The three line views project rules match (SPEC.md §6.1).
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;
use gdsyntax::{SyntaxToken, SyntaxTree};

use crate::model::LineViews;

/// The line views of the `GDScript` source `source`, which the examples of
/// project rules match as small files.
pub(crate) fn line_views(source: &str) -> LineViews {
    views(&gdsyntax::parse(source.to_string()))
}

/// The line views of `tree`'s source.
pub(super) fn views(tree: &SyntaxTree) -> LineViews {
    let mut views = LineViews {
        raw: tree.source().to_string(),
        ..LineViews::default()
    };
    let tokens = tree.root().descendants_with_tokens();
    for token in tokens.filter_map(NodeOrToken::into_token) {
        if matches!(token.kind(), SyntaxKind::COMMENT | SyntaxKind::DOC_COMMENT) {
            continue;
        }
        views.code.push_str(token.text());
        if is_blanked(&token) {
            views.identifiers.push_str(&blanked(token.text()));
        } else {
            views.identifiers.push_str(token.text());
        }
    }
    views
}

/// Whether `identifiers` blanks the contents of `token`: a string, string
/// name or node path literal, but not the path of a `$"Path"` or `%"Name"`.
fn is_blanked(token: &SyntaxToken) -> bool {
    let literal = matches!(
        token.kind(),
        SyntaxKind::STRING | SyntaxKind::STRING_NAME | SyntaxKind::NODE_PATH
    );
    literal
        && token
            .parent()
            .is_none_or(|parent| parent.kind() != SyntaxKind::GET_NODE)
}

/// The string literal `text` with a space for each character between its
/// quotes. Line breaks stay, so the lines after a multi-line string keep their numbers.
fn blanked(text: &str) -> String {
    let prefix = text.find(['"', '\'']).unwrap_or(0);
    let quote = &text[prefix..];
    let quotes = if quote.starts_with("\"\"\"") || quote.starts_with("'''") {
        3
    } else {
        1
    };
    let (open, rest) = text.split_at((prefix + quotes).min(text.len()));
    let (inside, close) = rest.split_at(rest.len().saturating_sub(quotes));
    let inside = inside
        .chars()
        .map(|c| if matches!(c, '\n' | '\r') { c } else { ' ' });
    format!("{open}{}{close}", inside.collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Scan;

    const SOURCE: &str = "\
var a := \"x # y\" # note
## doc
var b := &\"Name\" + ^\"A/B\"
var c := $Path/To + $\"A B\" + %Unique
var d := \"\"\"one
two\"\"\"
";

    fn view(scan: Scan) -> String {
        line_views(SOURCE).get(scan).to_string()
    }

    #[test]
    fn raw_is_the_source() {
        assert_eq!(view(Scan::Raw), SOURCE);
    }

    #[test]
    fn code_drops_comments_and_keeps_strings() {
        let expected = concat!(
            "var a := \"x # y\" \n",
            "\n",
            "var b := &\"Name\" + ^\"A/B\"\n",
            "var c := $Path/To + $\"A B\" + %Unique\n",
            "var d := \"\"\"one\n",
            "two\"\"\"\n",
        );
        assert_eq!(view(Scan::Code), expected);
    }

    #[test]
    fn identifiers_blank_string_contents_but_keep_node_paths_and_lines() {
        let expected = concat!(
            "var a := \"     \" \n",
            "\n",
            "var b := &\"    \" + ^\"   \"\n",
            "var c := $Path/To + $\"A B\" + %Unique\n",
            "var d := \"\"\"   \n",
            "   \"\"\"\n",
        );
        assert_eq!(view(Scan::Identifiers), expected);
    }
}
