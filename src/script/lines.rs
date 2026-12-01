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
    let raw = tree.source();
    // Each view is at most as long as the source, so neither grows.
    let mut views = LineViews {
        raw: raw.to_string(),
        code: String::with_capacity(raw.len()),
        identifiers: String::with_capacity(raw.len()),
    };
    let tokens = tree.root().descendants_with_tokens();
    for token in tokens.filter_map(NodeOrToken::into_token) {
        if matches!(token.kind(), SyntaxKind::COMMENT | SyntaxKind::DOC_COMMENT) {
            continue;
        }
        views.code.push_str(token.text());
        if is_blanked(&token) {
            push_blanked(&mut views.identifiers, token.text());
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

/// Pushes to `out` the string literal `text` with a space for each character
/// between its quotes. Line breaks stay, so the lines after a multi-line
/// string keep their numbers.
fn push_blanked(out: &mut String, text: &str) {
    let prefix = text.find(['"', '\'']).unwrap_or(text.len());
    let (prefix, literal) = text.split_at(prefix);
    let quote = ["\"\"\"", "'''", "\"", "'"]
        .into_iter()
        .find(|quote| literal.starts_with(quote))
        .unwrap_or_default();
    let inside = &literal[quote.len()..];
    // The lexer only gives a closed literal this kind, but a missing closing quote blanks to the end.
    let inside = inside.strip_suffix(quote).unwrap_or(inside);
    let close = &literal[quote.len() + inside.len()..];
    out.push_str(prefix);
    out.push_str(quote);
    out.extend(
        inside
            .chars()
            .map(|c| if matches!(c, '\n' | '\r') { c } else { ' ' }),
    );
    out.push_str(close);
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

    #[test]
    fn an_unterminated_string_stays_as_written() {
        // gdsyntax gives it no string token, so nothing blanks it.
        let views = line_views("var a := \"né");
        assert_eq!(views.get(Scan::Identifiers), "var a := \"né");
    }

    /// `text` with its string contents blanked.
    fn blanked(text: &str) -> String {
        let mut out = String::new();
        push_blanked(&mut out, text);
        out
    }

    #[test]
    fn blanking_keeps_a_prefix_and_survives_a_missing_closing_quote() {
        assert_eq!(blanked("r\"a\\b\""), "r\"   \"");
        assert_eq!(blanked("\"né"), "\"  ");
    }
}
