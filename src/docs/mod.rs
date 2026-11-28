//! The rule list and the rule pages that `gdarch rule` prints and the docs
//! site holds. The tests render the site's other generated pages and fail
//! when a committed page or schema drifts from the code.
use std::fmt::Write;
use std::path::Path;

use crate::config::Preset;
use crate::model::{Error, Level};
use crate::rules::{FixtureFile, Meta, Registered, Setting, Source, builtins};

/// The rule list with no `id`, or the page of the built-in rule `id`.
pub(crate) fn rule_docs(id: Option<&str>) -> Result<String, Error> {
    let builtins = builtins();
    let Some(id) = id else {
        return Ok(rule_list(&builtins));
    };
    builtins
        .iter()
        .find(|builtin| builtin.meta.id == id)
        .map(rule_page)
        .ok_or_else(|| Error::UnknownRule { id: id.to_string() })
}

/// One aligned line per rule: its ID, family, presets and level with no config.
fn rule_list(builtins: &[Registered]) -> String {
    let rows: Vec<[String; 4]> = builtins
        .iter()
        .map(|builtin| {
            let meta = &builtin.meta;
            let presets: Vec<&str> = meta
                .presets
                .iter()
                .map(|(preset, _)| preset.name())
                .collect();
            [
                meta.id.to_string(),
                meta.family.name().to_string(),
                or_none(presets.join(", ")),
                default_level(meta).to_string(),
            ]
        })
        .collect();
    let header = ["rule", "family", "presets", "default"].map(String::from);
    let widths: [usize; 3] = std::array::from_fn(|column| {
        rows.iter()
            .chain([&header])
            .map(|row| row[column].len())
            .max()
            .unwrap_or(0)
    });
    let mut list = String::new();
    for [id, family, presets, level] in [header].iter().chain(&rows) {
        let [id_width, family_width, presets_width] = widths;
        let _ = writeln!(
            list,
            "{id:id_width$}  {family:family_width$}  {presets:presets_width$}  {level}"
        );
    }
    list
}

/// `text`, or `none` when it is empty.
fn or_none(text: String) -> String {
    if text.is_empty() {
        "none".to_string()
    } else {
        text
    }
}

/// The rule's level with no config, which is its level in `recommended`.
fn default_level(meta: &Meta) -> &'static str {
    level_name_in(meta, Preset::Recommended)
}

/// The name of the rule's level in `preset`, `off` when the preset leaves it out.
fn level_name_in(meta: &Meta, preset: Preset) -> &'static str {
    meta.level_in(preset).map_or("off", Level::name)
}

/// The Markdown page of one built-in: its prose, diagram, how to fix it, why it
/// exists, settings, presets, baseline key and sources.
fn rule_page(builtin: &Registered) -> String {
    let meta = &builtin.meta;
    let mut page = format!("# `{}`\n\n{}", meta.id, prose(builtin.docs));
    if let Some(diagram) = meta.diagram {
        let _ = write!(page, "\n## Diagram\n\n```mermaid\n{diagram}```\n");
    }
    examples_section(&mut page, meta);
    fix_section(&mut page, meta);
    let _ = write!(page, "\n## Why\n\n{}\n", meta.why);
    settings_section(&mut page, meta);
    presets_section(&mut page, meta);
    let _ = write!(page, "\n## Baseline\n\n{}\n\n## Sources\n\n", meta.baseline);
    let sources: Vec<String> = meta.sources.iter().map(source_item).collect();
    page.push_str(&sources.join("\n"));
    page
}

/// `docs`, a `///` comment copied line by line, without the space after each `///`.
pub(crate) fn prose(docs: &str) -> String {
    let mut prose = String::new();
    for line in docs.lines() {
        prose.push_str(line.strip_prefix(' ').unwrap_or(line));
        prose.push('\n');
    }
    prose
}

/// Each example's title, prose, config and diagram, when the rule has any.
fn examples_section(page: &mut String, meta: &Meta) {
    if meta.examples.is_empty() {
        return;
    }
    page.push_str("\n## Examples\n");
    for example in meta.examples {
        let _ = write!(
            page,
            "\n### {}\n\n{}\n\n```toml\n{}```\n\n```mermaid\n{}```\n",
            example.title, example.prose, example.config, example.diagram
        );
    }
}

/// The fix prose, then the quoted files before and after the fix.
fn fix_section(page: &mut String, meta: &Meta) {
    let fix = &meta.fix;
    let _ = write!(
        page,
        "\n## How to fix\n\n{}\n\n### :lucide-circle-x:{{ .fix-before }} Before\n",
        fix.prose
    );
    quote_files(page, fix.before);
    page.push_str("\n### :lucide-circle-check:{ .fix-after } After\n");
    quote_files(page, fix.after);
}

/// Each file as its path, then its text in a fenced block.
fn quote_files(page: &mut String, files: &[FixtureFile]) {
    for FixtureFile { path, text } in files {
        let language = if Path::new(path).extension().is_some_and(|ext| ext == "gd") {
            "gdscript"
        } else {
            "ini"
        };
        let _ = write!(page, "\n`{path}`:\n\n```{language}\n{text}```\n");
    }
}

