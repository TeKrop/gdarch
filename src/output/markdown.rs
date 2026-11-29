//! Renders the Markdown of a rule page for a terminal, so `gdarch rule <id>`
//! prints no Markdown syntax. It handles only what the docs generator writes.
use std::fmt::Write;
use std::iter::Peekable;
use std::str::Lines;

use super::style::{HEADING, LITERAL, paint};

/// The indent of a code block's lines, which replaces the fences.
const CODE_INDENT: &str = "    ";

/// `markdown` with styled headings, code blocks and quotes indented without
/// fences or `>`, inline code styled without backticks, links as their text,
/// and tables aligned. A `mermaid` block is left out, since a terminal can't draw it,
/// and so is a heading whose section holds only that block. A heading drops the
/// site's icons, so a Before heading and a level keep their names without them.
pub(crate) fn to_terminal(markdown: &str) -> String {
    let mut out = String::new();
    let mut lines = markdown.lines().peekable();
    while let Some(line) = lines.next() {
        if let Some(language) = line.strip_prefix("```") {
            code_block(&mut out, language, &mut lines);
        } else if line.starts_with('|') {
            table(&mut out, line, &mut lines);
        } else if line.starts_with('#') && heads_only_a_diagram(&lines) {
            lines.next();
        } else if line.starts_with('#')
            && let Some(heading) = line.trim_start_matches('#').strip_prefix(' ')
        {
            // Inline styles would end the heading's style, so it keeps only their text.
            let plain = anstream::adapter::strip_str(&inline(heading)).to_string();
            let _ = writeln!(out, "{}", paint(HEADING, plain));
        } else if line.trim_start().starts_with("> ") {
            quote(&mut out, line, &mut lines);
        } else if line.trim().is_empty() {
            out.push('\n');
        } else {
            paragraph(&mut out, line, &mut lines);
        }
    }
    out
}

/// The widest a paragraph line of a rule page runs, about the width the rule
/// docs take in the source, so a page reads at one width.
const WIDTH: usize = 72;

/// Writes the paragraph or list item `first` starts, with the lines of
/// `lines` that continue it, wrapped. A list item's later lines hang under
/// its text.
fn paragraph(out: &mut String, first: &str, lines: &mut Peekable<Lines<'_>>) {
    let mut text = first.to_string();
    while let Some(next) = lines.next_if(|line| continues(line)) {
        text.push(' ');
        text.push_str(next.trim());
    }
    let hang = if first.starts_with("- ") { "  " } else { "" };
    wrap(out, &inline(&text), "", hang);
}

/// Writes the quote `first` starts, with the quote lines of `lines` at its
/// indent, wrapped. A quote keeps its indent and moves two columns further in.
fn quote(out: &mut String, first: &str, lines: &mut Peekable<Lines<'_>>) {
    let indent = &first[..first.len() - first.trim_start().len()];
    let marker = format!("{indent}> ");
    let mut text = first[marker.len()..].to_string();
    while let Some(next) = lines.next_if(|line| line.starts_with(&marker)) {
        text.push(' ');
        text.push_str(&next[marker.len()..]);
    }
    let prefix = format!("{indent}  ");
    wrap(out, &inline(&text), &prefix, &prefix);
}

/// Writes `text` in lines of at most [`WIDTH`] columns, the first after
/// `first` and the others after `rest`. It breaks only at spaces, so a long
/// URL keeps a line of its own.
fn wrap(out: &mut String, text: &str, first: &str, rest: &str) {
    let mut words = text.split(' ');
    let mut line = format!("{first}{}", words.next().unwrap_or_default());
    let mut used = width(&line);
    for word in words {
        let word_width = width(word);
        if used + 1 + word_width > WIDTH {
            let _ = writeln!(out, "{line}");
            line = rest.to_string();
            used = width(rest);
        } else {
            line.push(' ');
            used += 1;
        }
        line.push_str(word);
        used += word_width;
    }
    let _ = writeln!(out, "{line}");
}

/// Whether `line` goes on the paragraph above it, so it isn't blank and
/// starts no block, list item or heading.
fn continues(line: &str) -> bool {
    let trimmed = line.trim_start();
    let starts_block = ["```", "|", "#", "> ", "- "]
        .iter()
        .any(|start| trimmed.starts_with(start));
    !trimmed.is_empty() && !starts_block
}

/// Whether `lines`, which follow a heading, start with a blank line and a
/// `mermaid` fence, so the heading's section has nothing a terminal shows.
fn heads_only_a_diagram(lines: &Peekable<Lines<'_>>) -> bool {
    let mut after = lines.clone();
    after.next() == Some("") && after.next() == Some("```mermaid")
}

