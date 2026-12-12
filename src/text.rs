//! A parser for the text format that `.tscn`, `.tres` and `project.godot`
//! share, Godot's `ResourceLoaderText`, `ConfigFile` and `VariantParser`.
use std::borrow::Cow;

use crate::model::{ParseError, Position, Span, is_resource_path, without_bom};

/// The text of a file's `bytes`, without a UTF-8 byte order mark.
pub(crate) fn decode(bytes: &[u8]) -> Cow<'_, str> {
    String::from_utf8_lossy(without_bom(bytes))
}

/// One `[tag key=value ...]` header and the `key = value` lines below it.
pub(crate) struct Section<'s> {
    pub(crate) tag: &'s str,
    /// The header, `[` to `]`.
    pub(crate) span: Span,
    attributes: Vec<(&'s str, Value<'s>)>,
    pub(crate) properties: Vec<Property<'s>>,
}

impl Section<'_> {
    pub(crate) fn attribute(&self, key: &str) -> Option<&Value<'_>> {
        self.attributes
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }

    /// The header's values, in order.
    pub(crate) fn attribute_values(&self) -> impl Iterator<Item = &Value<'_>> {
        self.attributes.iter().map(|(_, value)| value)
    }

    pub(crate) fn text(&self, key: &str) -> Option<String> {
        self.attribute(key)
            .and_then(Value::text)
            .map(str::to_string)
    }
}

pub(crate) struct Property<'s> {
    pub(crate) key: String,
    pub(crate) value: Value<'s>,
    /// The key to the end of the value.
    pub(crate) span: Span,
}

/// A value as written. Dictionaries become lists of keys and values, since
/// extraction only looks for the references inside them.
pub(crate) enum Value<'s> {
    /// A `"..."`, `&"..."` or `@"..."` literal, unescaped.
    String(String),
    /// A number, `true`, `false`, `null` or any other bare word.
    Word(&'s str),
    /// `Name(args)`, and `Array[T](args)` with the type first among the args.
    Call {
        name: &'s str,
        args: Vec<Self>,
    },
    List(Vec<Self>),
}

impl Value<'_> {
    /// The text of a string or a bare word.
    pub(crate) fn text(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            Self::Word(word) => Some(word),
            Self::Call { .. } | Self::List(_) => None,
        }
    }

    /// Every complete `res://` or `uid://` string inside the value, nested
    /// ones and dictionary keys included, in order.
    pub(crate) fn resource_paths(&self) -> Vec<String> {
        match self {
            Self::String(text) if is_resource_path(text) => vec![text.clone()],
            Self::String(_) | Self::Word(_) => Vec::new(),
            Self::Call { args: items, .. } | Self::List(items) => {
                items.iter().flat_map(Self::resource_paths).collect()
            }
        }
    }

    /// The id of every `SubResource(...)` inside the value, nested ones
    /// included, in order.
    pub(crate) fn sub_resource_ids(&self) -> Vec<&str> {
        if let Some(id) = self.call_argument("SubResource") {
            return vec![id];
        }
        match self {
            Self::String(_) | Self::Word(_) => Vec::new(),
            Self::Call { args: items, .. } | Self::List(items) => {
                items.iter().flat_map(Self::sub_resource_ids).collect()
            }
        }
    }

    /// The first argument of a `name(...)` call.
    pub(crate) fn call_argument(&self, name: &str) -> Option<&str> {
        match self {
            Self::Call { name: called, args } if *called == name => args.first()?.text(),
            _ => None,
        }
    }
}

/// What [`parse`] read from a file.
pub(crate) struct Parsed<'s> {
    /// The properties above the first header, such as `project.godot`'s
    /// `config_version`.
    pub(crate) preamble: Vec<Property<'s>>,
    pub(crate) sections: Vec<Section<'s>>,
    /// The first syntax error, at the start of its line.
    pub(crate) error: Option<ParseError>,
}

