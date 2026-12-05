//! The site's nav and allowed tags in `docs/zensical.toml`, and the tests
//! that keep them in step with the pages and `Cargo.toml`.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift tests read and write the committed docs config"
)]

use std::fmt::Write;
use std::path::{Path, PathBuf};

use super::pages::{allowed_tags, assert_generated, in_family};
use crate::rules::{Family, Registered, builtins};

/// The line before the nav in `docs/zensical.toml`, which `just generate` rewrites up to [`NAV_END`].
const NAV_START: &str = "# Start of the nav that `just generate` writes from the code.\n";

/// The line after the generated nav in `docs/zensical.toml`.
const NAV_END: &str = "# End of the generated nav.\n";

/// The line before the tags plugin table in `docs/zensical.toml`, which `just generate`
/// rewrites up to [`TAGS_END`].
const TAGS_START: &str = "# Start of the tags that `just generate` writes from the code.\n";

/// The line after the generated tags plugin table in `docs/zensical.toml`.
const TAGS_END: &str = "# End of the generated tags.\n";

/// The end of the nav: the close of the rules tab, then the internals tab with the
/// contributor guide last, the sources tab, the release notes and the roadmap.
const NAV_TAIL: &str = concat!(
    "    ] },\n",
    "    { \"Internals\" = [\n",
    "        { \"How gdarch works\" = [\n",
    "            \"how-it-works/index.md\",\n",
    "            { \"The project\" = \"how-it-works/project.md\" },\n",
    "            { \"Script facts\" = \"how-it-works/facts.md\" },\n",
    "            { \"The dependency graph\" = [\n",
    "                \"how-it-works/graph/index.md\",\n",
    "                { \"Resolution\" = \"how-it-works/graph/resolution.md\" },\n",
    "                { \"Node paths\" = \"how-it-works/graph/node-paths.md\" },\n",
    "                { \"Signal receivers and flows\" = \"how-it-works/graph/signals.md\" },\n",
    "            ] },\n",
    "            { \"The rule model\" = \"how-it-works/rules.md\" },\n",
    "            { \"Results\" = \"how-it-works/results.md\" },\n",
    "            { \"A worked example\" = \"how-it-works/example.md\" },\n",
    "            { \"Where it lives in the code\" = \"how-it-works/code.md\" },\n",
    "        ] },\n",
    "        { \"Contributor guide\" = \"contributing.md\" },\n",
    "    ] },\n",
    "    { \"Sources\" = \"sources.md\" },\n",
    "    { \"Release notes\" = \"release-notes.md\" },\n",
    "    { \"Roadmap\" = \"roadmap.md\" },\n",
    "]\n",
);

/// The site's `nav`, one top-level entry per tab: the home page, the user guide, the
/// rules, with the rule pages under their family pages and the project rules guide last,
/// the internals, the sources, the release notes and the roadmap. A page with children
/// comes first in its list, and `navigation.indexes` makes it the section's index page.
pub(super) fn nav(builtins: &[Registered]) -> String {
    let mut nav = concat!(
        "nav = [\n",
        "    { \"gdarch\" = \"index.md\" },\n",
        "    { \"User guide\" = [\n",
        "        { \"Getting started\" = \"getting-started.md\" },\n",
        "        { \"Presets\" = \"presets.md\" },\n",
        "        { \"Configuration\" = \"config.md\" },\n",
        "        { \"Suppressions and baseline\" = \"suppressions.md\" },\n",
        "        { \"Output formats and exit codes\" = \"output.md\" },\n",
        "        { \"Command line\" = [\n",
        "            \"cli/index.md\",\n",
        "            { \"check\" = \"cli/check.md\" },\n",
        "            { \"baseline\" = \"cli/baseline.md\" },\n",
        "            { \"init\" = \"cli/init.md\" },\n",
        "            { \"rule\" = \"cli/rule.md\" },\n",
        "            { \"completions\" = \"cli/completions.md\" },\n",
        "        ] },\n",
        "        { \"AI agents\" = \"agents.md\" },\n",
        "    ] },\n",
        "    { \"Rules\" = [\n",
        "        \"rules/index.md\",\n",
    )
    .to_string();
    for family in Family::ALL {
        let _ = writeln!(
            nav,
            "        {{ \"{}\" = [\n            \"rules/{}/index.md\",",
            family.title(),
            family.slug()
        );
        for builtin in in_family(builtins, family) {
            let id = builtin.meta.id;
            let _ = writeln!(nav, "            {{ \"{id}\" = \"rules/{id}.md\" }},");
        }
        nav.push_str("        ] },\n");
    }
    nav.push_str("        { \"Project rules\" = \"project-rules.md\" },\n");
    nav.push_str(NAV_TAIL);
    nav
}

