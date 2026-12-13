//! The generated pages besides the rule pages, and the drift tests that
//! compare every generated page and the config schema with the committed files.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift tests read and write the committed docs"
)]

use std::collections::BTreeMap;
use std::path::Path;

use super::config_page::{config_page, config_schema};
use super::*;
use crate::rules::{Family, Strength};

/// Compares `text` with the committed file at `path`, relative to the
/// crate root, or writes `text` there when `GDARCH_UPDATE_DOCS` is set.
pub(super) fn assert_generated(path: &str, text: &str) {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let full = root.join(path);
    if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        write_atomically(&full, &root.join("target/generated").join(path), text);
    } else {
        let committed = std::fs::read_to_string(&full).unwrap_or_default();
        assert_eq!(committed, text, "run `just generate` to rewrite {path}");
    }
}

/// Writes `text` to `temp`, then renames it over `full`, so a test that
/// reads `full` at the same time sees the old page or the new one, never a
/// half-written one. `temp` sits under `target/`, outside `docs/src`, so the
/// tests that walk `docs/src` never see it, and on the same filesystem as the
/// crate, which a rename needs.
fn write_atomically(full: &Path, temp: &Path, text: &str) {
    std::fs::create_dir_all(temp.parent().unwrap()).unwrap();
    std::fs::write(temp, text).unwrap();
    std::fs::rename(temp, full).unwrap();
}

/// A page's Diataxis kind, the one kind tag each page but the home page,
/// the release notes and the roadmap carries.
#[derive(Clone, Copy)]
pub(super) enum DiataxisKind {
    Tutorial,
    HowTo,
    Reference,
    Explanation,
}

impl DiataxisKind {
    pub(super) const ALL: [Self; 4] = [
        Self::Tutorial,
        Self::HowTo,
        Self::Reference,
        Self::Explanation,
    ];

    /// The tag, as the front matter and search show it.
    pub(super) const fn tag(self) -> &'static str {
        match self {
            Self::Tutorial => "Tutorial",
            Self::HowTo => "How-to guide",
            Self::Reference => "Reference",
            Self::Explanation => "Explanation",
        }
    }
}

/// Every tag a page may carry: the kinds, the family titles and the preset
/// names. `tags_allowed` in `docs/zensical.toml` lists them.
pub(super) fn allowed_tags() -> Vec<&'static str> {
    let kinds = DiataxisKind::ALL.map(DiataxisKind::tag);
    let families = Family::ALL.map(Family::title);
    let presets = Preset::ALL.map(Preset::name);
    [kinds.as_slice(), &families, &presets].concat()
}

/// A page's front matter, which sets its sidebar icon and its kind tag, then
/// its `#` title led by the same icon. `icon` is a Lucide name, as `rocket`.
pub(super) fn page_title(icon: &str, kind: DiataxisKind, title: &str) -> String {
    format!(
        "---\nicon: lucide/{icon}\ntags:\n  - {}\n---\n\n# :lucide-{icon}: {title}\n",
        kind.tag()
    )
}

/// A rule page's front matter, which `gdarch rule <id>` leaves out: the
/// `Reference` kind tag, the rule's family and each preset that holds it.
fn rule_front_matter(meta: &Meta) -> String {
    let mut front = format!(
        "---\ntags:\n  - {}\n  - {}\n",
        DiataxisKind::Reference.tag(),
        meta.family.title()
    );
    for (preset, _) in meta.presets {
        let _ = writeln!(front, "  - {}", preset.name());
    }
    front.push_str("---\n\n");
    front
}

/// The built-ins of `family`, in registry order.
pub(super) fn in_family(
    builtins: &[Registered],
    family: Family,
) -> impl Iterator<Item = &Registered> {
    builtins
        .iter()
        .filter(move |builtin| builtin.meta.family == family)
}

/// The rules index: one section per family, each linking its family page,
/// then one linking the project rules guide.
fn rules_index(builtins: &[Registered]) -> String {
    let mut page = page_title("ruler", DiataxisKind::Reference, "Rules");
    page.push_str("\nEvery built-in rule by family, then project rules. Each family's table gives what a rule flags, the presets it's in and its level with no config. `gdarch rule` lists the same rules in a terminal, and `gdarch rule <id>` prints a rule's page.\n");
    for family in Family::ALL {
        let _ = write!(
            page,
            "\n## [:lucide-{}: {}]({}/index.md)\n\n{}",
            family.icon(),
            family.title(),
            family.slug(),
            family_section(builtins, family, "")
        );
    }
    page.push_str("\n## [:lucide-pencil-ruler: Project rules](../project-rules.md)\n\nRules you write in `gdarch.toml` for your project's own conventions, when no built-in rule checks them.\n");
    page
}

