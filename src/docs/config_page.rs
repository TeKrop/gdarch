//! The configuration reference page and the config schema it documents.
use std::fmt::Write;

use serde_json::{Value, json};

use super::pages::{DiataxisKind, page_title};
use super::prose;
use crate::rules::{Registered, Setting};

/// The config schema with one `[rules]` property per built-in. Other IDs
/// still match `additionalProperties`, for project rules.
pub(super) fn config_schema(builtins: &[Registered]) -> Value {
    let mut schema = serde_json::to_value(crate::config::schema()).unwrap();
    let mut properties = serde_json::Map::new();
    for builtin in builtins {
        let mut settings = serde_json::to_value((builtin.settings_schema)()).unwrap();
        check_fields(builtin, &settings);
        check_defaults(builtin, &settings);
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
        let table = table_of(settings, setting);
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

/// The schema of the tables that `setting` lists, from `settings`.
fn table_of<'s>(settings: &'s Value, setting: &Setting) -> &'s Value {
    let reference = string_in(&settings["properties"][setting.name]["items"]["$ref"]);
    &settings["$defs"][reference.trim_start_matches("#/$defs/")]
}

/// Panics unless each default that `builtin` prints, of a setting or of an
/// optional field of its tables, is the default that `settings` gives it.
fn check_defaults(builtin: &Registered, settings: &Value) {
    let id = builtin.meta.id;
    for setting in builtin.meta.settings {
        let property = &settings["properties"][setting.name];
        check_default(id, setting.name, setting.default, property);
        let optional = setting
            .fields
            .iter()
            .filter_map(|field| Some((field, field.default?)));
        for (field, printed) in optional {
            let property = &table_of(settings, setting)["properties"][field.name];
            let name = format!("{}.{}", setting.name, field.name);
            check_default(id, &name, printed, property);
        }
    }
}

/// Panics unless `printed`, read as a TOML value, is the default of `property`.
fn check_default(id: &str, name: &str, printed: &str, property: &Value) {
    let document: toml::Table = format!("value = {printed}")
        .parse()
        .unwrap_or_else(|error| panic!("{id}: the default of `{name}` is not TOML: {error}"));
    let value = serde_json::to_value(&document["value"]).unwrap();
    let schema_default = property.get("default");
    assert!(
        schema_default == Some(&value),
        "{id}: the default of `{name}` is {value} in META.settings and {} in the schema",
        schema_default.map_or("missing".to_string(), Value::to_string)
    );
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
    properties.insert("level".to_string(), json!({ "$ref": "#/$defs/RuleLevel" }));
    properties.insert(
        "exclude".to_string(),
        json!({
            "description": "Project-relative globs of files the rule reports no violation on. \
                            A violation is excluded only when every path it names matches.",
            "type": "array",
            "items": { "type": "string" },
        }),
    );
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
        "exclude = [\"prototypes\", \"tools/**/*_old.gd\"]\n",
    ),
    (
        "extension-classes",
        "extension-classes = [\"Steam\", \"FMODStudio\"]\n",
    ),
    (
        "wiring-scripts",
        "wiring-scripts = [\"main.gd\", \"boot/*.gd\"]\n",
    ),
    ("test-files", "test-files = [\"tests\"]\n"),
    (
        "forbid",
        "[[forbid]]\nid = \"timers-through-clock\"\nmessage = \"Timers in app/ come from Clock.\"\npaths = [\"app/\"]\ncall = [\"*.create_timer\"]\n",
    ),
    (
        "forbid",
        "[[forbid]]\nid = \"print-through-log\"\nmessage = \"Every print() in app/ goes through Log.\"\npaths = [\"app/\"]\nexclude = [\"log.gd\"]\ncall = [\"print\", \"print_rich\"]\n",
    ),
    (
        "require",
        "[[require]]\nid = \"process-has-off-switch\"\nmessage = \"A script with _process() also calls set_process().\"\npaths = [\"app/\"]\nwhen = { func = [\"_process\"] }\ncall = [\"set_process\"]\n",
    ),
    (
        "companion",
        "[[companion]]\nid = \"suite-per-game-script\"\nmessage = \"One suite per script in app/game/.\"\nglob = \"app/game/*.gd\"\nexclude = [\"app/game/rule.gd\"]\ncompanion = \"tests/game/test_{1}.gd\"\n",
    ),
    ("preset", "preset = \"strict\"\n"),
    (
        "presets",
        "preset = \"mine\"\n\n[presets.mine]\nextends = \"strict\"\ndependency-cycle = \"warn\"\n",
    ),
    ("rules", "[rules]\ndependency-cycle = \"warn\"\n"),
    ("rules", "[rules.dependency-cycle]\nlevel = \"warn\"\n"),
    (
        "rules",
        "[rules]\ndependency-cycle = { exclude = [\"app/magik\"] }\n",
    ),
];

/// The configuration reference: a file with the top-level defaults, then each
/// top-level key with its examples, then each type, from the doc comments
/// `schema` carries.
pub(super) fn config_page(schema: &Value) -> String {
    let properties = schema["properties"].as_object().unwrap();
    let mut page = format!(
        "{}\ngdarch reads `gdarch.toml` next to `project.godot`, and `--config` names another file. `gdarch init` writes a starter file whose first line links to this page. `schema/config-v4.json` describes the same keys for editors.\n\nThis file sets each top-level key that has a default to that default, so gdarch runs the same with it as with no file:\n\n```toml\n{}```\n\nIt leaves out the settings of each rule. The [rule pages](rules/index.md) list their defaults.\n",
        page_title("settings", DiataxisKind::Reference, "Configuration"),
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
        if key == "rules" {
            page.push_str("\nA later entry wins: the built-in default, then each preset from the root of the `extends` chain to the chosen one, then `[rules]`. For one run, [`gdarch check`](cli/check.md) `--error`, `--warn` and `--ignore` set a rule's level after all of them.\n");
        }
        if key == "forbid" || key == "require" || key == "companion" {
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
