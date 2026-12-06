//! Escapes the control characters of project text before a text format
//! writes it, so a checked project can't send the terminal an escape
//! sequence or start a fake line. `json` and `sarif` keep the text as is,
//! since serde escapes it.
use std::borrow::Cow;
use std::iter;

use crate::model::{Related, Violation};

/// `text` with each control character as its Rust escape, such as `\u{1b}`
/// or `\n`. `char::is_control` covers C0, DEL and C1, whose U+009B starts a
/// sequence on some terminals.
pub(super) fn escape_controls(text: &str) -> Cow<'_, str> {
    if !text.chars().any(char::is_control) {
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

/// `violations` with [`escape_controls`] applied to every text the text
/// formats write, borrowed when none holds a control character.
// shortcut: `full` looks up a snippet by the escaped path, so a path with a control character loses its snippet; pass the raw path along if one ever needs it.
pub(super) fn escaped(violations: &[Violation]) -> Cow<'_, [Violation]> {
    let mut texts = violations.iter().flat_map(texts);
    if !texts.any(|text| text.chars().any(char::is_control)) {
        return Cow::Borrowed(violations);
    }
    Cow::Owned(violations.iter().map(escaped_violation).collect())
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
        rule: escape(&violation.rule).into(),
        path: escape(&violation.path),
        message: escape(&violation.message),
        members: violation
            .members
            .iter()
            .map(|member| escape(member))
            .collect(),
        related: violation.related.iter().map(escaped_related).collect(),
        ..violation.clone()
    }
}

/// `related` with its path, target and note escaped.
fn escaped_related(related: &Related) -> Related {
    Related {
        path: escape(&related.path),
        line: related.line,
        to: related.to.as_deref().map(escape),
        note: escape(&related.note),
    }
}

/// [`escape_controls`] as an owned string.
fn escape(text: &str) -> String {
    escape_controls(text).into_owned()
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
    fn violations_borrow_unless_a_text_holds_a_control_character() {
        let clean = vec![Violation {
            path: "a.gd".into(),
            message: "names `x`".into(),
            ..Violation::default()
        }];
        assert!(matches!(escaped(&clean), Cow::Borrowed(_)));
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
        let escaped = escaped(&dirty);
        assert!(matches!(escaped, Cow::Owned(_)));
        let related = &escaped[0].related[0];
        assert_eq!(related.path, r"b\u{1b}.gd");
        assert_eq!(related.to.as_deref(), Some(r"c\n.gd"));
        assert_eq!(escaped[0].message, "names `x`");
    }
}
