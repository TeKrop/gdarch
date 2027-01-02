//! The grammar of a `call` entry of `[[forbid]]` and `[[require]]`, which `emit`
//! and `write` entries share, and how it matches a call (SPEC.md §6.2).
use super::entries::{Entries, glob};
use crate::model::{Call, SegmentKind, is_name_char};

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

impl CallEntry {
    /// The `call` entry `text`, or why it isn't one.
    pub(super) fn parse(text: &str) -> Result<Self, String> {
        Self::parse_chain(text, "callee")
    }

    /// The `write` entry `text`: a `call` entry whose last segment is the
    /// field, or why it isn't one.
    pub(super) fn parse_write(text: &str) -> Result<Self, String> {
        Self::parse_chain(text, "field")
    }

    /// The entry `text`, or why it isn't one. `last_noun` is what messages
    /// call its last segment.
    fn parse_chain(text: &str, last_noun: &str) -> Result<Self, String> {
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
        let Some(name) = receiver.pop() else {
            unreachable!("`split` yields at least one segment");
        };
        if name.called {
            let chain = &text[..text.len() - 2];
            return Err(format!(
                "ends with `()`, write the {last_noun} alone: `{chain}`"
            ));
        }
        if receiver.iter().any(|segment| segment.glob == "*") {
            let message = "holds a lone `*` mid-chain, only a leading `*.` stands for a receiver";
            return Err(message.to_string());
        }
        Ok(Self {
            any_receiver,
            receiver,
            callee: name.glob,
        })
    }

    /// The `emit` entry `text`: a `call` entry whose last segment is the
    /// signal, or why it isn't one.
    pub(super) fn parse_emit(text: &str) -> Result<Self, String> {
        let chain = text.strip_suffix("()").unwrap_or(text);
        match chain.strip_suffix(".emit") {
            // `*.emit` and `.emit` leave no signal to suggest.
            Some("" | "*") => Err("ends with `.emit`, write the signal instead".to_string()),
            Some(signal) => Err(format!("ends with `.emit`, write the signal: `{signal}`")),
            None if text.ends_with("()") => {
                Err(format!("ends with `()`, write the signal: `{chain}`"))
            }
            None => Self::parse(text),
        }
    }

