//! Turns one `.tscn` or `.tres` file into owned, unresolved facts, and reads
//! `.uid` files.
use crate::model::{
    Connection, ExtResource, Mechanism, NodePathValue, Reference, SceneFacts, SceneNode,
    ScriptValue, SubResource, Target, UidFile,
};
use crate::text::{self, Property, Section, Value};

/// Facts about the scene or resource at project-relative `path`. Reads no
/// engine version from `format=`, and needs no `load_steps`.
pub(crate) fn extract(path: &str, bytes: &[u8]) -> SceneFacts {
    let text = text::decode(bytes);
    let mut extractor = Extractor {
        facts: SceneFacts {
            path: path.to_string(),
            ..SceneFacts::default()
        },
        uses: Vec::new(),
    };
    for section in text::parse(&text) {
        extractor.section(&section);
    }
    extractor.finish()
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

/// The facts so far, and the `ExtResource` uses that become references once
/// every entry is known.
struct Extractor {
    facts: SceneFacts,
    uses: Vec<Use>,
}

/// One `ExtResource("id")` in the file, before its entry is looked up.
struct Use {
    mechanism: Mechanism,
    id: String,
    line: usize,
}

impl Extractor {
    fn section(&mut self, section: &Section<'_>) {
        match section.tag {
            "gd_scene" | "gd_resource" => self.facts.uid = section.text("uid"),
            "ext_resource" => self.ext_resource(section),
            "sub_resource" => self.sub_resource(section),
            "node" => self.node(section),
            "resource" => self.facts.script = self.properties(section, None),
            "connection" => self.connection(section),
            "editable" => self.facts.editable.extend(section.text("path")),
            _ => {}
        }
    }

    fn ext_resource(&mut self, section: &Section<'_>) {
        // Godot needs both, and loads nothing from an entry without them.
        let (Some(id), Some(path)) = (section.text("id"), section.text("path")) else {
            return;
        };
        self.facts.ext_resources.push(ExtResource {
            id,
            uid: section.text("uid"),
            path,
            kind: section.text("type"),
            line: section.line,
        });
    }

    fn sub_resource(&mut self, section: &Section<'_>) {
        let Some(id) = section.text("id") else { return };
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
            line: section.line,
            script,
            source,
        });
    }

    fn node(&mut self, section: &Section<'_>) {
        let Some(name) = section.text("name") else {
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
                line: section.line,
            });
        }
        // An InstancePlaceholder names its scene by path, and loads it later.
        if let Some(path) = section.text("instance_placeholder") {
            self.facts.references.push(Reference {
                mechanism: Mechanism::Instances,
                target: Target::Path(path),
                line: section.line,
            });
        }
        let groups = match section.attribute("groups") {
            Some(Value::List(groups)) => groups
                .iter()
                .filter_map(Value::text)
                .map(str::to_string)
                .collect(),
            _ => Vec::new(),
        };
        let unique_name = section.properties.iter().any(|property| {
            property.key == "unique_name_in_owner" && matches!(property.value, Value::Word("true"))
        });
        let at = match parent.as_deref() {
            None => ".".to_string(),
            Some(".") => name.clone(),
            Some(parent) => format!("{parent}/{name}"),
        };
        let script = self.properties(section, Some(&at));
        self.facts.nodes.push(SceneNode {
            name,
            parent,
            kind: section.text("type"),
            instance,
            groups,
            unique_name,
            script,
            line: section.line,
        });
    }

    fn connection(&mut self, section: &Section<'_>) {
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
            line: section.line,
        });
    }

    /// Records the references in a section's properties, and returns its
    /// `script`. `node` is the node's path from the root, for a node section.
    fn properties(&mut self, section: &Section<'_>, node: Option<&str>) -> Option<ScriptValue> {
        for property in &section.properties {
            self.property(property, node);
        }
        // The last `script` property wins, as before.
        section
            .properties
            .iter()
            .rfind(|property| property.key == "script")
            .and_then(|property| script_value(&property.value))
    }

    /// Records the references in one property: the script it attaches, or
    /// the uses inside its value.
    fn property(&mut self, property: &Property<'_>, node: Option<&str>) {
        if property.key != "script" {
            self.walk(&property.value, property, node);
            return;
        }
        if let Some(ScriptValue::Ext(id)) = script_value(&property.value) {
            self.uses.push(Use {
                mechanism: Mechanism::Attaches,
                id,
                line: property.line,
            });
        }
    }

    /// Every `ExtResource(...)` and node's `NodePath(...)` inside `value`.
    fn walk(&mut self, value: &Value<'_>, property: &Property<'_>, node: Option<&str>) {
        if let Some(id) = value.call_argument("ExtResource") {
            self.uses.push(Use {
                mechanism: Mechanism::ResourceRef,
                id: id.to_string(),
                line: property.line,
            });
            return;
        }
        if let (Some(path), Some(node)) = (value.call_argument("NodePath"), node) {
            self.facts.node_paths.push(NodePathValue {
                node: node.to_string(),
                property: property.key.clone(),
                path: path.to_string(),
                line: property.line,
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
        // shortcut: a use of an id no ext_resource declares is dropped, until
        // #48 counts it as unresolved.
        let references: Vec<Reference> = self
            .uses
            .into_iter()
            .filter_map(
                |Use {
                     mechanism,
                     id,
                     line,
                 }| {
                    let entry = facts.ext_resource(&id)?;
                    Some(Reference {
                        mechanism,
                        target: Target::Resource {
                            uid: entry.uid.clone(),
                            path: entry.path.clone(),
                        },
                        line,
                    })
                },
            )
            .collect();
        facts.references.extend(references);
        self.facts
    }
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
        extract(name, &std::fs::read(path).unwrap())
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
        let facts = extract("boss.tscn", text.as_bytes());
        assert!(facts.inherited, "{facts:?}");
        assert_eq!(facts.references[0].mechanism, Mechanism::Instances);
    }

    #[test]
    fn extract_reads_the_header_after_a_byte_order_mark() {
        let facts = extract(
            "a.tscn",
            b"\xEF\xBB\xBF[gd_scene format=3 uid=\"uid://a\"]\n",
        );
        assert_eq!(facts.uid.as_deref(), Some("uid://a"));
    }
}
