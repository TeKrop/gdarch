//! The generated pages besides the rule pages, and the drift tests that
//! compare every generated page and the config schema with the committed files.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift tests read and write the committed docs"
)]

use std::collections::BTreeMap;
use std::path::Path;

use serde_json::{Value, json};

use super::*;
use crate::rules::{Family, Strength};

/// Compares `text` with the committed file at `path`, relative to the
/// crate root, or writes `text` there when `GDARCH_UPDATE_DOCS` is set.
pub(super) fn assert_generated(path: &str, text: &str) {
    let full = Path::new(env!("CARGO_MANIFEST_DIR")).join(path);
    if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(&full, text).unwrap();
    } else {
        let committed = std::fs::read_to_string(&full).unwrap_or_default();
        assert_eq!(committed, text, "run `just generate` to rewrite {path}");
    }
}

/// A page's front matter, which sets its sidebar icon, then its `#` title
/// led by the same icon. `icon` is a Lucide name, as `rocket`.
fn page_title(icon: &str, title: &str) -> String {
    format!("---\nicon: lucide/{icon}\n---\n\n# :lucide-{icon}: {title}\n")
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
    let mut page = page_title("ruler", "Rules");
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
        page_title(family.icon(), family.title()),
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
    let mut page = page_title("package", "Presets");
    page.push_str("\n`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. A rule no preset holds is off until `[rules]` turns it on.\n\n## `recommended`\n\nThe rules with a verified source and few false positives.\n\n## `strict`\n\nThe rules of `recommended`, plus the rules with loose sources or thresholds nobody published, at `warn`.\n\n## Rules by preset\n\n| Rule | What it flags |");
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

/// Every source, as one section per publisher with one subsection per
/// title, each with the rules that cite it.
fn sources_page(builtins: &[Registered]) -> String {
    let mut cited: BTreeMap<(&str, &str), (&Source, Vec<Citer<'_>>)> = BTreeMap::new();
    for builtin in builtins {
        for source in builtin.meta.sources {
            let key = (source.publisher, source.title);
            let entry = cited.entry(key).or_insert((source, Vec::new()));
            entry.1.push((builtin.meta.id, source.strength));
        }
    }
    let mut page = page_title("library", "Sources");
    page.push_str("\nEvery published reference a built-in rule rests on, by publisher, with the rules that cite it.\n");
    let mut last_publisher = "";
    for ((publisher, title), (source, mut citers)) in cited {
        if publisher != last_publisher {
            let _ = write!(page, "\n## {publisher}\n");
            last_publisher = publisher;
        }
        // A rule quoting one source twice pushed its id twice in a row.
        citers.dedup();
        let _ = write!(
            page,
            "\n### {title}\n\n<{}>\n\n> {}\n\n{}\n",
            source.url,
            source.quote,
            citations(&citers)
        );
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

/// The config schema with one `[rules]` property per built-in. Other IDs
/// still match `additionalProperties`, for project rules.
fn config_schema(builtins: &[Registered]) -> Value {
    let mut schema = serde_json::to_value(crate::config::schema()).unwrap();
    let mut properties = serde_json::Map::new();
    for builtin in builtins {
        let mut settings = serde_json::to_value((builtin.settings_schema)()).unwrap();
        check_fields(builtin, &settings);
        if let Some(Value::Object(defs)) = settings.get_mut("$defs").map(Value::take) {
            schema["$defs"].as_object_mut().unwrap().extend(defs);
        }
        properties.insert(
            builtin.meta.id.to_string(),
            rule_entry_schema(builtin, &settings),
        );
    }
    schema["properties"]["rules"]["properties"] = Value::Object(properties);
    schema
}

/// Panics unless each setting's `fields` name the fields of its tables in
/// `settings`, the schema of the rule's struct, and give a default to exactly
/// the optional ones.
fn check_fields(builtin: &Registered, settings: &Value) {
    let tabled = builtin
        .meta
        .settings
        .iter()
        .filter(|setting| !setting.fields.is_empty());
    for setting in tabled {
        let reference = string_in(&settings["properties"][setting.name]["items"]["$ref"]);
        let table = &settings["$defs"][reference.trim_start_matches("#/$defs/")];
        let mut fields: Vec<(&str, bool)> = setting
            .fields
            .iter()
            .map(|field| (field.name, field.default.is_none()))
            .collect();
        fields.sort_unstable();
        assert_eq!(
            fields,
            table_fields(table),
            "{}: the fields of `{}` must name every field of its tables, with no default when required",
            builtin.meta.id,
            setting.name
        );
    }
}

/// Each property of the object schema `table`, in name order, with whether it is required.
fn table_fields(table: &Value) -> Vec<(&str, bool)> {
    let required = table["required"].as_array().cloned().unwrap_or_default();
    let Some(properties) = table["properties"].as_object() else {
        return Vec::new();
    };
    let names = properties.keys().map(String::as_str);
    names
        .map(|name| (name, required.contains(&Value::from(name))))
        .collect()
}

/// A built-in's `[rules]` entry: a level, or a table of `level` and the
/// settings in `settings`, the schema of the rule's struct.
fn rule_entry_schema(builtin: &Registered, settings: &Value) -> Value {
    let mut properties = settings["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let mut names: Vec<&str> = builtin
        .meta
        .settings
        .iter()
        .map(|setting| setting.name)
        .collect();
    names.sort_unstable();
    let fields: Vec<&str> = properties.keys().map(String::as_str).collect();
    assert_eq!(
        fields, names,
        "{}: META.settings must name every field",
        builtin.meta.id
    );
    // shortcut: no `exclude` yet, so editors flag one until per-rule exclude (#65) adds it here.
    properties.insert("level".to_string(), json!({ "$ref": "#/$defs/RuleLevel" }));
    let summary = prose(builtin.docs)
        .split("\n\n")
        .next()
        .unwrap_or_default()
        .replace('\n', " ");
    json!({
        "description": summary.trim(),
        "anyOf": [
            { "$ref": "#/$defs/RuleLevel" },
            { "type": "object", "properties": properties, "additionalProperties": false },
        ],
    })
}

/// Short examples of each top-level key, as TOML, in the order the page shows them.
const EXAMPLES: &[(&str, &str)] = &[
    (
        "exclude",
        "exclude = [\"addons/**\", \"tests/**/*_test.gd\"]\n",
    ),
    (
        "extension_classes",
        "extension_classes = [\"Steam\", \"FMODStudio\"]\n",
    ),
    (
        "forbid",
        "[[forbid]]\nid = \"print-through-log\"\nmessage = \"Every print() in app/ goes through Log.\"\npaths = [\"app/\"]\nexclude = [\"log.gd\"]\npattern = '\\bprint(_rich)?\\('\nmatch = ['print_rich(\"[b]hi[/b]\")']\nno_match = ['blueprint()', 'Log.info(\"hi\")  # print(x)']\n",
    ),
    ("preset", "preset = \"strict\"\n"),
    (
        "presets",
        "preset = \"mine\"\n\n[presets.mine]\nextends = \"strict\"\ndependency-cycle = \"warn\"\n",
    ),
    ("rules", "[rules]\ndependency-cycle = \"warn\"\n"),
    ("rules", "[rules.dependency-cycle]\nlevel = \"warn\"\n"),
];

/// The configuration reference: a file with every default, then each
/// top-level key with its examples, then each type, from the doc comments
/// `schema` carries.
fn config_page(schema: &Value) -> String {
    let properties = schema["properties"].as_object().unwrap();
    let mut page = format!(
        "{}\ngdarch reads `gdarch.toml` next to `project.godot`, and `--config` names another file. `gdarch init` writes a starter file whose first line links to this page. `schema/config-v1.json` describes the same keys for editors.\n\nThis file holds every default, so gdarch runs the same with it as with no file:\n\n```toml\n{}```\n",
        page_title("settings", "Configuration"),
        default_file(properties)
    );
    for (key, property) in properties {
        let _ = write!(
            page,
            "\n## `{key}`\n\n{}\n",
            string_in(&property["description"])
        );
        if let Some(default) = property.get("default") {
            let _ = write!(page, "\nDefault: `{default}`.\n");
        }
        examples_section(&mut page, key);
        if let Some(Value::Object(rules)) = property.get("properties") {
            let ids: Vec<String> = rules
                .keys()
                .map(|id| format!("[`{id}`](rules/{id}.md)"))
                .collect();
            let _ = write!(page, "\nBuilt-in rule IDs: {}.\n", ids.join(", "));
        }
        if key == "forbid" {
            page.push_str("\n[Project rules](project-rules.md) explains how to write one and lists its fields.\n");
        }
    }
    types_section(&mut page, schema["$defs"].as_object().unwrap());
    page
}

/// The `Types` section: each type in `definitions` with its doc comment and
/// its values when it is an enum.
fn types_section(page: &mut String, definitions: &serde_json::Map<String, Value>) {
    page.push_str("\n## Types\n");
    for (name, definition) in definitions {
        let _ = write!(
            page,
            "\n### `{name}`\n\n{}\n",
            string_in(&definition["description"])
        );
        if let Some(Value::Array(values)) = definition.get("enum") {
            let values: Vec<String> = values
                .iter()
                .map(|value| format!("`{}`", string_in(value)))
                .collect();
            let _ = write!(page, "\nValues: {}.\n", values.join(", "));
        }
    }
}

/// The TOML file that sets each top-level key in `properties` to its default.
fn default_file(properties: &serde_json::Map<String, Value>) -> String {
    let defaults: serde_json::Map<String, Value> = properties
        .iter()
        .filter_map(|(key, property)| Some((key.clone(), property.get("default")?.clone())))
        .collect();
    toml::to_string(&defaults).unwrap()
}

/// The TOML blocks of `key`'s examples in [`EXAMPLES`].
fn examples_section(page: &mut String, key: &str) {
    let examples: Vec<&str> = EXAMPLES
        .iter()
        .filter(|(example_key, _)| *example_key == key)
        .map(|(_, example)| *example)
        .collect();
    assert!(!examples.is_empty(), "EXAMPLES must show `{key}`");
    for example in examples {
        let _ = write!(page, "\n```toml\n{example}```\n");
    }
}

/// The string in `value`, or nothing when it holds none.
fn string_in(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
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
            .map(|builtin| (format!("{}.md", builtin.meta.id), rule_page(builtin))),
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
    assert_generated("schema/config-v1.json", &text);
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
        let (_, warnings) = crate::rules::registry(&config, crate::script::line_views)
            .unwrap_or_else(|error| panic!("{error}\n{block}"));
        assert!(warnings.is_empty(), "{warnings:?}\n{block}");
    }
}
