//! Turns one `.tscn` or `.tres` file into owned, unresolved facts, and reads
//! `.uid` files.
use std::collections::BTreeSet;
use std::fmt;

use crate::engine::GodotVersion;
use crate::model::{
    Connection, Editable, ExtResource, FileKind, Mechanism, NodePathValue, ParseError, Reference,
    ResourcePath, SceneFacts, SceneNode, ScriptValue, SourceFile, Span, SubResource, Target,
    UidFile, is_resource_path, node_path,
};
use crate::text::{self, Property, Section, Value};

/// Facts about the scene or resource at project-relative `path`, read as
/// the Godot version `godot` reads it. Reads no engine version from
/// `format=`, and needs no `load_steps`.
pub(crate) fn extract(path: &str, bytes: &[u8], godot: GodotVersion) -> SceneFacts {
    let text = text::decode(bytes);
    let mut extractor = Extractor {
        facts: SceneFacts {
            path: path.to_string(),
            text: text.to_string(),
            ..SceneFacts::default()
        },
        uses: Vec::new(),
        sub_resource_ids: BTreeSet::new(),
        error: None,
        godot,
    };
    let parsed = text::parse(&text);
    for section in &parsed.sections {
        extractor.section(section);
    }
    // The first error in the file, a syntax error or an entry Godot rejects.
    let errors = [parsed.error, extractor.error.take()].into_iter().flatten();
    extractor.facts.parse_error = errors.min_by_key(|error| error.line);
    extractor.finish()
}

/// The uid that the `.uid` or `.import` file `file` gives, if it holds one,
/// and every complete `res://` or `uid://` path an `.import` file writes,
/// such as a model's external material in `_subresources`. Parses the file once.
pub(crate) fn uid_and_paths(file: &SourceFile) -> (Option<UidFile>, Vec<String>) {
    if file.kind != FileKind::Import {
        return (uid_file(&file.path, &file.bytes), Vec::new());
    }
    let text = text::decode(&file.bytes);
    let sections = text::parse(&text).sections;
    (import_uid(&file.path, &sections), import_paths(&sections))
}

