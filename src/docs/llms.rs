//! `llms.txt` and `llms-full.txt` at the site root, built from the nav, and
//! the drift test that keeps them in step with the pages.

use std::fmt::Write;
use std::path::Path;

use super::nav::nav;
use super::pages::{assert_generated, split_front_matter};
use crate::rules::{Registered, builtins};

/// The root of the docs site, which every link in the two files starts with.
const SITE: &str = "https://tekrop.github.io/gdarch/";

/// The start of both files: the site's name, what gdarch does, and where an agent starts.
fn header() -> String {
    format!(
        concat!(
            "# gdarch\n\n",
            "> gdarch checks the architecture of a project made with Godot {versions}. It reads the project's ",
            "`.gd`, `.tscn` and `.tres` files and `project.godot`, builds the graph of which files ",
            "depend on which, and flags the structure that published Godot advice warns against. ",
            "It never runs the game.\n\n",
            "Run `gdarch check --format json` for the violations and `gdarch rule <id>` for how to ",
            "fix one. [AI agents]({agents}) says how to act on the output. ",
            "[llms-full.txt]({site}llms-full.txt) holds every page listed here outside `Optional`, ",
            "in one file.\n",
        ),
        agents = url("agents.md"),
        site = SITE,
        versions = crate::GodotVersion::supported(),
    )
}

/// A nav entry: the path of a page under `docs/src`, or a list of entries.
enum Entry<'nav> {
    Page(&'nav str),
    List(&'nav [toml::Value]),
}

/// The nav entry `value`, which `docs/zensical.toml` writes as a path or a list.
fn entry(value: &toml::Value) -> Entry<'_> {
    match value {
        toml::Value::String(path) => Entry::Page(path),
        toml::Value::Array(entries) => Entry::List(entries),
        other => panic!("a nav entry that is no page or list: {other}"),
    }
}

/// A page in the nav: its title there, and its path under `docs/src`.
struct Page<'nav> {
    title: &'nav str,
    path: &'nav str,
}

/// A nav tab with child pages, which becomes a `##` section of `llms.txt`.
struct Section<'nav> {
    title: &'nav str,
    pages: Vec<Page<'nav>>,
}

/// The nav split for `llms.txt`: the tabs with child pages, then the
/// tabs that are one page, such as the roadmap, which go under `Optional`.
struct Site<'nav> {
    sections: Vec<Section<'nav>>,
    optional: Section<'nav>,
}

impl<'nav> Site<'nav> {
    /// The site of the `nav` array in `docs/zensical.toml`, each entry a table
    /// from a tab's title to its page or its list of entries.
    fn from_nav(nav: &'nav toml::Value) -> Self {
        let mut site = Site {
            sections: Vec::new(),
            optional: Section {
                title: "Optional",
                pages: Vec::new(),
            },
        };
        for (title, value) in nav
            .as_array()
            .expect("the nav is a list")
            .iter()
            .flat_map(titled)
        {
            site.push_tab(title, value);
        }
        site
    }

    /// Adds the nav tab `title`: a page goes under `Optional`, and a list of
    /// entries becomes a section of its pages.
    fn push_tab(&mut self, title: &'nav str, value: &'nav toml::Value) {
        match entry(value) {
            Entry::Page(path) => self.optional.pages.push(Page { title, path }),
            Entry::List(entries) => {
                let mut pages = Vec::new();
                push_pages(title, entries, &mut pages);
                self.sections.push(Section { title, pages });
            }
        }
    }

    /// The `llms.txt` index: the header, then a link per page under its tab,
    /// each rule page followed by what the rule flags.
    fn llms_txt(&self, builtins: &[Registered]) -> String {
        let mut text = header();
        for section in self.sections.iter().chain([&self.optional]) {
            let links: Vec<String> = section
                .pages
                .iter()
                .map(|page| link(page, builtins))
                .collect();
            let _ = write!(text, "\n## {}\n\n{}\n", section.title, links.join("\n"));
        }
        text
    }

    /// The `llms-full.txt` document: the header, then each page outside
    /// `Optional` as plain Markdown after its URL. `read` returns a page's
    /// source from its path under `docs/src`.
    fn llms_full(&self, read: impl Fn(&str) -> String) -> String {
        let mut text = header();
        for page in self.sections.iter().flat_map(|section| &section.pages) {
            let _ = write!(
                text,
                "\nSource: {}\n\n{}",
                url(page.path),
                plain(&read(page.path), page.path)
            );
        }
        text
    }
}

/// The title and entry of each table in a nav list. A bare path yields nothing.
fn titled(entry: &toml::Value) -> impl Iterator<Item = (&str, &toml::Value)> {
    entry
        .as_table()
        .into_iter()
        .flatten()
        .map(|(title, value)| (title.as_str(), value))
}