/// Every section of `text`, and the first syntax error. A section with a
/// syntax error is dropped up to the next line that starts with `[`.
pub(crate) fn parse(text: &str) -> Parsed<'_> {
    let mut cursor = Cursor {
        text,
        pos: 0,
        line: 1,
        line_start: 0,
        depth: 0,
    };
    let mut preamble = Vec::new();
    let mut sections: Vec<Section<'_>> = Vec::new();
    let mut error_line = None;
    while cursor.skip_blank() {
        let line = cursor.line;
        if cursor.item(&mut preamble, &mut sections).is_none() {
            error_line.get_or_insert(line);
            cursor.skip_to_next_section();
        }
    }
    Parsed {
        preamble,
        sections,
        error: error_line.map(|line| ParseError {
            line,
            column: 1,
            message: "invalid syntax, so gdarch skips to the next section".to_string(),
        }),
    }
}

/// How deep `[`, `{` and `(` may nest. Godot writes a few levels; the limit
/// only keeps a hostile file from overflowing the stack.
const MAX_DEPTH: usize = 256;

/// Whether `byte` is plain in a packed array: not a newline, a `;` comment or
/// a structure byte.
fn is_array_byte(byte: u8) -> bool {
    byte != b'\n' && !b";()[]{}".contains(&byte)
}

/// Whether `name` is a packed array of numbers or base64 text, which holds no
/// reference; a packed type missing here is just parsed the slow way.
fn is_packed_numbers(name: &str) -> bool {
    matches!(
        name,
        "PackedByteArray"
            | "PackedInt32Array"
            | "PackedInt64Array"
            | "PackedFloat32Array"
            | "PackedFloat64Array"
            | "PackedVector2Array"
            | "PackedVector3Array"
            | "PackedVector4Array"
            | "PackedColorArray"
    )
}

struct Cursor<'s> {
    text: &'s str,
    pos: usize,
    line: usize,
    /// The byte offset where `line` starts.
    line_start: usize,
    /// How many sequences are open.
    depth: usize,
}