/// A family's page, `rules/<family>/index.md`: its title, then its section.
/// Its name makes it the index page of the family's nav section.
fn family_page(builtins: &[Registered], family: Family) -> String {
    format!(
        "{}\n{}",
        page_title(family.icon(), DiataxisKind::Reference, family.title()),
        family_section(builtins, family, "../")
    )
}

/// A family's description and the table of its rules, under the heading of
/// its page or of its section on the rules index. `to_rules` leads from the
/// page to the folder of the rule pages.
fn family_section(builtins: &[Registered], family: Family, to_rules: &str) -> String {
    format!(
        "{}\n\n{}",
        family.summary(),
        family_table(builtins, family, to_rules)
    )
}

/// The table of `family`'s rules, with what each flags, its presets and its
/// level with no config. `to_rules` leads to the folder of the rule pages.
fn family_table(builtins: &[Registered], family: Family, to_rules: &str) -> String {
    let mut table =
        "| Rule | What it flags | Presets | Default level |\n|---|---|---|---|\n".to_string();
    for builtin in in_family(builtins, family) {
        let meta = &builtin.meta;
        let presets: Vec<String> = meta
            .presets
            .iter()
            .map(|&(preset, level)| format!("`{}` {}", preset.name(), marked_level(Some(level))))
            .collect();
        let _ = writeln!(
            table,
            "| [`{id}`]({to_rules}{id}.md) | {} | {} | {} |",
            meta.summary,
            or_none(presets.join(", ")),
            marked_level(meta.level_in(Preset::Recommended)),
            id = meta.id,
        );
    }
    table
}

/// A section per preset, whose heading the rule pages link to, then one
/// table of every rule a preset holds, with its level in each preset.
fn presets_page(builtins: &[Registered]) -> String {
    let mut page = page_title("package", DiataxisKind::Reference, "Presets");
    page.push_str("\n`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. A rule no preset holds is off until `[rules]` turns it on.\n\n## `recommended`\n\nThe rules with a verified source and few false positives.\n\n## `strict`\n\nThe rules of `recommended`, plus the rules with loose sources, thresholds nobody published, or too many false positives on real projects for an `error`, at `warn`.\n\n## Rules by preset\n\n| Rule | What it flags |");
    for preset in Preset::ALL {
        let _ = write!(page, " `{}` |", preset.name());
    }
    page.push_str("\n|---|---|");
    page.push_str(&"---|".repeat(Preset::ALL.len()));
    page.push('\n');
    let in_a_preset = builtins
        .iter()
        .filter(|builtin| !builtin.meta.presets.is_empty());
    for builtin in in_a_preset {
        let id = builtin.meta.id;
        let _ = write!(
            page,
            "| [`{id}`](rules/{id}.md) | {} |",
            builtin.meta.summary
        );
        for preset in Preset::ALL {
            let _ = write!(page, " {} |", marked_level(builtin.meta.level_in(preset)));
        }
        page.push('\n');
    }
    page
}

/// A rule that cites a source, and how strongly the source backs it.
type Citer<'r> = (&'r str, Strength);

/// One source's URL, each distinct quote the rules take from it and the rules that cite it.
#[derive(Default)]
struct Cited<'r> {
    url: &'r str,
    quotes: Vec<&'r str>,
    citers: Vec<Citer<'r>>,
}

/// Every source, as one section per publisher with one subsection per
/// title, each with the rules that cite it.
fn sources_page(builtins: &[Registered]) -> String {
    let mut cited: BTreeMap<(&str, &str), Cited<'_>> = BTreeMap::new();
    for builtin in builtins {
        for source in builtin.meta.sources {
            let key = (source.publisher, source.title);
            let entry = cited.entry(key).or_default();
            entry.url = source.url;
            entry.quotes.push(source.quote);
            entry.citers.push((builtin.meta.id, source.strength));
        }
    }
    let mut page = page_title("library", DiataxisKind::Reference, "Sources");
    page.push_str("\nEvery published reference a built-in rule rests on, by publisher, with the rules that cite it.\n");
    let mut last_publisher = "";
    for ((publisher, title), mut source) in cited {
        if publisher != last_publisher {
            let _ = write!(page, "\n## {publisher}\n");
            last_publisher = publisher;
        }
        // A rule quoting one source twice pushed its id twice in a row.
        source.citers.dedup();
        // Rules sharing a quote show it once; the quotes list in sorted order.
        source.quotes.sort_unstable();
        source.quotes.dedup();
        let _ = write!(page, "\n### {title}\n\n<{}>\n", source.url);
        for quote in source.quotes {
            let _ = write!(page, "\n> {quote}\n");
        }
        let _ = write!(page, "\n{}\n", citations(&source.citers));
    }
    page
}

