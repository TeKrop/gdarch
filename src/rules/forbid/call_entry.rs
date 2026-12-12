//! The entries of a `[[forbid]]` matcher list: the checks every matcher
//! shares, and the grammar of `call` (SPEC.md §6.2).
use std::ops::Range;

use toml::Spanned;

use crate::model::{Call, Segment};

/// One `call` entry: a dotted chain written the way the code is.
#[derive(Debug)]
pub(super) struct CallEntry {
    /// Whether it starts with `*.`, which stands for any written receiver.
    any_receiver: bool,
    /// The receiver segments after any `*.`.
    receiver: Vec<EntrySegment>,
    /// The glob of the callee.
    callee: String,
}

/// One receiver segment of a `call` entry.
#[derive(Debug)]
struct EntrySegment {
    glob: String,
    /// Whether `()` follows it.
    called: bool,
}

/// The entries of one matcher list, each parsed with its text, and a
/// config warning at each entry that repeats an earlier one (SPEC.md §7.10).
pub(super) struct Entries<T> {
    pub(super) parsed: Vec<(T, String)>,
    pub(super) duplicates: Vec<(Range<usize>, String)>,
}

/// The entries of the matcher list `field`, parsed with `parse`, or the
/// span and message of the first config error. The checks every matcher
/// shares come first: an empty list, an empty entry, `*` alone.
pub(super) fn entries<T>(
    field: &str,
    list: &Spanned<Vec<Spanned<String>>>,
    parse: fn(&str) -> Result<T, String>,
) -> Result<Entries<T>, (Range<usize>, String)> {
    if list.get_ref().is_empty() {
        return Err((list.span(), format!("`{field}` is empty, leave it out")));
    }
    let mut entries = Entries {
        parsed: Vec::new(),
        duplicates: Vec::new(),
    };
    for entry in list.get_ref() {
        let text = entry.get_ref();
        let error = |message: String| (entry.span(), format!("`{field}` entry `{text}` {message}"));
        match text.as_str() {
            "" => return Err((entry.span(), format!("`{field}` holds an empty entry"))),
            "*" => {
                return Err(error(
                    "matches everything, list what the rule forbids".to_string(),
                ));
            }
            _ => {}
        }
        if entries.parsed.iter().any(|(_, seen)| seen == text) {
            let message = format!("`{field}` lists `{text}` twice");
            entries.duplicates.push((entry.span(), message));
            continue;
        }
        entries
            .parsed
            .push((parse(text).map_err(error)?, text.clone()));
    }
    Ok(entries)
}

impl CallEntry {
    /// The `call` entry `text`, or why it isn't one.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        if let Some(message) = text_error(text) {
            return Err(message.to_string());
        }
        let (any_receiver, chain) = match text.strip_prefix("*.") {
            Some(chain) => (true, chain),
            None => (false, text),
        };
        let mut receiver: Vec<EntrySegment> = chain
            .split('.')
            .map(receiver_segment)
            .collect::<Result<_, _>>()?;
        let Some(EntrySegment {
            glob: callee,
            called,
        }) = receiver.pop()
        else {
            unreachable!("`split` yields at least one segment");
        };
        if called {
            let callee = &text[..text.len() - 2];
            return Err(format!(
                "ends with `()`, write the callee alone: `{callee}`"
            ));
        }
        if receiver.iter().any(|segment| segment.glob == "*") {
            let message = "holds a lone `*` mid-chain, only a leading `*.` stands for a receiver";
            return Err(message.to_string());
        }
        Ok(Self {
            any_receiver,
            receiver,
            callee,
        })
    }

    /// Whether the entry matches `call`: the callee and the whole receiver
    /// chain, with a leading `*.` for one or more segments of any form.
    pub(super) fn matches(&self, call: &Call) -> bool {
        if !glob(&self.callee, &call.callee) {
            return false;
        }
        let Some(extra) = call.receiver.len().checked_sub(self.receiver.len()) else {
            return false;
        };
        let fits = if self.any_receiver {
            extra > 0
        } else {
            extra == 0
        };
        let tail = call.receiver[extra..].iter().zip(&self.receiver);
        fits && tail
            .into_iter()
            .all(|(segment, entry)| entry.matches(segment))
    }
}

/// Why the `call` entry `text` isn't one, from what it holds as a whole:
/// a leading `self.`, `**`, arguments in `()`, or `*.*`.
fn text_error(text: &str) -> Option<&'static str> {
    let mut opens = text.match_indices('(').map(|(at, _)| at);
    let open = opens.find(|&at| !text[at..].starts_with("()"));
    if text.starts_with("self.") {
        Some("starts with `self.`, which the code never keeps: leave it out")
    } else if text.contains("**") {
        Some("holds `**`, write one `*`")
    } else if open.is_some_and(|open| text[open..].contains(')')) {
        Some("writes arguments inside `()`, write `()` alone")
    } else if open.is_some() {
        Some("holds a `(` without `)`")
    } else if text == "*.*" {
        Some("matches every call with a receiver, list what the rule forbids")
    } else {
        None
    }
}