impl<'s> Cursor<'s> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let byte = self.peek()?;
        self.pos += 1;
        if byte == b'\n' {
            self.line += 1;
            self.line_start = self.pos;
        }
        Some(byte)
    }

    /// The 1-based line and character column of the next byte.
    fn position(&self) -> Position {
        // shortcut: counts the line's characters each time, fine for the
        // short lines Godot writes; keep a running count if a profile shows it.
        // Callers stand on `[`, a key's first byte or just past a value's
        // ASCII end, so `pos` is a char boundary and the slice can't panic.
        let column = self.text[self.line_start..self.pos].chars().count() + 1;
        Position {
            line: self.line,
            column,
        }
    }

    /// From `start`, a [`Cursor::position`], to the next byte.
    fn span_from(&self, start: Position) -> Span {
        let end = self.position();
        Span {
            line: start.line,
            column: start.column,
            end_line: end.line,
            end_column: end.column,
        }
    }

    fn eat(&mut self, byte: u8) -> Option<()> {
        (self.peek() == Some(byte)).then(|| {
            self.bump();
        })
    }

    /// Skips whitespace and `;` comments. `false` at the end of the text.
    fn skip_blank(&mut self) -> bool {
        self.take_while(|byte| byte.is_ascii_whitespace());
        while self.peek() == Some(b';') {
            self.skip_line();
            self.take_while(|byte| byte.is_ascii_whitespace());
        }
        self.peek().is_some()
    }

    fn skip_line(&mut self) {
        while self.bump().is_some_and(|byte| byte != b'\n') {}
    }

    fn skip_to_next_section(&mut self) {
        self.skip_line();
        while self.peek().is_some_and(|byte| byte != b'[') {
            self.skip_line();
        }
    }

    /// The bytes from here while `keep` holds, or `None` if there are none.
    fn take_while(&mut self, keep: impl Fn(u8) -> bool) -> Option<&'s str> {
        let start = self.pos;
        while self.peek().is_some_and(&keep) {
            self.bump();
        }
        // `keep` stops on an ASCII byte or at the end, both char boundaries.
        (self.pos > start).then(|| &self.text[start..self.pos])
    }

    fn word(&mut self) -> Option<&'s str> {
        self.take_while(|byte| byte.is_ascii_alphanumeric() || b"_.+-".contains(&byte))
    }

    /// Reads one section header into `sections`, or one property into its
    /// last section, or into `preamble` above the first header. `None` on a
    /// syntax error.
    fn item(
        &mut self,
        preamble: &mut Vec<Property<'s>>,
        sections: &mut Vec<Section<'s>>,
    ) -> Option<()> {
        if self.peek() == Some(b'[') {
            sections.push(self.section()?);
            return Some(());
        }
        let property = self.property()?;
        match sections.last_mut() {
            Some(section) => section.properties.push(property),
            None => preamble.push(property),
        }
        Some(())
    }

    fn section(&mut self) -> Option<Section<'s>> {
        let start = self.position();
        self.eat(b'[')?;
        let tag = self.word()?;
        let mut attributes = Vec::new();
        self.skip_blank();
        while self.eat(b']').is_none() {
            let key = self.word()?;
            self.skip_blank();
            self.eat(b'=')?;
            attributes.push((key, self.value()?));
            self.skip_blank();
        }
        Some(Section {
            tag,
            span: self.span_from(start),
            attributes,
            properties: Vec::new(),
        })
    }

    fn property(&mut self) -> Option<Property<'s>> {
        let start = self.position();
        let key = if self.peek() == Some(b'"') {
            self.string()?
        } else {
            let key = self.take_while(|byte| byte != b'=' && !byte.is_ascii_whitespace());
            key?.to_string()
        };
        self.skip_blank();
        self.eat(b'=')?;
        let value = self.value()?;
        let span = self.span_from(start);
        Some(Property { key, value, span })
    }

    fn value(&mut self) -> Option<Value<'s>> {
        self.skip_blank();
        match self.peek()? {
            b'"' => self.string().map(Value::String),
            // A StringName is a string to extraction. Godot still reads 3.x's
            // `@"..."` and has no `^"..."` literal (`core/variant/variant_parser.cpp`,
            // 4.7-stable, lines 263-266 and 509; 4.8-stable, lines 264-267 and 510).
            b'&' | b'@' => {
                self.bump();
                self.string().map(Value::String)
            }
            b'[' => {
                self.bump();
                self.sequence(b']').map(Value::List)
            }
            b'{' => {
                self.bump();
                self.sequence(b'}').map(Value::List)
            }
            _ => self.word_value(),
        }
    }

    /// A bare word, a `Name(...)` call or a typed `Array[T](...)`.
    fn word_value(&mut self) -> Option<Value<'s>> {
        let name = self.word()?;
        let mut args = Vec::new();
        if self.eat(b'[').is_some() {
            args = self.sequence(b']')?;
        }
        if self.eat(b'(').is_none() {
            return args.is_empty().then_some(Value::Word(name));
        }
        if is_packed_numbers(name) {
            // An image or a mesh is millions of numbers that hold no reference.
            self.skip_to_close_paren()?;
        } else {
            args.extend(self.sequence(b')')?);
        }
        Some(Value::Call { name, args })
    }

    // shortcut: a ')' inside a string still ends the call early; Godot writes numbers and base64, which hold none, so read quotes if that changes.
    /// Skips to and past the `)` that ends a packed number array's arguments,
    /// ignoring `;` comments. `None` at the end of the text or at a `(`, `[`,
    /// `]`, `{` or `}`, which a packed array never holds, so a truncated one
    /// can't swallow what follows.
    fn skip_to_close_paren(&mut self) -> Option<()> {
        loop {
            self.skip_array_run();
            match self.bump()? {
                b')' => return Some(()),
                b';' => self.skip_line(),
                // `bump` already counted the line.
                b'\n' => (),
                _ => return None,
            }
        }
    }

    /// Skips the bytes that need no care: no newline, `;` or structure byte.
    /// `pos` moves without `bump`, which keeps a 13 MB array fast.
    fn skip_array_run(&mut self) {
        let rest = &self.text.as_bytes()[self.pos..];
        self.pos += rest.iter().take_while(|&&byte| is_array_byte(byte)).count();
    }

    /// Values up to `close`, separated by `,`, or by `:` between a key and
    /// its value in a dictionary or an `Object(...)`. `None` past `MAX_DEPTH`.
    fn sequence(&mut self, close: u8) -> Option<Vec<Value<'s>>> {
        self.depth += 1;
        let items = (self.depth <= MAX_DEPTH)
            .then(|| self.items(close))
            .flatten();
        self.depth -= 1;
        items
    }

    fn items(&mut self, close: u8) -> Option<Vec<Value<'s>>> {
        let mut items = Vec::new();
        self.skip_blank();
        while self.eat(close).is_none() {
            items.push(self.value()?);
            self.skip_blank();
            self.separator(close)?;
            self.skip_blank();
        }
        Some(items)
    }

    /// Eats the `,` or `:` after an item. `None` unless one or `close` is next.
    fn separator(&mut self, close: u8) -> Option<()> {
        match self.peek()? {
            b',' | b':' => {
                self.bump();
                Some(())
            }
            byte if byte == close => Some(()),
            _ => None,
        }
    }

    /// A `"..."` literal with its escapes resolved. It may span lines.
    fn string(&mut self) -> Option<String> {
        self.eat(b'"')?;
        let mut bytes = Vec::new();
        loop {
            match self.bump()? {
                b'"' => return Some(String::from_utf8_lossy(&bytes).into_owned()),
                b'\\' => self.escape(&mut bytes)?,
                byte => bytes.push(byte),
            }
        }
    }

    fn escape(&mut self, bytes: &mut Vec<u8>) -> Option<()> {
        let unescaped = match self.bump()? {
            b'n' => '\n',
            b't' => '\t',
            b'r' => '\r',
            b'b' => '\u{8}',
            b'f' => '\u{c}',
            b'u' => self.unicode_escape()?,
            // `\é` keeps the raw byte, so the UTF-8 sequence stays whole.
            other if !other.is_ascii() => {
                bytes.push(other);
                return Some(());
            }
            other => char::from(other),
        };
        let mut buffer = [0; 4];
        bytes.extend_from_slice(unescaped.encode_utf8(&mut buffer).as_bytes());
        Some(())
    }

    /// The character of a `\uXXXX` escape, after the `u`.
    fn unicode_escape(&mut self) -> Option<char> {
        let digits = self.text.get(self.pos..self.pos + 4)?;
        // `from_str_radix` alone would also take a sign, as in `\u+041`.
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return None;
        }
        let code = u32::from_str_radix(digits, 16).ok()?;
        // Four hex digits hold no newline, so the line count stays right.
        self.pos += 4;
        // shortcut: a 6-digit \U escape and surrogate pairs read as U+FFFD, until a
        // scene fact needs exact text outside the Basic Multilingual Plane.
        Some(char::from_u32(code).unwrap_or(char::REPLACEMENT_CHARACTER))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_skips_a_broken_section_and_keeps_the_next() {
        let Parsed {
            sections, error, ..
        } = parse("[node name=\"A\" (]\nx = 1\n[node name=\"B\"]\ny = [1,\n");
        assert_eq!(error.map(|error| error.line), Some(1), "A's header");
        let names: Vec<_> = sections.iter().filter_map(|s| s.text("name")).collect();
        assert_eq!(names, ["B"]);
        assert!(
            sections[0].properties.is_empty(),
            "the broken property is dropped"
        );
    }

    #[test]
    fn a_section_spans_its_header_and_a_property_its_key_to_its_value() {
        let sections = parse("[node name=\"é\"]\n\tx = NodePath(\"..\") ; note\n").sections;
        let header = Span {
            line: 1,
            column: 1,
            end_line: 1,
            end_column: 16,
        };
        let property = Span {
            line: 2,
            column: 2,
            end_line: 2,
            end_column: 20,
        };
        assert_eq!(sections[0].span, header);
        assert_eq!(sections[0].properties[0].span, property);
    }

    #[test]
    fn parse_unescapes_strings_and_keeps_utf8_after_a_backslash() {
        let sections = parse(r#"[node name="a\"b\néabc\é"]"#).sections;
        assert_eq!(sections[0].text("name").as_deref(), Some("a\"b\néabcé"));
    }

    #[test]
    fn parse_rejects_a_signed_unicode_escape() {
        let sections = parse(r#"[node name="\u+041"]"#).sections;
        assert!(sections.is_empty(), "the header is a syntax error");
    }

    #[test]
    fn parse_drops_a_value_nested_too_deep_and_keeps_the_next_section() {
        let depth = 10_000;
        let text = format!(
            "[resource]\nx = {}{}\n[node name=\"B\"]\n",
            "[".repeat(depth),
            "]".repeat(depth)
        );
        let sections = parse(&text).sections;
        assert!(
            sections[0].properties.is_empty(),
            "the deep value is dropped"
        );
        assert_eq!(sections[1].text("name").as_deref(), Some("B"));
    }

    #[test]
    fn parse_keeps_a_value_at_the_depth_limit() {
        let text = format!(
            "[resource]\nx = {}{}\n",
            "[".repeat(MAX_DEPTH),
            "]".repeat(MAX_DEPTH)
        );
        assert_eq!(parse(&text).sections[0].properties.len(), 1);
    }

    #[test]
    fn parse_keeps_no_numbers_of_a_packed_number_array() {
        for name in [
            "PackedByteArray",
            "PackedInt32Array",
            "PackedInt64Array",
            "PackedFloat32Array",
            "PackedFloat64Array",
            "PackedVector2Array",
            "PackedVector3Array",
            "PackedVector4Array",
            "PackedColorArray",
        ] {
            let text = format!("[resource]\nx = {name}(1, 2,\n3)\ny = 1\n");
            let Parsed {
                sections, error, ..
            } = parse(&text);
            assert!(error.is_none(), "{name}");
            assert!(
                matches!(&sections[0].properties[0].value, Value::Call { args, .. } if args.is_empty()),
                "{name}"
            );
        }
        let text = "[resource]\nx = PackedByteArray(1, 2,\n3)\ny = PackedStringArray(\"a\")\n";
        let Parsed {
            sections, error, ..
        } = parse(text);
        assert!(error.is_none());
        let [x, y] = &sections[0].properties[..] else {
            panic!("two properties");
        };
        assert!(
            matches!(&x.value, Value::Call { name: "PackedByteArray", args } if args.is_empty())
        );
        assert_eq!(x.span.end_line, 3, "the newline inside is still counted");
        assert_eq!(y.span.line, 4);
        assert!(
            matches!(&y.value, Value::Call { args, .. } if args.len() == 1),
            "strings stay"
        );
    }

    #[test]
    fn parse_skips_the_base64_text_of_a_packed_byte_array() {
        let text = "[resource]\nx = PackedByteArray(\"AAEC/w==\")\ny = 1\n";
        let Parsed {
            sections, error, ..
        } = parse(text);
        assert!(error.is_none());
        let [x, y] = &sections[0].properties[..] else {
            panic!("two properties");
        };
        assert!(matches!(&x.value, Value::Call { args, .. } if args.is_empty()));
        assert_eq!(y.span.line, 3);
    }

    #[test]
    fn parse_ends_a_packed_number_array_at_a_paren_in_a_string() {
        let Parsed { error, .. } = parse("[resource]\nx = PackedByteArray(\"a)b\")\n");
        assert_eq!(error.map(|error| error.line), Some(2));
    }

    #[test]
    fn parse_rejects_an_unclosed_packed_number_array() {
        let Parsed { error, .. } = parse("[resource]\nx = PackedFloat32Array(1, 2\n");
        assert_eq!(error.map(|error| error.line), Some(2));
    }

    #[test]
    fn parse_stops_a_truncated_packed_number_array_at_the_next_section() {
        let text = "[resource]\nx = PackedByteArray(1, 2\n[node name=\"B\"]\ny = Vector2(1, 2)\n";
        let Parsed {
            sections, error, ..
        } = parse(text);
        assert_eq!(error.map(|error| error.line), Some(2));
        // Recovery skips the line it stopped on, as for a sequence.
        assert_eq!(sections.len(), 1);
    }

    #[test]
    fn parse_skips_a_comment_inside_a_packed_number_array() {
        let Parsed {
            sections, error, ..
        } = parse("[resource]\nx = PackedByteArray(1, ; a)\n2)\n");
        assert!(error.is_none());
        assert!(
            matches!(&sections[0].properties[0].value, Value::Call { args, .. } if args.is_empty())
        );
    }
}