    /// Whether the entry matches `call`: the callee and the whole receiver
    /// chain, with a leading `*.` for one or more segments of any form.
    pub(super) fn matches(&self, call: &Call) -> bool {
        if !glob(&self.callee, call.callee()) {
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
        let tail = call.segments().skip(extra);
        fits && tail
            .zip(&self.receiver)
            .all(|((kind, text), entry)| entry.matches(kind, text))
    }
}

impl Entries<CallEntry> {
    /// The text of the first entry, in config order, that matches `call`.
    pub(super) fn matching(&self, call: &Call) -> Option<&str> {
        let mut parsed = self.parsed.iter();
        let entry = parsed.find(|entry| entry.matcher.matches(call))?;
        Some(&entry.text)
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
        Some("matches everything with a receiver, list what the rule looks for")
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
    if let Some(bad) = name.chars().find(|&c| !(c == '*' || is_name_char(c))) {
        return Err(format!("holds `{bad}`, which no name in a chain holds"));
    }
    Ok(EntrySegment {
        glob: name.to_string(),
        called,
    })
}

impl EntrySegment {
    /// Whether a receiver segment of `kind` and `text` is a name the glob
    /// matches, called when `()` follows the glob. A segment no entry can
    /// write never matches.
    fn matches(&self, kind: SegmentKind, text: &str) -> bool {
        let called = match kind {
            SegmentKind::Name => false,
            SegmentKind::Called => true,
            SegmentKind::Written => return false,
        };
        called == self.called && glob(&self.glob, text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `call` rows of SPEC.md §6.2 and §6.3, and more: an entry, the
    /// first call of a line of code, whether the entry matches it, its key.
    const CALL_ROWS: [(&str, &str, bool, &str); 21] = [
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
        ("*.play", "a [ 0 ].play()", true, "a[0].play"),
        ("*.play", "a[\n\t\t0 # c\n\t].play()", true, "a[0].play"),
        (
            "*.play",
            "get_node(\"A\")[0].play()",
            true,
            "get_node()[0].play",
        ),
        ("Log.*", "Log.info(x)", true, "Log.info"),
        ("*.x.play", "$A.x.play()", true, "$A.x.play"),
        ("*.x.play", "x.play()", false, "x.play"),
        (
            "*.make().play",
            "super.make().play()",
            true,
            "super.make().play",
        ),
        ("*.play", "self.items[0].play()", true, "items[0].play"),
        ("*.play", "items[0].play()", true, "items[0].play"),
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
            assert_eq!(call.key, key, "{code}");
        }
    }

    /// The `emit` rows of SPEC.md §6.2 and §6.3, and more: an entry, the
    /// first emit of a line of code, whether the entry matches it, its key.
    const EMIT_ROWS: [(&str, &str, bool, &str); 6] = [
        (
            "*.finished",
            "tween.emit_signal(\"finished\")",
            true,
            "tween.finished",
        ),
        ("*.finished", "finished.emit()", false, "finished"),
        (
            "*.finished",
            "tween.finished.emit()",
            true,
            "tween.finished",
        ),
        ("finished", "self.finished.emit()", true, "finished"),
        (
            "finished",
            "emit_signal(&\"finished\", 1)",
            true,
            "finished",
        ),
        (
            "tween.fin*",
            "self.tween.finished.emit()",
            true,
            "tween.finished",
        ),
    ];

    #[test]
    fn emit_entries_match_the_spec_rows() {
        for (entry, code, want, key) in EMIT_ROWS {
            let source = format!("func f():\n\t{code}\n");
            let facts = crate::script::extract("a.gd", source.as_bytes());
            let emit = &facts.emits[0];
            let entry = CallEntry::parse_emit(entry).unwrap();
            assert_eq!(entry.matches(emit), want, "{entry:?} on {code}");
            assert_eq!(emit.key, key, "{code}");
        }
    }

    /// The `write` rows of SPEC.md §6.2 and §6.3, and more: an entry, the
    /// first write of a line of code, whether the entry matches it, its key.
    const WRITE_ROWS: [(&str, &str, bool, &str); 9] = [
        ("board.piles", "board.piles[1][0] = c", true, "board.piles"),
        (
            "board.piles",
            "self.board.piles.append(c)",
            true,
            "board.piles",
        ),
        (
            "board.piles",
            "board.set(\"piles\", c)",
            true,
            "board.piles",
        ),
        (
            "board.piles",
            "game.board.piles = []",
            false,
            "game.board.piles",
        ),
        (
            "Global.canvas",
            "Global.canvas.a = 1",
            false,
            "Global.canvas.a",
        ),
        ("*.stock", "$Board.stock = []", true, "$Board.stock"),
        ("a.b", "a[0].b = 1", true, "a.b"),
        (
            "get_tree().paused",
            "get_tree().paused = true",
            true,
            "get_tree().paused",
        ),
        ("*.face_up", "face_up = true", false, "face_up"),
    ];

    #[test]
    fn write_entries_match_the_spec_rows() {
        for (entry, code, want, key) in WRITE_ROWS {
            let source = format!("func f():\n\t{code}\n");
            let facts = crate::script::extract("a.gd", source.as_bytes());
            let [write] = facts.writes.as_slice() else {
                panic!("one write expected in {code}");
            };
            let entry = CallEntry::parse_write(entry).unwrap();
            assert_eq!(entry.matches(write), want, "{entry:?} on {code}");
            assert_eq!(write.key, key, "{code}");
        }
    }

    #[test]
    fn an_emit_entry_that_ends_with_emit_names_the_signal_to_write() {
        for entry in ["*.finished.emit", "tween.finished.emit()"] {
            let message = CallEntry::parse_emit(entry).unwrap_err();
            assert!(message.contains("write the signal"), "{entry}: {message}");
        }
        let message = CallEntry::parse_emit("*.finished()").unwrap_err();
        assert!(message.contains("write the signal"), "{message}");
        assert!(!message.contains("callee"), "{message}");
        let message = CallEntry::parse_emit("*.emit").unwrap_err();
        assert!(message.contains("write the signal"), "{message}");
        assert!(!message.contains("`*`"), "{message}");
        assert!(CallEntry::parse_emit("self.finished").is_err());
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
