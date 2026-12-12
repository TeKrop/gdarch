//! Reads the uid and resource paths of `.uid` and `.import` files.
use crate::model::{FileKind, SourceFile, UidFile};
use crate::text::{self, Section, Value};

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
fn uid_file(path: &str, bytes: &[u8]) -> Option<UidFile> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