/// Writes the code block whose opening fence came just before `lines`,
/// through its closing fence. A `mermaid` block writes nothing and also
/// takes the blank line after it.
fn code_block(out: &mut String, language: &str, lines: &mut Peekable<Lines<'_>>) {
    let block = lines.by_ref().take_while(|line| *line != "```");
    if language == "mermaid" {
        block.for_each(drop);
        lines.next_if_eq(&"");
        return;
    }
    for line in block {
        if line.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "{CODE_INDENT}{line}");
        }
    }
}

/// Writes the table whose first row is `first` and whose other rows start
/// `lines`, with aligned columns and without the `|---|` row.
fn table(out: &mut String, first: &str, lines: &mut Peekable<Lines<'_>>) {
    let mut rows = vec![first];
    while let Some(row) = lines.next_if(|row| row.starts_with('|')) {
        rows.push(row);
    }
    let rows: Vec<Vec<String>> = rows
        .iter()
        .filter(|row| !row.starts_with("|---"))
        .map(|row| cells(row))
        .collect();
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| column_width(&rows, column))
        .collect();
    for row in &rows {
        let mut line = String::new();
        for (cell, column_width) in row.iter().zip(&widths) {
            // Pad by the visible width, since the escapes take no columns.
            let padding = column_width - width(cell);
            let _ = write!(line, "{cell}{:padding$}  ", "");
        }
        let _ = writeln!(out, "{}", line.trim_end());
    }
}

/// The visible width of the widest cell in `column`.
fn column_width(rows: &[Vec<String>], column: usize) -> usize {
    let cells = rows.iter().filter_map(|row| row.get(column));
    cells.map(|cell| width(cell)).max().unwrap_or(0)
}

/// The cells of the table row `row`, each rendered with [`inline`].
fn cells(row: &str) -> Vec<String> {
    let row = row.trim().trim_start_matches('|').trim_end_matches('|');
    row.split('|').map(|cell| inline(cell.trim())).collect()
}

/// The columns `text` takes in a terminal, without its escapes.
fn width(text: &str) -> usize {
    // shortcut: counts chars, so a wide character misaligns a table; use unicode-width when a page holds one.
    let parts = anstream::adapter::strip_str(text);
    parts.map(|part| part.chars().count()).sum()
}

/// `text` with inline code in [`LITERAL`] and without backticks, each
/// link as its text, followed by its URL when the URL is absolute, and
/// without the site's icons.
fn inline(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(['`', '[', ':']) {
        let (before, from) = rest.split_at(at);
        out.push_str(before);
        // A lone `` ` ``, `[` or `:` stays as it is.
        let (rendered, after) = code(from)
            .or_else(|| link(from))
            .or_else(|| icon(from))
            .unwrap_or_else(|| (from[..1].to_string(), &from[1..]));
        out.push_str(&rendered);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// The inline code that starts `text`, styled, and the text after it.
fn code(text: &str) -> Option<(String, &str)> {
    let (code, after) = text.strip_prefix('`')?.split_once('`')?;
    Some((paint(LITERAL, code), after))
}

/// The empty rendering of the icon that starts `text`, such as
/// `:lucide-circle-x:{ .level-error } `, and the text after it.
fn icon(text: &str) -> Option<(String, &str)> {
    let (_, rest) = text.strip_prefix(":lucide-")?.split_once(':')?;
    let (_, after) = rest.strip_prefix('{')?.split_once("} ")?;
    Some((String::new(), after))
}

/// The link that starts `text`, as its rendered label, with the URL in
/// parentheses when it's absolute, and the text after it. A relative URL
/// names a page of the site, which means nothing in a terminal.
fn link(text: &str) -> Option<(String, &str)> {
    let (label, rest) = text.strip_prefix('[')?.split_once("](")?;
    if label.contains(']') {
        return None;
    }
    let (url, after) = rest.split_once(')')?;
    let label = inline(label);
    let rendered = if url.starts_with("https://") {
        format!("{label} ({url})")
    } else {
        label
    };
    Some((rendered, after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paragraphs_and_quotes_wrap_at_one_width_and_keep_each_url_whole() {
        let url =
            "https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html";
        let long = format!(
            "Split the file so each part uses fewer files. In a scene, give each part its own node, as the [guide]({url}) suggests.\n"
        );
        let short = "A paragraph wrapped\nshort in the source.\n";
        let item = "- An item that runs on well past the width of the page, so its second line hangs under it.\n";
        let quoted = "  > A quote that runs on well past the width of the page, so it wraps\n  > and joins.\n";
        let out = to_terminal(&format!("{long}\n{short}\n{item}\n{quoted}"));
        assert_eq!(
            out,
            format!(
                "Split the file so each part uses fewer files. In a scene, give each part\n\
                 its own node, as the guide\n\
                 ({url})\n\
                 suggests.\n\
                 \n\
                 A paragraph wrapped short in the source.\n\
                 \n\
                 - An item that runs on well past the width of the page, so its second\n  \
                 line hangs under it.\n\
                 \n    \
                 A quote that runs on well past the width of the page, so it wraps\n    \
                 and joins.\n"
            )
        );
    }
}