/// Every complete `res://` or `uid://` path that the `.import` file of
/// `sections` writes.
fn import_paths(sections: &[Section<'_>]) -> Vec<String> {
    let properties = sections.iter().flat_map(|section| &section.properties);
    properties
        .flat_map(|property| import_value_paths(&property.value))
        .collect()
}

/// Every complete `res://` or `uid://` string of the `.import` value `value`,
/// but the paths of an option that a dictionary turns off, such as
/// `use_external/path` next to `"use_external/enabled": false`. Godot loads
/// an external material only while its `use_external/enabled` is true
/// (`editor/import/3d/resource_importer_scene.cpp`, 4.7-stable, line 1650;
/// 4.8-stable, lines 1638-1643 and 1687), and `save_to_file`
/// works the same way.
fn import_value_paths(value: &Value<'_>) -> Vec<String> {
    let Value::List(items) = value else {
        return value.resource_paths();
    };
    // `text` reads a dictionary as a list of keys and values.
    let off = options_off(items);
    let mut paths = Vec::new();
    let mut key: Option<&str> = None;
    for item in items {
        if !key.is_some_and(|key| is_off(key, &off)) {
            paths.extend(import_value_paths(item));
        }
        key = item.text();
    }
    paths
}

/// The options that the dictionary `items` turns off, each the part before
/// `/enabled` of a key whose value is `false`.
fn options_off<'v>(items: &'v [Value<'_>]) -> Vec<&'v str> {
    let pairs = items.windows(2);
    pairs.filter_map(option_off).collect()
}

/// The option that the key and value `pair` turns off, if it does.
fn option_off<'v>(pair: &'v [Value<'_>]) -> Option<&'v str> {
    let [Value::String(key), Value::Word("false")] = pair else {
        return None;
    };
    key.strip_suffix("/enabled")
}

/// Whether the dictionary key `key` belongs to one of the options `off`.
fn is_off(key: &str, off: &[&str]) -> bool {
    off.iter().any(|option| {
        key.strip_prefix(option)
            .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// The uid a `.uid` file gives. `None` when it holds no `uid://`.
pub(crate) fn uid_file(path: &str, bytes: &[u8]) -> Option<UidFile> {
    let uid = std::str::from_utf8(bytes).ok()?.trim();
    let path = path.strip_suffix(".uid")?;
    uid.starts_with("uid://").then(|| UidFile {
        uid: uid.to_string(),
        path: path.to_string(),
    })
}

/// The uid that the `.import` file at `path`, whose sections are
/// `sections`, gives its imported file in `[remap]`: `icon.png.import`
/// holds the uid of `icon.png`. Godot writes it there
/// (`core/io/resource_importer.cpp`, 4.7-stable, line 609; 4.8-stable, line 606). `None` when the
/// section has no `uid://`.
fn import_uid(path: &str, sections: &[Section<'_>]) -> Option<UidFile> {
    let path = path.strip_suffix(".import")?;
    let remap = sections.iter().find(|section| section.tag == "remap")?;
    let uid = remap
        .properties
        .iter()
        .find(|property| property.key == "uid")?;
    let uid = uid.value.text().filter(|uid| uid.starts_with("uid://"))?;
    Some(UidFile {
        uid: uid.to_string(),
        path: path.to_string(),
    })
}

/// The facts so far, the `ExtResource` uses that become references once
/// every entry is known, and the first entry Godot rejects.
struct Extractor {
    facts: SceneFacts,
    uses: Vec<Use>,
    /// The ids of the `[sub_resource]` entries read so far.
    sub_resource_ids: BTreeSet<String>,
    error: Option<ParseError>,
    godot: GodotVersion,
}

/// One `ExtResource("id")` in the file, before its entry is looked up.
struct Use {
    mechanism: Mechanism,
    id: String,
    span: Span,
}

impl Extractor {
    fn section(&mut self, section: &Section<'_>) {
        self.check_header(section);
        match section.tag {
            "gd_scene" | "gd_resource" => self.facts.uid = section.text("uid"),
            "ext_resource" => self.ext_resource(section),
            "sub_resource" => self.sub_resource(section),
            "node" => self.node(section),
            "resource" => self.facts.script = self.properties(section, None),
            "connection" => self.connection(section),
            "editable" => self.editable(section),
            _ => {}
        }
    }

    /// Checks the `SubResource(...)` ids in a section's header. Godot parses
    /// every header after the file's own with its resource parser, so an
    /// undeclared id fails the load, and a `[sub_resource]` header is read
    /// before its id is registered (`scene/resources/resource_format_text.cpp`,
    /// 4.7-stable, lines 287, 380, 403, 532, 630 and 646; 4.8-stable, lines
    /// 289, 381, 399, 519, 610 and 626). Godot reads the first section's
    /// header before that parser knows sub-resources and fails to load the id
    /// as a path, with `Can't load resource at path` (4.7-stable, lines 1194
    /// and 1203-1205; 4.8-stable, lines 1164 and 1173-1175). gdarch gives that
    /// header its `Unknown sub-resource id` message instead.
    fn check_header(&mut self, section: &Section<'_>) {
        for value in section.attribute_values() {
            self.check_value(value, section.span);
        }
    }

    /// Records the parse error for each `SubResource(...)` inside `value`,
    /// nested ones included, whose id no entry above declares.
    fn check_value(&mut self, value: &Value<'_>, span: Span) {
        if let Some(id) = value.call_argument("SubResource") {
            self.check_sub_resource(id, span);
            return;
        }
        let (Value::Call { args: items, .. } | Value::List(items)) = value else {
            return;
        };
        for item in items {
            self.check_value(item, span);
        }
    }

    fn ext_resource(&mut self, section: &Section<'_>) {
        // Godot rejects the whole file when an entry lacks one of them
        // (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 466-485;
        // 4.8-stable, lines 457-473).
        let missing = ["path", "type", "id"]
            .into_iter()
            .find(|&key| section.attribute(key).is_none());
        if let Some(key) = missing {
            self.report(
                section.span,
                format_args!("Missing '{key}' in external resource tag"),
            );
        }
        // gdarch still reads an entry with an id and a path.
        let (Some(id), Some(path)) = (section.text("id"), section.text("path")) else {
            return;
        };
        self.facts.ext_resources.push(ExtResource {
            id,
            uid: section.text("uid"),
            path,
            kind: section.text("type"),
            span: section.span,
        });
    }

    fn sub_resource(&mut self, section: &Section<'_>) {
        let Some(id) = section.text("id") else { return };
        // Godot registers the entry before its properties, which may use it
        // (`scene/resources/resource_format_text.cpp`, 4.7-stable, line 630;
        // 4.8-stable, line 610).
        self.sub_resource_ids.insert(id.clone());
        let script = self.properties(section, None);
        let source = section
            .properties
            .iter()
            .find(|property| property.key == "script/source")
            .and_then(|property| property.value.text())
            .map(str::to_string);
        self.facts.sub_resources.push(SubResource {
            id,
            kind: section.text("type"),
            line: section.span.line,
            script,
            source,
        });
    }

    /// The `name` of a `[node]`. A node without one is skipped, and at a
    /// version where Godot rejects the scene for it, the scene's parse error.
    fn node_name(&mut self, section: &Section<'_>) -> Option<String> {
        let name = section.text("name");
        if name.is_none() && self.godot.node_needs_name() {
            self.report(
                section.span,
                format_args!("Missing 'name' field from node tag"),
            );
        }
        name
    }

    fn node(&mut self, section: &Section<'_>) {
        let Some(name) = self.node_name(section) else {
            return;
        };
        let parent = section.text("parent");
        let instance = section
            .attribute("instance")
            .and_then(|value| value.call_argument("ExtResource"))
            .map(str::to_string);
        if let Some(id) = &instance {
            self.uses.push(Use {
                mechanism: Mechanism::Instances,
                id: id.clone(),
                span: section.span,
            });
        }
        // An InstancePlaceholder names its scene by path, and loads it later.
        if let Some(path) = section.text("instance_placeholder") {
            self.facts.references.push(Reference {
                mechanism: Mechanism::Instances,
                target: Target::Path(path),
                span: section.span,
                class: None,
            });
        }
        let at = node_path(parent.as_deref(), &name);
        let script = self.properties(section, Some(&at));
        self.facts.nodes.push(SceneNode {
            name,
            parent,
            kind: section.text("type"),
            instance,
            groups: groups(section),
            unique_name: is_unique_name(section),
            script,
            span: section.span,
        });
    }

    fn editable(&mut self, section: &Section<'_>) {
        let Some(path) = section.text("path") else {
            return;
        };
        self.facts.editable.push(Editable {
            path,
            span: section.span,
        });
    }

    fn connection(&mut self, section: &Section<'_>) {
        // Godot rejects the whole scene when a connection lacks one of them,
        // checked in this order (`scene/resources/resource_format_text.cpp`,
        // 4.7-stable, lines 312-334; 4.8-stable, lines
        // 313-335, which capitalizes the message).
        let missing = ["from", "to", "signal", "method"]
            .into_iter()
            .find(|&key| section.attribute(key).is_none());
        if let Some(key) = missing {
            self.report(
                section.span,
                format_args!("missing '{key}' field from connection tag"),
            );
        }
        let (Some(signal), Some(from), Some(to), Some(method)) = (
            section.text("signal"),
            section.text("from"),
            section.text("to"),
            section.text("method"),
        ) else {
            return;
        };
        let number = |key| section.text(key).and_then(|text| text.parse().ok());
        let binds = match section.attribute("binds") {
            Some(Value::List(binds)) => binds.len(),
            _ => 0,
        };
        self.facts.connections.push(Connection {
            signal,
            from,
            to,
            method,
            flags: number("flags"),
            binds,
            unbinds: number("unbinds"),
            span: section.span,
        });
    }

    /// Records the references in a section's properties, and returns its
    /// `script`. `node` is the node's path from the root, for a node section.
    fn properties(&mut self, section: &Section<'_>, node: Option<&str>) -> Option<ScriptValue> {
        for property in &section.properties {
            self.property(property, node);
        }
        // The last `script` property wins.
        section
            .properties
            .iter()
            .rfind(|property| property.key == "script")
            .and_then(|property| script_value(&property.value))
    }

    /// Records the references in one property: the script it attaches, or
    /// the uses inside its value. A built-in script's code holds none.
    fn property(&mut self, property: &Property<'_>, node: Option<&str>) {
        if property.key == "script/source" {
            return;
        }
        if property.key != "script" {
            self.walk(&property.value, property, node);
            return;
        }
        match script_value(&property.value) {
            Some(ScriptValue::Ext(id)) => self.uses.push(Use {
                mechanism: Mechanism::Attaches,
                id,
                span: property.span,
            }),
            Some(ScriptValue::Sub(id)) => self.check_sub_resource(&id, property.span),
            Some(ScriptValue::Null) | None => {}
        }
    }

    /// Records the parse error for a `SubResource(id)` at `span` when no
    /// `[sub_resource]` above declares `id`. Godot rejects the file without a
    /// message (`scene/resources/resource_format_text.cpp`, 4.7-stable,
    /// line 114; 4.8-stable, line 115).
    fn check_sub_resource(&mut self, id: &str, span: Span) {
        if !self.sub_resource_ids.contains(id) {
            self.report(span, format_args!("Unknown sub-resource id: {id}"));
        }
    }

    /// Records a parse error at `span`, unless the file already has one: the
    /// first error in the file wins. Only the first `message` is formatted.
    fn report(&mut self, span: Span, message: fmt::Arguments<'_>) {
        self.error.get_or_insert_with(|| ParseError {
            line: span.line,
            column: span.column,
            message: message.to_string(),
        });
    }

    /// Every `ExtResource(...)`, node's `NodePath(...)` and complete
    /// `res://` or `uid://` string inside `value`, and the parse error for a
    /// `SubResource(...)` no entry above declares.
    fn walk(&mut self, value: &Value<'_>, property: &Property<'_>, node: Option<&str>) {
        if let Value::String(text) = value
            && is_resource_path(text)
        {
            self.facts.resource_paths.push(ResourcePath {
                path: text.clone(),
                span: property.span,
            });
            return;
        }
        if let Some(id) = value.call_argument("ExtResource") {
            self.uses.push(Use {
                mechanism: Mechanism::ResourceRef,
                id: id.to_string(),
                span: property.span,
            });
            return;
        }
        if let Some(id) = value.call_argument("SubResource") {
            self.check_sub_resource(id, property.span);
            return;
        }
        if let (Some(path), Some(node)) = (value.call_argument("NodePath"), node) {
            self.facts.node_paths.push(NodePathValue {
                node: node.to_string(),
                property: property.key.clone(),
                path: path.to_string(),
                span: property.span,
            });
            return;
        }
        let (Value::Call { args: items, .. } | Value::List(items)) = value else {
            return;
        };
        for item in items {
            self.walk(item, property, node);
        }
    }

    /// The facts, with each `ExtResource` use as a reference to its entry.
    fn finish(mut self) -> SceneFacts {
        let facts = &mut self.facts;
        facts.inherited = facts
            .nodes
            .first()
            .is_some_and(|root| root.instance.is_some());
        let references: Vec<Reference> = self
            .uses
            .into_iter()
            .map(|used| use_reference(facts, used))
            .collect();
        facts.references.extend(references);
        self.facts
    }
}

/// The reference `used` makes: to its `ext_resource` entry in `facts`, or
/// to the id alone when no entry declares it.
fn use_reference(facts: &SceneFacts, used: Use) -> Reference {
    let target = match facts.ext_resource(&used.id) {
        Some(entry) => Target::Resource {
            uid: entry.uid.clone(),
            path: entry.path.clone(),
        },
        None => Target::Undeclared(used.id),
    };
    Reference {
        mechanism: used.mechanism,
        target,
        span: used.span,
        class: None,
    }
}

/// The groups a `[node]` section lists, empty when it lists none.
fn groups(section: &Section<'_>) -> Vec<String> {
    match section.attribute("groups") {
        Some(Value::List(groups)) => groups
            .iter()
            .filter_map(Value::text)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// Whether a `[node]` section sets `unique_name_in_owner = true`, the `%Name` access.
fn is_unique_name(section: &Section<'_>) -> bool {
    section.properties.iter().any(|property| {
        property.key == "unique_name_in_owner" && matches!(property.value, Value::Word("true"))
    })
}

/// A `script` value: an `ExtResource`, a `SubResource` or `null`.
fn script_value(value: &Value<'_>) -> Option<ScriptValue> {
    if matches!(value, Value::Word("null")) {
        return Some(ScriptValue::Null);
    }
    if let Some(id) = value.call_argument("ExtResource") {
        return Some(ScriptValue::Ext(id.to_string()));
    }
    value
        .call_argument("SubResource")
        .map(|id| ScriptValue::Sub(id.to_string()))
}

#[cfg(test)]
mod tests {
    #![expect(clippy::disallowed_methods, reason = "the test reads its fixture")]

    use super::*;

    fn fixture(name: &str) -> SceneFacts {
        let path = format!("{}/tests/fixtures/facts/{name}", env!("CARGO_MANIFEST_DIR"));
        extract(name, &std::fs::read(path).unwrap(), GodotVersion::default())
    }

    #[test]
    fn extract_reads_a_scene() {
        insta::assert_json_snapshot!(fixture("level.tscn"));
    }

    #[test]
    fn extract_reads_a_resource() {
        insta::assert_json_snapshot!(fixture("stats.tres"));
    }

    #[test]
    fn extract_marks_a_scene_whose_root_is_an_instance_as_inherited() {
        let text = "[gd_scene format=3]\n\
                    [ext_resource type=\"PackedScene\" path=\"res://base.tscn\" id=\"1\"]\n\
                    [node name=\"Boss\" instance=ExtResource(\"1\")]\n";
        let facts = extract("boss.tscn", text.as_bytes(), GodotVersion::default());
        assert!(facts.inherited, "{facts:?}");
        assert_eq!(facts.references[0].mechanism, Mechanism::Instances);
    }

    #[test]
    fn extract_reports_a_broken_section_and_keeps_the_rest() {
        let text = "[gd_scene format=3]\n\n[node name=\"A\" type=\"Node\"]\nfoo = ]\n\n[node name=\"B\" parent=\".\"]\nscript = ExtResource(\"9\")\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("`foo` has no value");
        assert_eq!((error.line, error.column), (4, 1), "{}", error.message);
        assert_eq!(facts.nodes.len(), 2, "B is still read");
        let targets: Vec<_> = facts
            .references
            .iter()
            .map(|r| format!("{:?}", r.target))
            .collect();
        assert_eq!(targets, [r#"Undeclared("9")"#]);
    }

    #[test]
    fn extract_reports_an_ext_resource_without_a_type_as_godot_does() {
        let text = "[gd_scene format=3]\n\n\
                    [ext_resource path=\"res://a.gd\" id=\"1\"]\n\n\
                    [node name=\"A\" type=\"Node\"]\n\
                    script = ExtResource(\"1\")\n\
                    foo = ]\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("the entry has no `type`");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (3, 1, "Missing 'type' in external resource tag"),
            "the first error in the file wins"
        );
        assert_eq!(facts.ext_resources.len(), 1, "the entry is still read");
    }

    #[test]
    fn extract_reports_a_connection_without_a_field_as_godot_does() {
        let text = "[gd_scene format=3]\n\n\
                    [node name=\"A\" type=\"Node\"]\n\n\
                    [connection signal=\"ready\" to=\".\"]\n\n\
                    [connection signal=\"ready\" from=\".\" to=\".\" method=\"go\"]\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("the connection has no `from`");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (5, 1, "missing 'from' field from connection tag"),
            "Godot checks `from` before `method`"
        );
        assert_eq!(facts.connections.len(), 1, "the rest is still read");
    }

    #[test]
    fn extract_reads_a_node_without_a_name_silently_at_godot_4_7() {
        let facts = nameless_node(GodotVersion::V4_7);
        assert!(facts.parse_error.is_none(), "{facts:?}");
        assert_eq!(facts.nodes.len(), 1, "only the named node is kept");
    }

    #[test]
    fn extract_reports_a_node_without_a_name_at_godot_4_8() {
        let facts = nameless_node(GodotVersion::V4_8);
        let error = facts.parse_error.expect("the node has no `name`");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (3, 1, "Missing 'name' field from node tag")
        );
        assert_eq!(facts.nodes.len(), 1, "the rest is still read");
    }

    #[test]
    fn extract_reports_a_caret_node_path_as_a_syntax_error() {
        let text = "[gd_scene format=3]\n\n[node name=\"A\" type=\"Node\"]\ntarget = ^\"../B\"\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts
            .parse_error
            .expect("Godot's scene format has no `^` literal");
        assert_eq!((error.line, error.column), (4, 1), "{}", error.message);
        assert!(facts.node_paths.is_empty(), "{:?}", facts.node_paths);
    }

    #[test]
    fn extract_reads_a_godot_3_string_name() {
        let text = "[gd_scene format=3]\n\n[node name=\"A\" type=\"Node\"]\nlevel = @\"res://level.tscn\"\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        assert!(facts.parse_error.is_none(), "{:?}", facts.parse_error);
        let paths: Vec<&str> = facts
            .resource_paths
            .iter()
            .map(|path| path.path.as_str())
            .collect();
        assert_eq!(paths, ["res://level.tscn"]);
    }

    #[test]
    fn extract_reports_a_sub_resource_id_no_entry_above_declares() {
        let text = "[gd_scene format=3]\n\n\
                    [sub_resource type=\"Resource\" id=\"later\"]\n\
                    self = SubResource(\"later\")\n\n\
                    [node name=\"A\" type=\"Node\"]\n\
                    ok = SubResource(\"later\")\n\
                    script = SubResource(\"x\")\n\
                    shapes = [SubResource(\"y\")]\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("no entry declares `x`");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (8, 1, "Unknown sub-resource id: x"),
            "an entry may use its own id, and the first unknown id wins"
        );
        assert_eq!(facts.nodes.len(), 1, "the node is still read");
    }

    #[test]
    fn extract_reports_a_sub_resource_used_before_its_entry() {
        let text = "[gd_resource type=\"Resource\" format=3]\n\n\
                    [resource]\n\
                    shape = SubResource(\"1\")\n\n\
                    [sub_resource type=\"Resource\" id=\"1\"]\n";
        let facts = extract("a.tres", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("`1` is declared below its use");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (4, 1, "Unknown sub-resource id: 1")
        );
    }

    #[test]
    fn extract_reports_a_sub_resource_id_in_a_section_header() {
        let text = "[gd_scene format=3]\n\n\
                    [sub_resource type=\"Resource\" id=\"a\" meta=SubResource(\"a\")]\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("a header can't use its own id");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (3, 1, "Unknown sub-resource id: a")
        );
    }

    #[test]
    fn extract_reports_a_sub_resource_id_in_the_first_header() {
        let text = "[gd_scene format=3 x=SubResource(\"a\")]\n";
        let facts = extract("a.tscn", text.as_bytes(), GodotVersion::default());
        let error = facts.parse_error.expect("no entry declares `a`");
        assert_eq!(
            (error.line, error.column, error.message.as_str()),
            (1, 1, "Unknown sub-resource id: a")
        );
    }

    fn nameless_node(godot: GodotVersion) -> SceneFacts {
        let text =
            "[gd_scene format=3]\n\n[node type=\"Node\"]\n\n[node name=\"B\" type=\"Node\"]\n";
        extract("a.tscn", text.as_bytes(), godot)
    }

    #[test]
    fn extract_records_complete_resource_path_values_in_properties() {
        let text = "[gd_scene format=3 uid=\"uid://scene\"]\n\
                    [ext_resource type=\"Texture2D\" path=\"res://icon.png\" id=\"1\"]\n\
                    [sub_resource type=\"GDScript\" id=\"2\"]\n\
                    script/source = \"res://in_code.gd\"\n\
                    [node name=\"A\" type=\"Node\"]\n\
                    level = \"res://level.tscn\"\n\
                    levels = [\"uid://next\", \"user://save\", \"see res://x\"]\n";
        let paths: Vec<String> = extract("a.tscn", text.as_bytes(), GodotVersion::default())
            .resource_paths
            .iter()
            .map(|path| format!("{} {}", path.path, path.span.line))
            .collect();
        assert_eq!(paths, ["res://level.tscn 6", "uid://next 7"]);
    }

    #[test]
    fn import_uid_reads_the_remap_uid_of_the_imported_file() {
        let text = "[remap]\nimporter=\"texture\"\nuid=\"uid://icon\"\npath=\"res://.godot/imported/icon.ctex\"\n[deps]\nsource_file=\"res://other.png\"\n";
        let sections = text::parse(text).sections;
        let file = import_uid("art/icon.png.import", &sections).expect("the remap has a uid");
        assert_eq!(
            (file.uid.as_str(), file.path.as_str()),
            ("uid://icon", "art/icon.png")
        );
        let sections = text::parse("[deps]\nuid=\"uid://x\"\n").sections;
        assert!(import_uid("a.png.import", &sections).is_none());
    }

    #[test]
    fn import_paths_reads_every_resource_path_of_an_import_file() {
        let file = |path: &str, kind, text: &str| SourceFile {
            path: path.to_string(),
            kind,
            bytes: text.as_bytes().to_vec(),
        };
        let import = file(
            "door.glb.import",
            FileKind::Import,
            "[deps]\nsource_file=\"res://door.glb\"\n[params]\n_subresources={\n\
             \"materials\": {\"Metal\": {\"use_external/enabled\": true,\n\
             \"use_external/path\": \"uid://metal\",\n\
             \"use_external/fallback_path\": \"res://metal.tres\"},\n\
             \"Glass\": {\"use_external/enabled\": false,\n\
             \"use_external/path\": \"uid://glass\",\n\
             \"use_external/fallback_path\": \"res://glass.tres\"}},\n\
             \"meshes\": {\"Door\": {\"save_to_file/enabled\": false,\n\
             \"save_to_file/path\": \"res://door_mesh.res\"}}}\n",
        );
        // Godot loads no path of an option a dictionary turns off.
        assert_eq!(
            uid_and_paths(&import).1,
            ["res://door.glb", "uid://metal", "res://metal.tres"]
        );
        let uid = file("a.gd.uid", FileKind::Uid, "uid://a");
        assert_eq!(uid_and_paths(&uid).1, Vec::<String>::new());
    }

    #[test]
    fn extract_reads_the_header_after_a_byte_order_mark() {
        let facts = extract(
            "a.tscn",
            b"\xEF\xBB\xBF[gd_scene format=3 uid=\"uid://a\"]\n",
            GodotVersion::default(),
        );
        assert_eq!(facts.uid.as_deref(), Some("uid://a"));
    }
}
