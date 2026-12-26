//! The comments of a script and the lines that hold code, which suppressions
//! and `overloaded-script` read (SPEC.md §3.1, §5.3, §8.1).
use super::Position;

/// A script's `#` and `##` comments, and the lines that hold code.
#[derive(Debug, Default, Clone)]
pub(crate) struct Comments {
    /// Each comment, in file order.
    pub(crate) all: Vec<Comment>,
    /// The 1-based lines that hold code, in order: a token that isn't a
    /// comment or whitespace.
    pub(crate) code_lines: Vec<usize>,
}

/// One `#` or `##` comment.
#[derive(Debug, Clone)]
pub(crate) struct Comment {
    /// Where its `#` sits.
    pub(crate) at: Position,
    /// From its `#` to the end of its line.
    pub(crate) text: String,
}
