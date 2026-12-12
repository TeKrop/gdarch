//! The entries of a `[[forbid]]` matcher list, and the checks every
//! matcher shares on them (SPEC.md §6.2).
use std::ops::Range;

use toml::Spanned;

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
/// shares come first: an empty list, an empty entry, `*` alone.
pub(super) fn entries<T>(
    field: &str,
    list: &Spanned<Vec<Spanned<String>>>,
    parse: fn(&str) -> Result<T, String>,
) -> Result<Entries<T>, (Range<usize>, String)> {
    if list.get_ref().is_empty() {
        return Err((list.span(), format!("`{field}` is empty, leave it out")));
    }
    let mut entries = Entries::default();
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