/// Pushes each page of the nav list `entries` onto `pages`, in nav order. A
/// bare path is the index page of `section`, so it takes the section's title.
fn push_pages<'nav>(section: &'nav str, entries: &'nav [toml::Value], pages: &mut Vec<Page<'nav>>) {
    for item in entries {
        if let toml::Value::String(path) = item {
            pages.push(Page {
                title: section,
                path,
            });
        }
        for (title, value) in titled(item) {
            match entry(value) {
                Entry::Page(path) => pages.push(Page { title, path }),
                Entry::List(entries) => push_pages(title, entries, pages),
            }
        }
    }
}

/// The URL of the page at `path` under `docs/src`. The site keeps `.html`
/// URLs, as `use_directory_urls = false` sets.
fn url(path: &str) -> String {
    path.strip_suffix(".md").map_or_else(
        || format!("{SITE}{path}"),
        |stem| format!("{SITE}{stem}.html"),
    )
}

/// The list item of `page` in `llms.txt`: its title linked to its URL, then its note.
fn link(page: &Page<'_>, builtins: &[Registered]) -> String {
    format!(
        "- [{}]({}){}",
        page.title,
        url(page.path),
        note(page.path, builtins)
    )
}

/// `: ` and what the rule flags when `path` is a built-in's page, or nothing.
fn note(path: &str, builtins: &[Registered]) -> String {
    let id = path
        .strip_prefix("rules/")
        .and_then(|page| page.strip_suffix(".md"));
    builtins
        .iter()
        .find(|builtin| Some(builtin.meta.id) == id)
        .map_or_else(String::new, |builtin| format!(": {}", builtin.meta.summary))
}

/// `page`, the source of the page at `path` under `docs/src`, without its
/// front matter. Outside fenced code blocks it also drops the Lucide icons
/// with their classes and the `<div>` lines that wrap a terminal sample, which
/// only the site renders, and points links at the site, so they still work
/// once the pages are joined. Code blocks stay verbatim.
fn plain(page: &str, path: &str) -> String {
    let body = split_front_matter(page).map_or(page, |(_, body)| body.trim_start());
    let mut plain = String::new();
    let mut in_code = false;
    for line in body.lines() {
        in_code ^= line.trim_start().starts_with("```");
        if in_code {
            plain.push_str(line);
        } else if line.starts_with("<div") || line == "</div>" {
            continue;
        } else {
            plain.push_str(&with_site_links(&without_icons(line), path));
        }
        plain.push('\n');
    }
    plain
}

/// `line`, from the page at `page` under `docs/src`, with the target of each
/// Markdown link made a site URL, as [`site_link`] does.
fn with_site_links(line: &str, page: &str) -> String {
    let mut rest = line;
    let mut kept = String::new();
    while let Some((before, after)) = rest.split_once("](") {
        let Some((target, tail)) = after.split_once(')') else {
            break;
        };
        let _ = write!(kept, "{before}]({})", site_link(target, page));
        rest = tail;
    }
    kept.push_str(rest);
    kept
}

/// The site URL of the link `target` on the page at `page` under `docs/src`,
/// with its `#fragment`. A URL with a scheme stays as it is.
fn site_link(target: &str, page: &str) -> String {
    if ["http://", "https://", "mailto:"]
        .iter()
        .any(|scheme| target.starts_with(scheme))
    {
        return target.to_string();
    }
    let (path, fragment) = target.split_at(target.find('#').unwrap_or(target.len()));
    // A bare `#fragment` points into the page itself.
    let resolved = if path.is_empty() {
        page.to_string()
    } else {
        resolve(path, page)
    };
    format!("{}{fragment}", url(&resolved))
}

