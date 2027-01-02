//! Escapes the control characters of project text before a text format
//! writes it, so a checked project can't send the terminal an escape
//! sequence or start a fake line. `json` and `sarif` keep the text as is,
//! since serde escapes it.
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::iter;

use crate::model::{Related, Violation};

/// `text` with each control character as its Rust escape, such as `\u{1b}`
/// or `\n`. `char::is_control` covers C0, DEL and C1, whose U+009B starts a
/// sequence on some terminals.
pub(super) fn escape_controls(text: &str) -> Cow<'_, str> {
    if !has_control(text) {
        return Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_control() {
            escaped.extend(c.escape_default());
        } else {
            escaped.push(c);
        }
    }
    Cow::Owned(escaped)
}

/// `text` with [`escape_controls`] applied to each line, joined with `\n`,
/// so a multi-line error keeps its line breaks. `str::lines` also drops the
/// `\r` of a `\r\n`, which would otherwise show as `\r`.
pub(super) fn escape_lines(text: &str) -> String {
    text.lines()
        .map(escape_controls)
        .collect::<Vec<_>>()
        .join("\n")
}

/// `violations` with [`escape_controls`] applied to every text the text
/// formats write, borrowed when none holds a control character.
// shortcut: `full` looks up a snippet by the escaped path, so a path with a control character loses its snippet; pass the raw path along if one ever needs it.
pub(super) fn escaped_violations(violations: &[Violation]) -> Cow<'_, [Violation]> {
    let mut texts = violations.iter().flat_map(texts);
    if !texts.any(has_control) {
        return Cow::Borrowed(violations);
    }
    Cow::Owned(violations.iter().map(escaped_violation).collect())
}

/// Whether `text` holds a control character, as `char::is_control` defines it.
fn has_control(text: &str) -> bool {
    text.chars().any(char::is_control)
}

/// Every text of `violation` that [`escaped_violation`] escapes.
fn texts(violation: &Violation) -> impl Iterator<Item = &str> {
    let related = violation.related.iter().flat_map(|related| {
        let to = related.to.as_deref();
        iter::once(related.path.as_str())
            .chain(to)
            .chain([related.note.as_str()])
    });
    [&*violation.rule, &violation.path, &violation.message]
        .into_iter()
        .chain(violation.members.iter().map(String::as_str))
        .chain(related)
}

/// `violation` with its rule, path, message, members and related entries escaped.
fn escaped_violation(violation: &Violation) -> Violation {
    Violation {
        rule: escaped_string(&violation.rule).into(),
        level: violation.level,
        path: escaped_string(&violation.path),
        span: violation.span,
        message: escaped_string(&violation.message),
        key: violation.key.clone(),
        value: violation.value,
        members: violation
            .members
            .iter()
            .map(String::as_str)
            .map(escaped_string)
            .collect(),
        // Only json reads these, and it writes the raw violation.
        cycle: violation.cycle.clone(),
        pairs: violation.pairs.clone(),
        member_kind: violation.member_kind,
        related: violation.related.iter().map(escaped_related).collect(),
        origin: violation.origin,
    }
}

/// `related` with its path, target and note escaped.
fn escaped_related(related: &Related) -> Related {
    Related {
        path: escaped_string(&related.path),
        line: related.line,
        to: related.to.as_deref().map(escaped_string),
        note: escaped_string(&related.note),
    }
}

/// [`escape_controls`] as an owned string.
fn escaped_string(text: &str) -> String {
    escape_controls(text).into_owned()
}

/// `file_texts` with each C1 control character replaced by U+FFFD, for the
/// `full` snippets. annotate-snippets shows C0 and DEL as control pictures
/// but writes C1 as is. One char for one char keeps every column, which
/// `full` counts in chars. Borrowed when no text holds a C1 character.
pub(super) fn without_c1(
    file_texts: &BTreeMap<String, String>,
) -> Cow<'_, BTreeMap<String, String>> {
    if !file_texts.values().any(|text| text.chars().any(is_c1)) {
        return Cow::Borrowed(file_texts);
    }
    let replaced = file_texts
        .iter()
        .map(|(path, text)| (path.clone(), text.replace(is_c1, "\u{fffd}")))
        .collect();
    Cow::Owned(replaced)
}

/// Whether `c` is a C1 control character, U+0080 to U+009F.
const fn is_c1(c: char) -> bool {
    matches!(c, '\u{80}'..='\u{9f}')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_characters_become_their_rust_escapes() {
        assert_eq!(
            escape_controls("\x1b]0;pwned\x07 \u{9b}31m\ttwo\nlines\x7f é"),
            r"\u{1b}]0;pwned\u{7} \u{9b}31m\ttwo\nlines\u{7f} é"
        );
        assert!(matches!(escape_controls("plain `text`"), Cow::Borrowed(_)));
    }

    #[test]
    fn lines_escape_their_control_characters_and_keep_their_breaks() {
        assert_eq!(
            escape_lines("bad key `a\x1bb`\r\n  | snippet\n"),
            "bad key `a\\u{1b}b`\n  | snippet"
        );
    }

    #[test]
    fn violations_borrow_unless_a_text_holds_a_control_character() {
        let clean = vec![Violation {
            path: "a.gd".into(),
            message: "names `x`".into(),
            ..Violation::default()
        }];
        assert!(matches!(escaped_violations(&clean), Cow::Borrowed(_)));
        let related = Related {
            path: "b\x1b.gd".into(),
            line: 3,
            to: Some("c\n.gd".into()),
            note: "preload".into(),
        };
        let dirty = vec![Violation {
            related: vec![related],
            ..clean[0].clone()
        }];
        let escaped = escaped_violations(&dirty);
        assert!(matches!(escaped, Cow::Owned(_)));
        let related = &escaped[0].related[0];
        assert_eq!(related.path, r"b\u{1b}.gd");
        assert_eq!(related.to.as_deref(), Some(r"c\n.gd"));
        assert_eq!(escaped[0].message, "names `x`");
    }
}
