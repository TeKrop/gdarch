//! The comments of a script and the lines that hold code, which
//! suppressions and `overloaded-script` read (SPEC.md §3.1).
use gdsyntax::SyntaxTree;
use gdsyntax::kind::SyntaxKind;
use gdsyntax::rowan::NodeOrToken;

use crate::model::{Comment, Comments, Position};

/// The `#` and `##` comments of `tree`, and the lines that hold code.
pub(super) fn comments(tree: &SyntaxTree) -> Comments {
    let mut comments = Comments::default();
    // Only comments need a column; `tree.position` counts characters to it, so count breaks here.
    let mut line = 1;
    let tokens = tree.root().descendants_with_tokens();
    for token in tokens.filter_map(NodeOrToken::into_token) {
        let text = token.text();
        let breaks = text.bytes().filter(|&byte| byte == b'\n').count();
        if matches!(token.kind(), SyntaxKind::COMMENT | SyntaxKind::DOC_COMMENT) {
            let start = tree.position(token.text_range().start().into());
            comments.all.push(Comment {
                at: Position {
                    line: start.line,
                    column: start.column,
                },
                text: text.to_string(),
            });
        } else if !text.trim().is_empty() {
            // A multi-line string holds code on each of its lines.
            comments.code_lines.extend(line..=line + breaks);
        }
        line += breaks;
    }
    comments.code_lines.dedup();
    comments
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each comment of `source` as `(line, column, text)`, and its code lines.
    fn read(source: &str) -> (Vec<(usize, usize, String)>, Vec<usize>) {
        let comments = comments(&gdsyntax::parse(source.to_string()));
        let all = comments.all.into_iter();
        let all = all.map(|comment| (comment.at.line, comment.at.column, comment.text));
        (all.collect(), comments.code_lines)
    }

    #[test]
    fn comments_keep_their_place_and_strings_stay_code() {
        let source = "\
var a := \"x # y\" # note
## doc

var é := \"\"\"one

two\"\"\"
";
        let (all, code_lines) = read(source);
        assert_eq!(
            all,
            [(1, 18, "# note".to_string()), (2, 1, "## doc".to_string())]
        );
        assert_eq!(code_lines, [1, 4, 5, 6]);
    }

    #[test]
    fn a_crlf_comment_ends_before_its_line_break() {
        let (all, code_lines) = read("# a\r\nvar x\r\n");
        assert_eq!(all, [(1, 1, "# a".to_string())]);
        assert_eq!(code_lines, [2]);
    }
}