/// The path under `docs/src` of the relative path `path` on the page at `page`.
fn resolve(path: &str, page: &str) -> String {
    let mut parts: Vec<&str> = page.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            ".." => {
                parts.pop();
            }
            "." | "" => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// `line` without each `:lucide-<name>:`, the `{ .class }` after it and one space.
fn without_icons(line: &str) -> String {
    let mut rest = line;
    let mut kept = String::new();
    while let Some((before, after)) = rest.split_once(":lucide-") {
        kept.push_str(before);
        let after_name = after.split_once(':').map_or("", |(_, tail)| tail);
        let after_class = after_name
            .strip_prefix('{')
            .and_then(|class| class.split_once('}'))
            .map_or(after_name, |(_, tail)| tail);
        rest = after_class.strip_prefix(' ').unwrap_or(after_class);
    }
    kept.push_str(rest);
    kept
}

#[test]
fn plain_drops_the_front_matter_icons_and_terminal_wrappers() {
    let page = concat!(
        "---\nicon: lucide/rocket\n---\n\n",
        "# :lucide-rocket: Getting started\n\n",
        "<div class=\"termy\" markdown>\n\n```console\n$ gdarch check\n```\n\n</div>\n\n",
        "| `recommended` :lucide-circle-x:{ .level-error } error |\n",
        "### :lucide-circle-check:{ .fix-after } After\n",
        "```markdown\n### :lucide-circle-x:{ .fix-before } Before\n",
        "<div class=\"termy\" markdown>\n```\n",
    );
    assert_eq!(
        plain(page, "getting-started.md"),
        concat!(
            "# Getting started\n\n\n```console\n$ gdarch check\n```\n\n\n",
            "| `recommended` error |\n",
            "### After\n",
            "```markdown\n### :lucide-circle-x:{ .fix-before } Before\n",
            "<div class=\"termy\" markdown>\n```\n",
        )
    );
}

#[test]
fn site_link_resolves_a_relative_target_against_the_page() {
    let links = [
        (
            "../presets.md#strict",
            "rules/overloaded-script.md",
            "presets.html#strict",
        ),
        (
            "../overloaded-script.md",
            "rules/coupling/index.md",
            "rules/overloaded-script.html",
        ),
        (
            "output.md#exit-codes",
            "agents.md",
            "output.html#exit-codes",
        ),
        ("./config.md", "cli/check.md", "cli/config.html"),
        (
            "#examples",
            "rules/overloaded-script.md",
            "rules/overloaded-script.html#examples",
        ),
    ];
    for (target, page, path) in links {
        assert_eq!(
            site_link(target, page),
            format!("{SITE}{path}"),
            "{target} on {page}"
        );
    }
    assert_eq!(
        site_link("https://x.org/a.md", "agents.md"),
        "https://x.org/a.md"
    );
    assert_eq!(site_link("mailto:a@b.c", "agents.md"), "mailto:a@b.c");
}

#[test]
fn plain_rewrites_links_outside_code_blocks_only() {
    let page = "See [json](output.md#json).\n```markdown\n[x](y.md)\n```\n";
    assert_eq!(
        plain(page, "agents.md"),
        format!("See [json]({SITE}output.html#json).\n```markdown\n[x](y.md)\n```\n")
    );
}

#[test]
fn llms_txt_lists_each_tab_as_a_section_and_page_tabs_as_optional() {
    let nav: toml::Table = toml::from_str(concat!(
        "nav = [\n",
        "    { \"gdarch\" = \"index.md\" },\n",
        "    { \"User guide\" = [\n",
        "        { \"Getting started\" = \"getting-started.md\" },\n",
        "        { \"Command line\" = [\"cli/index.md\", { \"check\" = \"cli/check.md\" }] },\n",
        "    ] },\n",
        "    { \"Rules\" = [\"rules/index.md\", { \"overloaded-script\" = \"rules/overloaded-script.md\" }] },\n",
        "    { \"Roadmap\" = \"roadmap.md\" },\n",
        "]\n",
    ))
    .unwrap();
    let site = Site::from_nav(&nav["nav"]);
    let overloaded_script = builtins()
        .into_iter()
        .find(|builtin| builtin.meta.id == "overloaded-script")
        .unwrap();
    let text = site.llms_txt(&[overloaded_script]);
    let (_, list) = text.split_once("\n## ").unwrap();
    assert_eq!(
        format!("## {list}"),
        format!(
            concat!(
                "## User guide\n\n",
                "- [Getting started]({site}getting-started.html)\n",
                "- [Command line]({site}cli/index.html)\n",
                "- [check]({site}cli/check.html)\n",
                "\n## Rules\n\n",
                "- [Rules]({site}rules/index.html)\n",
                "- [overloaded-script]({site}rules/overloaded-script.html): A large script that depends on many files\n",
                "\n## Optional\n\n",
                "- [gdarch]({site}index.html)\n",
                "- [Roadmap]({site}roadmap.html)\n",
            ),
            site = SITE
        )
    );
}

#[test]
#[expect(
    clippy::disallowed_methods,
    reason = "the drift test reads the committed pages"
)]
fn the_committed_llms_files_match_the_pages() {
    let builtins = builtins();
    let nav: toml::Table = toml::from_str(&nav(&builtins)).unwrap();
    let site = Site::from_nav(&nav["nav"]);
    assert_generated("docs/src/llms.txt", &site.llms_txt(&builtins));
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src");
    // The first pass of `just generate` may run before a new page is written.
    // A missing page still fails the drift check against the committed file.
    let full = site.llms_full(|path| std::fs::read_to_string(src.join(path)).unwrap_or_default());
    assert_generated("docs/src/llms-full.txt", &full);
}