/// The tags plugin table, whose `tags_allowed` makes the build fail on a
/// page tag outside [`allowed_tags`].
fn tags_table() -> String {
    let tags: Vec<String> = allowed_tags()
        .iter()
        .map(|tag| format!("\"{tag}\""))
        .collect();
    format!(
        "[project.plugins.tags]\ntags_allowed = [{}]\n",
        tags.join(", ")
    )
}

/// `config` with the lines between `start` and `end` replaced by `block`.
fn with_block(config: &str, start: &str, end: &str, block: &str) -> String {
    let (head, rest) = config
        .split_once(start)
        .unwrap_or_else(|| panic!("docs/zensical.toml has the line {start:?}"));
    let (_, tail) = rest
        .split_once(end)
        .unwrap_or_else(|| panic!("docs/zensical.toml has the line {end:?}"));
    format!("{head}{start}{block}{end}{tail}")
}

/// Writes both generated blocks in one test, since two tests writing the same
/// file under `just generate` would each overwrite the other's change.
#[test]
fn the_committed_nav_and_tags_match_the_code() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/zensical.toml");
    let config = std::fs::read_to_string(path).unwrap();
    let config = with_block(&config, NAV_START, NAV_END, &nav(&builtins()));
    let generated = with_block(&config, TAGS_START, TAGS_END, &tags_table());
    assert_generated("docs/zensical.toml", &generated);
}

#[test]
fn each_nav_path_names_a_page() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs");
    let config: toml::Table =
        toml::from_str(&std::fs::read_to_string(docs.join("zensical.toml")).unwrap()).unwrap();
    let mut paths = Vec::new();
    nav_paths(&config["project"]["nav"], &mut paths);
    // Zensical builds a missing page's entry as a link to an external URL, and passes.
    // The guide pages alone number more than 10, so fewer means the walk lost entries.
    assert!(paths.len() > 10, "{paths:?}");
    for path in paths {
        let source = page_source(&docs, path);
        assert!(
            source.is_file(),
            "docs/zensical.toml's nav names {path}, but {} is missing",
            source.display()
        );
    }
}

/// Each page that `just site-pages` copies into `docs/src` from a file at the repo root,
/// and that file. Git ignores the copies, so a fresh checkout lacks them.
const COPIED: [(&str, &str); 2] = [
    ("release-notes.md", "CHANGELOG.md"),
    ("roadmap.md", "ROADMAP.md"),
];

/// The file that the nav path `path` builds from: its page in `docs/src`, or
/// the file at the repo root that `just site-pages` copies there.
fn page_source(docs: &Path, path: &str) -> PathBuf {
    match COPIED.iter().find(|(page, _)| *page == path) {
        Some((_, root)) => docs.join("..").join(root),
        None => docs.join("src").join(path),
    }
}

/// Pushes every page path in the nav entry `entry` onto `paths`. An entry is
/// a path, a list of entries, or a table from a title to an entry.
fn nav_paths<'n>(entry: &'n toml::Value, paths: &mut Vec<&'n str>) {
    match entry {
        toml::Value::String(path) => paths.push(path),
        toml::Value::Array(entries) => {
            for entry in entries {
                nav_paths(entry, paths);
            }
        }
        toml::Value::Table(titled) => {
            for entry in titled.values() {
                nav_paths(entry, paths);
            }
        }
        other => panic!("a nav entry that is no path, list or table: {other}"),
    }
}
