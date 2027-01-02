//! The entries of a `[[forbid]]` or `[[require]]` matcher list, and the checks every
//! matcher shares on them (SPEC.md §6.2).
use std::ops::Range;

use toml::Spanned;

use crate::model::is_name_char;

/// The entries of one matcher list, each parsed with its text, and a
/// config warning at each entry that repeats an earlier one (SPEC.md §7.10).
#[derive(Debug)]
pub(super) struct Entries<T> {
    pub(super) parsed: Vec<Entry<T>>,
    pub(super) duplicates: Vec<(Range<usize>, String)>,
}

/// No entries, for a matcher the table leaves out.
impl<T> Default for Entries<T> {
    fn default() -> Self {
        Self {
            parsed: Vec::new(),
            duplicates: Vec::new(),
        }
    }
}

/// One entry of a matcher list, parsed, with its text as the config writes it.
#[derive(Debug)]
pub(super) struct Entry<T> {
    pub(super) matcher: T,
    pub(super) text: String,
    /// Where the config writes it.
    pub(super) span: Range<usize>,
}

/// The entries of the matcher list `field`, parsed with `parse`, or the
/// span and message of the first config error. The checks every matcher
/// shares come first: an empty list, an empty entry, `*` alone except in
/// `var`.
pub(super) fn entries<T>(
    field: &str,
    list: &Spanned<Vec<Spanned<String>>>,
    parse: fn(&str) -> Result<T, String>,
) -> Result<Entries<T>, (Range<usize>, String)> {
    if list.get_ref().is_empty() {
        return Err((
            list.span(),
            format!("`{field}` is empty, list at least one entry"),
        ));
    }
    let mut entries = Entries::default();
    for entry in list.get_ref() {
        let text = entry.get_ref();
        let error = |message: String| (entry.span(), format!("`{field}` entry `{text}` {message}"));
        match text.as_str() {
            "" => return Err((entry.span(), format!("`{field}` holds an empty entry"))),
            "*" if field != "var" => {
                return Err(error(
                    "matches everything, list what the rule looks for".to_string(),
                ));
            }
            _ => {}
        }
        if entries.parsed.iter().any(|seen| seen.text == *text) {
            let message = format!("`{field}` lists `{text}` twice");
            entries.duplicates.push((entry.span(), message));
            continue;
        }
        let matcher = parse(text).map_err(error)?;
        entries.parsed.push(Entry {
            matcher,
            text: text.clone(),
            span: entry.span(),
        });
    }
    Ok(entries)
}

/// Checks the entry `text` of a `func` or `var` list: a declared name, with
/// `*` as a glob.
pub(super) fn parse_name(text: &str) -> Result<(), String> {
    if text.contains("**") {
        return Err("holds `**`, write `*`".to_string());
    }
    let mut chars = text.chars();
    match chars.find(|&c| !(c == '*' || is_name_char(c))) {
        Some(bad) => Err(format!("holds `{bad}`, which no declared name holds")),
        None => Ok(()),
    }
}

impl<T> Entries<T> {
    /// The first entry, in config order, whose matcher `matches` accepts.
    pub(super) fn first_matching(&self, matches: impl Fn(&T) -> bool) -> Option<&Entry<T>> {
        self.parsed.iter().find(|entry| matches(&entry.matcher))
    }
}

impl Entries<()> {
    /// The text of the first entry, in config order, whose glob matches
    /// `text`.
    pub(super) fn matching_text(&self, text: &str) -> Option<&str> {
        let mut parsed = self.parsed.iter();
        let entry = parsed.find(|entry| glob(&entry.text, text))?;
        Some(&entry.text)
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
            ("xy*yx", "xyx", false),
        ];
        for (pattern, text, want) in cases {
            assert_eq!(glob(pattern, text), want, "{pattern} on {text}");
        }
    }
}