/// The rules that cite one source, each linked. One strength leads when
/// they all give the same, else each rule gets its own.
fn citations(citers: &[Citer<'_>]) -> String {
    let link = |id: &str| format!("[`{id}`](rules/{id}.md)");
    let first = citers[0].1;
    if citers.iter().all(|&(_, strength)| strength == first) {
        let rules: Vec<String> = citers.iter().map(|&(id, _)| link(id)).collect();
        return format!("{}. Cited by {}.", first.name(), rules.join(", "));
    }
    let rules: Vec<String> = citers
        .iter()
        .map(|&(id, strength)| format!("{} ({})", link(id), strength.name().to_lowercase()))
        .collect();
    format!("Cited by {}.", rules.join(", "))
}

/// The sentence between the `godot-versions` markers of Getting started.
const VERSIONS_MARKERS: (&str, &str) = ("<!-- godot-versions -->\n", "<!-- /godot-versions -->");

/// What goes after `GDARCH_VERSION: ` in the workflow of Getting started.
const PINNED_RELEASE: &str = "GDARCH_VERSION: ";

/// `page` with the Godot versions that gdarch supports between its
/// `godot-versions` markers.
fn with_godot_versions(page: &str) -> String {
    let (open, close) = VERSIONS_MARKERS;
    let opened = page
        .find(open)
        .expect("the page has a godot-versions marker");
    let start = opened + open.len();
    let closed = page[start..].find(close);
    let end = start + closed.expect("the page closes the marker");
    let line = format!(
        "gdarch checks projects made with Godot {}.\n",
        crate::GodotVersion::supported()
    );
    format!("{}{line}{}", &page[..start], &page[end..])
}

/// `page` with this crate's version as the release its workflow installs, so
/// the release PR that bumps the version fails until `just generate` runs.
fn with_pinned_release(page: &str) -> String {
    let pinned = page
        .find(PINNED_RELEASE)
        .expect("the page pins a gdarch release");
    let start = pinned + PINNED_RELEASE.len();
    let end = start + page[start..].find('\n').expect("the version ends its line");
    let version = env!("CARGO_PKG_VERSION");
    format!("{}{version}{}", &page[..start], &page[end..])
}

// One test writes both, so two tests never race to rewrite the page.
#[test]
fn getting_started_names_the_versions() {
    let path = "docs/src/getting-started.md";
    let page = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    assert_generated(path, &with_pinned_release(&with_godot_versions(&page)));
}

#[test]
fn the_committed_rule_pages_match_the_rules() {
    let builtins = builtins();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src/rules");
    let mut pages = vec![("index.md".to_string(), rules_index(&builtins))];
    pages.extend(Family::ALL.map(|family| {
        (
            format!("{}/index.md", family.slug()),
            family_page(&builtins, family),
        )
    }));
    pages.extend(
        builtins
            .iter()
            .map(|builtin| (format!("{}.md", builtin.meta.id), site_rule_page(builtin))),
    );
    for (name, page) in &pages {
        assert_generated(&format!("docs/src/rules/{name}"), page);
    }
    // A page no rule renders anymore is stale.
    for name in files_under(&dir) {
        if pages.iter().any(|(page, _)| *page == name) {
            continue;
        }
        if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
            std::fs::remove_file(dir.join(&name)).unwrap();
        } else {
            panic!("docs/src/rules/{name} is no rule's or family's page, run `just generate`");
        }
    }
}

/// A rule page as the site holds it, with its front matter.
fn site_rule_page(builtin: &Registered) -> String {
    format!("{}{}", rule_front_matter(&builtin.meta), rule_page(builtin))
}

/// The path of each file in `dir` and its subfolders, relative to `dir`, with `/` between folders.
fn files_under(dir: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type().unwrap().is_dir() {
            let nested = files_under(&entry.path());
            files.extend(nested.into_iter().map(|file| format!("{name}/{file}")));
        } else {
            files.push(name);
        }
    }
    files
}

/// The pages that carry no kind tag: the home page, and the release notes and
/// roadmap that `just site-pages` copies from the repo root.
const UNTAGGED: [&str; 3] = ["index.md", "release-notes.md", "roadmap.md"];

/// The path of each Markdown page in `dir` and its subfolders, relative to `dir`.
fn md_pages(dir: &Path) -> Vec<String> {
    let mut pages = files_under(dir);
    pages.retain(|name| Path::new(name).extension().is_some_and(|ext| ext == "md"));
    pages
}