/// The settings besides `level`, with their defaults.
fn settings_section(page: &mut String, meta: &Meta) {
    page.push_str("\n## Settings\n\n");
    if meta.settings.is_empty() {
        page.push_str("None besides `level`.\n");
        let _ = write!(page, "\n```toml\n{}```\n", settings_entry(meta));
        return;
    }
    page.push_str("| Setting | Default | Meaning |\n|---|---|---|\n");
    for setting in meta.settings {
        let _ = writeln!(
            page,
            "| `{}` | `{}` | {} |",
            setting.name, setting.default, setting.doc
        );
    }
    let _ = write!(
        page,
        "\nIn `gdarch.toml`, with each setting at its default:\n\n```toml\n{}```\n",
        settings_entry(meta)
    );
    let tables: Vec<String> = meta
        .settings
        .iter()
        .filter(|setting| !setting.fields.is_empty())
        .map(|setting| format!("`{}`", setting.name))
        .collect();
    if !tables.is_empty() && !meta.examples.is_empty() {
        let _ = writeln!(
            page,
            "\n[Examples](#examples) shows {} tables.",
            tables.join(" and ")
        );
    }
    for setting in meta
        .settings
        .iter()
        .filter(|setting| !setting.fields.is_empty())
    {
        fields_table(page, setting);
    }
}

/// The rule's entry in `gdarch.toml`: the level of its first preset, or
/// `error` when it is in none, and each setting at its default. A setting
/// of tables is left out, since its default `[]` shows no table.
fn settings_entry(meta: &Meta) -> String {
    let level = meta
        .presets
        .first()
        .map_or("error", |&(_, level)| level.name());
    if meta.settings.is_empty() {
        return format!("[rules]\n{} = \"{level}\"\n", meta.id);
    }
    let mut entry = format!("[rules.{}]\nlevel = \"{level}\"\n", meta.id);
    for setting in meta
        .settings
        .iter()
        .filter(|setting| setting.fields.is_empty())
    {
        let _ = writeln!(entry, "{} = {}", setting.name, setting.default);
    }
    entry
}

/// The fields of each table in `setting`, with their defaults.
fn fields_table(page: &mut String, setting: &Setting) {
    let _ = write!(
        page,
        "\n### Fields of a `{}` entry\n\n| Field | Default | Meaning |\n|---|---|---|\n",
        setting.name
    );
    for field in setting.fields {
        let default = field
            .default
            .map_or_else(|| "required".to_string(), |default| format!("`{default}`"));
        let _ = writeln!(page, "| `{}` | {default} | {} |", field.name, field.doc);
    }
}

/// The rule's family and version, the presets it's in at their levels, and its level with no config.
fn presets_section(page: &mut String, meta: &Meta) {
    let _ = write!(
        page,
        "\n## Presets\n\nFamily: {}. Added in gdarch {}.\n\n",
        meta.family.name(),
        meta.since
    );
    if meta.presets.is_empty() {
        page.push_str("The rule is in no preset.\n");
    } else {
        page.push_str("| Preset | Level |\n|---|---|\n");
        for &(preset, level) in meta.presets {
            let name = preset.name();
            let _ = writeln!(
                page,
                "| [`{name}`](../presets.md#{name}) | {} |",
                marked_level(Some(level))
            );
        }
    }
    let _ = writeln!(
        page,
        "\nWith no config, the rule's level is `{}`.",
        default_level(meta)
    );
}

/// The name of `level`, `off` for `None`, after its icon, which
/// `docs/src/gdarch.css` colors by its `level-*` class.
fn marked_level(level: Option<Level>) -> String {
    let icon = match level {
        Some(Level::Error) => "circle-x",
        Some(Level::Warn) => "triangle-alert",
        None => "circle-minus",
    };
    let name = level.map_or("off", Level::name);
    format!(":lucide-{icon}:{{ .level-{name} }} {name}")
}

/// One list item: the strength and the linked publisher and title, then the note and the quote.
fn source_item(source: &Source) -> String {
    let mut item = format!(
        "- {}: [{}, {}]({})",
        source.strength.name(),
        source.publisher,
        source.title,
        source.url
    );
    if let Some(note) = source.note {
        let _ = write!(item, ". {note}");
    }
    let _ = write!(item, "\n\n  > {}\n", source.quote);
    item
}

#[cfg(test)]
mod config_page;
#[cfg(test)]
mod nav;
#[cfg(test)]
mod pages;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rule_prints_the_list_a_page_or_an_unknown_rule_error() {
        let list = rule_docs(None).unwrap();
        assert!(list.starts_with("rule "), "{list}");
        // The columns widen with the longest rule ID, so compare words.
        let row = "dependency-cycle coupling recommended, strict error";
        assert!(
            list.lines()
                .any(|line| line.split_whitespace().collect::<Vec<_>>().join(" ") == row),
            "{list}"
        );
        let page = rule_docs(Some("dependency-cycle")).unwrap();
        assert!(page.starts_with("# `dependency-cycle`\n"), "{page}");
        let error = rule_docs(Some("no-such-rule")).unwrap_err();
        assert!(matches!(error, Error::UnknownRule { id } if id == "no-such-rule"));
    }
}