/// One receiver segment of an entry, as its glob and whether `()` follows
/// it, or why it isn't one.
fn receiver_segment(segment: &str) -> Result<EntrySegment, String> {
    let (name, called) = match segment.strip_suffix("()") {
        Some(name) => (name, true),
        None => (segment, false),
    };
    if name.is_empty() {
        return Err("has an empty segment".to_string());
    }
    if let Some(bad) = name
        .chars()
        .find(|&c| !(c == '_' || c == '*' || c.is_alphanumeric()))
    {
        return Err(format!(
            "holds `{bad}`, which no name in a call chain holds"
        ));
    }
    Ok(EntrySegment {
        glob: name.to_string(),
        called,
    })
}

impl EntrySegment {
    /// Whether the receiver segment `segment` is a name the glob matches,
    /// called when `()` follows the glob. A segment no entry can write never
    /// matches.
    fn matches(&self, segment: &Segment) -> bool {
        match segment {
            Segment::Name { name, called } => *called == self.called && glob(&self.glob, name),
            Segment::Written(_) => false,
        }
    }
}

/// Whether `text` matches `pattern`, where `*` stands for zero or more characters.
pub(super) fn glob(pattern: &str, text: &str) -> bool {
    let parts: Vec<&str> = pattern.split('*').collect();
    let [first, middle @ .., last] = parts.as_slice() else {
        return pattern == text;
    };
    let fits =
        text.len() >= first.len() + last.len() && text.starts_with(first) && text.ends_with(last);
    if !fits {
        return false;
    }
    let mut rest = &text[first.len()..text.len() - last.len()];
    for part in middle {
        let Some(at) = rest.find(part) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_stars_match_any_run_of_characters() {
        let cases = [
            ("print", "print", true),
            ("print", "print_rich", false),
            ("get_*", "get_ticks_msec", true),
            ("get_*", "get", false),
            ("*Server2D", "PhysicsServer2D", true),
            ("a*b*c", "abc", true),
            ("a*b*c", "aXbYbc", true),
            ("a*b*c", "acb", false),
            ("ab*ba", "aba", false),
        ];
        for (pattern, text, want) in cases {
            assert_eq!(glob(pattern, text), want, "{pattern} on {text}");
        }
    }

    /// The `call` rows of SPEC.md §6.2 and §6.3, and more: an entry, the
    /// first call of a line of code, whether the entry matches it, its key.
    const CALL_ROWS: [(&str, &str, bool, &str); 15] = [
        ("print", "self.print(\"x\")", true, "print"),
        ("print", "logger.print(\"x\")", false, "logger.print"),
        (
            "*.create_timer",
            "node.get_tree().create_timer(1)",
            true,
            "node.get_tree().create_timer",
        ),
        (
            "get_tree().create_timer",
            "node.get_tree().create_timer(1)",
            false,
            "node.get_tree().create_timer",
        ),
        ("*.play", "$Anim.play()", true, "$Anim.play"),
        (
            "get_tree().create_timer",
            "self.get_tree().create_timer(1.0)",
            true,
            "get_tree().create_timer",
        ),
        (
            "get_node().play",
            "get_node(\"A\").play()",
            true,
            "get_node().play",
        ),
        (
            "get_tree.create_timer",
            "get_tree().create_timer(1)",
            false,
            "get_tree().create_timer",
        ),
        (
            "Time.get_ticks_msec",
            "x.Time.get_ticks_msec()",
            false,
            "x.Time.get_ticks_msec",
        ),
        (
            "Time.get_*",
            "Time.get_ticks_msec()",
            true,
            "Time.get_ticks_msec",
        ),
        ("*.finished", "finished()", false, "finished"),
        ("*.play", "a[0].play()", true, "a[0].play"),
        ("Log.*", "Log.info(x)", true, "Log.info"),
        ("*.x.play", "$A.x.play()", true, "$A.x.play"),
        ("*.x.play", "x.play()", false, "x.play"),
    ];

    #[test]
    fn call_entries_match_the_spec_rows() {
        let cases = CALL_ROWS;
        for (entry, code, want, key) in cases {
            let source = format!("func f():\n\t{code}\n");
            let facts = crate::script::extract("a.gd", source.as_bytes());
            let call = &facts.calls[0];
            let entry = CallEntry::parse(entry).unwrap();
            assert_eq!(entry.matches(call), want, "{entry:?} on {code}");
            assert_eq!(call.key(), key, "{code}");
        }
    }

    #[test]
    fn call_entry_mistakes_are_rejected() {
        let entries = [
            "Time..get",
            ".print",
            "print.",
            "Time.get-x",
            "get_node(\"A\").play",
            "get_node(.play",
            "print()",
            "self.print",
            "*.*",
            "a**",
            "a.*.b",
            "$Anim.play",
        ];
        for entry in entries {
            assert!(CallEntry::parse(entry).is_err(), "{entry}");
        }
    }
}