/// Splits `page` into its front matter and the body after it, or `None` when
/// `page` doesn't start with a `---` front matter block.
pub(super) fn split_front_matter(page: &str) -> Option<(&str, &str)> {
    page.strip_prefix("---\n")?.split_once("\n---\n")
}

/// The tags in the front matter of `page`.
fn front_matter_tags(page: &str) -> Vec<&str> {
    let front = split_front_matter(page).map_or("", |(front, _)| front);
    front
        .lines()
        .skip_while(|line| *line != "tags:")
        .skip(1)
        .map_while(|line| line.strip_prefix("  - "))
        .collect()
}

#[test]
fn each_page_has_one_kind_tag_and_only_allowed_tags() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src");
    let allowed = allowed_tags();
    let pages = md_pages(&dir);
    for name in pages {
        let page = std::fs::read_to_string(dir.join(&name)).unwrap();
        let tags = front_matter_tags(&page);
        let kinds = DiataxisKind::ALL
            .iter()
            .filter(|kind| tags.contains(&kind.tag()));
        let tagged = !UNTAGGED.contains(&name.as_str());
        assert_eq!(
            kinds.count(),
            usize::from(tagged),
            "docs/src/{name} has tags {tags:?}"
        );
        let stray = tags.iter().find(|tag| !allowed.contains(tag));
        assert_eq!(stray, None, "docs/src/{name} has the stray tag {stray:?}");
    }
}

/// Whether a diagram `line` is `accDescr:` followed by some text.
fn has_alt_text(line: &str) -> bool {
    line.trim_start()
        .strip_prefix("accDescr:")
        .is_some_and(|text| !text.trim().is_empty())
}

#[test]
fn each_mermaid_diagram_has_alt_text() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src");
    let pages = md_pages(&dir);
    for name in pages {
        let page = std::fs::read_to_string(dir.join(&name)).unwrap();
        for diagram in page.split("```mermaid\n").skip(1) {
            let diagram = diagram
                .split_once("```")
                .map_or(diagram, |(diagram, _)| diagram);
            // The docs-style skill puts `accDescr:` right after the diagram type line.
            let described = diagram.lines().nth(1).is_some_and(has_alt_text);
            assert!(
                described,
                "a diagram in docs/src/{name} has no `accDescr:` second line with text\n{diagram}"
            );
        }
    }
}

#[test]
fn the_committed_site_pages_match_the_code() {
    let builtins = builtins();
    assert_generated("docs/src/presets.md", &presets_page(&builtins));
    assert_generated("docs/src/sources.md", &sources_page(&builtins));
}

#[test]
fn the_committed_config_schema_and_reference_match_the_config_types() {
    let schema = config_schema(&builtins());
    // Back in a `Schema`, the keywords print in schemars' order again.
    let ordered = schemars::Schema::try_from(schema.clone()).unwrap();
    let text = format!("{}\n", serde_json::to_string_pretty(&ordered).unwrap());
    assert_generated("schema/config-v2.json", &text);
    assert_generated("docs/src/config.md", &config_page(&schema));
}

#[test]
fn the_starter_config_links_to_the_generated_config_page() {
    let url = "https://tekrop.github.io/gdarch/config.html";
    assert!(
        crate::config::STARTER.contains(url),
        "docs/src/config.md becomes {url}"
    );
}

#[test]
fn each_toml_block_on_the_config_page_is_a_valid_config() {
    let page = config_page(&config_schema(&builtins()));
    // The full default file, then at least one example per top-level key.
    assert!(toml_blocks(&page).len() > 5, "{page}");
    assert_valid_configs(&page);
}

#[test]
fn each_toml_block_on_a_rule_page_is_a_valid_config() {
    for builtin in builtins() {
        assert_valid_configs(&rule_page(&builtin));
    }
}

#[test]
fn each_toml_block_on_the_project_rules_guide_is_a_valid_config() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src/project-rules.md");
    assert_valid_configs(&std::fs::read_to_string(path).unwrap());
}

/// The text of each `toml` block in `page`.
fn toml_blocks(page: &str) -> Vec<&str> {
    let blocks = page.split("```toml\n").skip(1);
    blocks
        .filter_map(|rest| rest.split_once("```"))
        .map(|(block, _)| block)
        .collect()
}

/// Asserts that each `toml` block in `page` loads as a config and builds its
/// rules with no warning.
fn assert_valid_configs(page: &str) {
    for block in toml_blocks(page) {
        let config =
            crate::config::from_text(block).unwrap_or_else(|error| panic!("{error}\n{block}"));
        let warnings = crate::rules::registry(&config)
            .unwrap_or_else(|error| panic!("{error}\n{block}"))
            .warnings;
        assert!(warnings.is_empty(), "{warnings:?}\n{block}");
    }
}
