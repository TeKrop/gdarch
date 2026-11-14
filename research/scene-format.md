# How .tscn, .tres and project.godot encode architecture

Ticket: [#4](https://github.com/TeKrop/gdarch/issues/4). Researched 2026-11-14 against Godot 4.7.2-stable (released 2026-08-18).

## Answer

`.tscn` and `.tres` files share one text format, read by `ResourceLoaderText` in `scene/resources/resource_format_text.cpp`. A file is a header tag (`[gd_scene ...]` or `[gd_resource ...]`) followed by `[ext_resource]`, `[sub_resource]`, `[node]`, `[connection]` and `[editable]` sections, each with `key = value` lines below it. Values use Godot's Variant text syntax (`ExtResource("id")`, `NodePath("..")`, `PackedStringArray(...)`).

Every fact on the ticket's list is stored in plain text and needs no engine to read:

- The node tree comes from `[node]` headers, through `name` and `parent`.
- An attached script is the `script = ExtResource(...)` or `script = SubResource(...)` property.
- An instanced sub-scene is `instance=ExtResource(...)` on a node header.
- A signal connection is one `[connection]` line.
- A `%Name` unique node is the `unique_name_in_owner = true` property.
- Groups are a `groups=[...]` array on the node header.
- Autoloads live in the `[autoload]` section of `project.godot`.

`project.godot` uses the same Variant syntax in an INI-like layout (`[section]` and `key=value`), parsed by `ProjectSettings::_load_settings_text`.

Several Rust crates already parse the format. `tscn` (from gdmerge) is a lossless parser. `gdscript-scene` (from gdscript-analyzer) builds a semantic scene model. `tree-sitter-godot-resource` is a grammar. `godot-properties-parser` reads both scenes and `project.godot`. `broquel` is an existing Godot 4 architecture-rule linter. None of them is an official spec. The only normative reference is the engine source, and the docs page says so itself.

Within 4.x, two changes matter for a parser. The `format=` header number does not identify the engine version. Godot 4.6 added node IDs (`unique_id`, `parent_id_path`, `owner_uid_path`, `from_uid_path`, `to_uid_path`) and stopped writing `load_steps`.

## Facts with examples

All `.tscn` snippets below are copied from [godotengine/godot-demo-projects](https://github.com/godotengine/godot-demo-projects), saved with 4.6 or later.

### 1. File header

```
[gd_scene format=3 uid="uid://bggkaprn62fwm"]
[gd_resource type="Resource" script_class="SillyMaterialResource" format=3 uid="uid://d1o64hhg6sxuk"]
```

`gd_scene` marks a scene and `gd_resource` marks a `.tres`. A `.tres` header carries the resource `type` and, when its script has a `class_name`, a `script_class` field. The saver writes `script_class` only if `script->get_global_name()` is non-empty (resource_format_text.cpp, 4.7.2 line 1806). `uid` is the file's own stable ID. The loader rejects files whose `format` is above `FORMAT_VERSION` ("Saved with newer format version").

Sources: `2d/dodge_the_creeps/main.tscn`, `plugins/addons/material_creator/examples/blue.tres`.

### 2. Node tree

```
[node name="Main" type="Node" unique_id=1975992027]
[node name="MobPath" type="Path2D" parent="." unique_id=694323229]
[node name="MobSpawnLocation" type="PathFollow2D" parent="MobPath" unique_id=1080274542]
```

The first `[node]` is the root and has no `parent`. Every other node's `parent` is a path from the root, without the root's name. `"."` means a direct child of the root. Nodes appear in tree order. Other header keys are `type`, `instance`, `instance_placeholder`, `owner`, `index`, `groups`, `node_paths` and, from 4.6, `unique_id` with its `*_id_path` companions. The saver writes header keys in a fixed order, but the loader reads them as an unordered field map.

A node header can have neither `type` nor `instance`. That node overrides a node that comes from an instanced or inherited scene, and its type exists only in that other scene file:

```
[node name="Client" unique_id=62032433 instance=ExtResource("1_cfcun")]
[node name="Panel" parent="." index="1" unique_id=482541183]
```

Source: `networking/websocket_chat/client.tscn`. Here `Client` inherits `chat.tscn`, and `Panel` is a node of `chat.tscn` whose properties this scene overrides.

### 3. Attached scripts

An external script is an `ext_resource` of type `Script`, referenced by the `script` property:

```
[ext_resource type="Script" uid="uid://c4wt6ace7hycd" path="res://main.gd" id="1_0r6n5"]
...
[node name="Main" type="Node" unique_id=1975992027]
script = ExtResource("1_0r6n5")
```

A built-in script is a `sub_resource` of type `GDScript`. Its whole source is a string in `script/source`:

```
[sub_resource type="GDScript" id="GDScript_aqitk"]
script/source = "extends ProgressBar

func _on_h_slider_value_changed(_value: float) -> void:
	value = _value
"
...
script = SubResource("GDScript_aqitk")
```

Sources: `2d/dodge_the_creeps/main.tscn`, `misc/multiple_windows/scenes/popup_panel/popup_panel.tscn`. A GDScript analyzer that only reads `.gd` files does not see built-in scripts.

### 4. Instanced sub-scenes, and scenes held in properties

`instance=ExtResource(...)` on a node header makes that node an instance of another scene. The saver adds every instanced scene to the `ext_resource` list as a `PackedScene`.

```
[ext_resource type="PackedScene" uid="uid://bwhlkliwp13p4" path="res://player.tscn" id="3_veqnc"]
[node name="Player" parent="." unique_id=927660131 instance=ExtResource("3_veqnc")]
```

A PackedScene can also sit in an exported property. The scene is then loaded but not instanced, and code decides at runtime what to do with it:

```
[ext_resource type="PackedScene" uid="uid://cao351pllxqpa" path="res://mob.tscn" id="2_50pww"]
[node name="Main" type="Node" unique_id=1975992027]
mob_scene = ExtResource("2_50pww")
```

These are two different edges. Both appear in `main.tscn`.

Two related forms exist:

- `instance_placeholder="res://path.tscn"` holds a plain path string, not an `ExtResource`. The scene loads only when code calls `create_instance()`. The loader rejects it on the root node ("Instance Placeholder can't be used for inheritance").
- `[editable path="Player1"]` marks an instanced child whose internal nodes the user has opened for editing ("Editable Children"). Source: `networking/multiplayer_pong/pong.tscn`.

### 5. Signal connections

```
[connection signal="hit" from="Player" to="." method="game_over"]
[connection signal="timeout" from="MobTimer" to="." method="_on_MobTimer_timeout"]
```

`signal`, `from`, `to` and `method` are required, and the loader fails with `ERR_FILE_CORRUPT` if one is missing. `from` and `to` are node paths relative to the scene root. Optional keys:

- `flags` is the `Object::ConnectFlags` bitmask. It is omitted when the value is the default `CONNECT_PERSIST` (2). The bits are DEFERRED=1, PERSIST=2, ONE_SHOT=4, REFERENCE_COUNTED=8, APPEND_SOURCE_OBJECT=16 and INHERITED=32 (core/object/object.h, 4.7.2).
- `binds= [...]` holds bound arguments and `unbinds=N` the dropped ones.
- `from_uid_path` and `to_uid_path` (4.6+) are `PackedInt32Array`s of node IDs, written when an endpoint is inside an instanced scene.

Only connections made in the editor are stored here. Connections made with `connect()` in code exist only in GDScript.

Source: `2d/dodge_the_creeps/main.tscn`.

### 6. External and sub-resources

```
[ext_resource type="AudioStream" uid="uid://sgfduhhw4pno" path="res://art/House In a Forest Loop.ogg" id="5_55d8h"]
[sub_resource type="Curve2D" id="1"]
...
curve = SubResource("1")
stream = ExtResource("5_55d8h")
```

`ext_resource` requires `path`, `type` and `id`. `uid` is optional. `sub_resource` requires `type` and `id`. `ExtResource` and `SubResource` IDs live in separate namespaces. A sub-resource must appear before anything that references it, otherwise the loader fails with "sub-resources stored out of order".

`uid` takes priority over `path`. When the UID is registered, the loader replaces `path` with the UID's current path. So `path` can be stale after a file moves, and a resolver that trusts `path` alone can point at the wrong file (resource_format_text.cpp, 4.7.2 line 492).

IDs have the form `<counter>_<5 random chars>` in editor saves, for example `1_0r6n5`. Older or hand-written files use plain numbers (`id="1"` in `mob.tscn`).

### 7. Unique node names (`%Name`)

```
[node name="Expression" type="LineEdit" parent="HBoxContainer" unique_id=1935367310]
unique_name_in_owner = true
```

This is an ordinary node property (`Node.unique_name_in_owner`, registered with `PROPERTY_USAGE_NO_EDITOR` in scene/main/node.cpp). It is not a header key. The name is unique within its owner, which is the scene that saved the node. Source: `gui/regex/regex.tscn`.

Do not confuse it with the `unique_id=` header key from 4.6, which is an integer used to track nodes across renames.

### 8. Groups

```
[node name="Mob" type="RigidBody2D" unique_id=371809901 groups=["mobs"]]
```

Groups are stored in the node header and sorted alphabetically on save. Source: `2d/dodge_the_creeps/mob.tscn`. Groups added with `add_to_group()` in code are not stored here.

Since 4.3, `project.godot` can also declare global groups with descriptions:

```
[global_group]

headlight=""
car=""
```

Source: `3d/truck_town/project.godot`. `ProjectSettings` handles keys with the `global_group/` prefix.

### 9. Autoloads (`project.godot`)

```
config_version=5

[autoload]

global="*res://global.gd"
```

Source: `loading/autoload/project.godot`. Each key is the autoload's node name. A leading `*` in the value marks it as a global singleton that scripts can reference by name. Without the `*`, the autoload is added to the tree but gets no global name. The path can point to a `.gd` or a `.tscn`. `ProjectSettings::_set` handles keys with the `autoload/` prefix and strips the `*`. The section order is the load order.

Godot 4.6 also accepts `autoload_prepend/` keys, which put an autoload at the front of the list. They are meant for `override.cfg`, not `project.godot` ([PR #113078](https://github.com/godotengine/godot/pull/113078), merged 2025-12-01).

`project.godot` layout: keys before the first `[section]` are global, and `config_version` is one of them. `[section]` followed by `key=value` stores the setting `section/key`. The editor writes a comment banner at the top and one blank line between sections. `config_version` is 5 in both 4.0-stable and 4.7.2-stable. The loader refuses a higher value. Other settings an architecture rule may use: `run/main_scene` under `[application]`, and `config/features=PackedStringArray("4.7")`, which records the engine version that last saved the project.

### 10. `.uid` sidecar files

Since 4.4, files without a built-in UID field (scripts, shaders) get a sibling `<file>.uid` file whose single line is the UID text. `resource_loader.cpp` in 4.4-stable and 4.7.2-stable reads `p_path + ".uid"`, and 4.3-stable does not. To resolve `uid://` references without the editor's `.godot/uid_cache.bin`, a tool has to collect the `uid=` values from `.tscn` and `.tres` headers plus these sidecar files.

## Format-version notes within 4.x

| Change | First tag in source | Evidence |
|---|---|---|
| String IDs for ext/sub-resources, `format=3` | 4.0 | `#define FORMAT_VERSION 3` in 4.0-stable and 4.2-stable |
| `FORMAT_VERSION` 4 (base64 PackedByteArray, PackedVector4Array) | 4.3 | `#define FORMAT_VERSION 4` and `FORMAT_VERSION_COMPAT 3` in 4.3-stable |
| `[global_group]` in project.godot | 4.3 | `global_group/` handling absent in 4.2-stable project_settings.cpp, present in 4.3-stable |
| `.uid` sidecar files | 4.4 | `".uid"` appears in resource_loader.cpp from 4.4-stable |
| `unique_id`, `parent_id_path`, `owner_uid_path`, `from_uid_path`, `to_uid_path` | 4.6 | absent in 4.5-stable, present in 4.6-stable; [PR #106837](https://github.com/godotengine/godot/pull/106837) |
| `load_steps` no longer written | 4.6 | written in 4.5-stable, gone in 4.6-stable; [PR #103352](https://github.com/godotengine/godot/pull/103352) |
| `autoload_prepend/` | 4.6 | present in 4.6-stable project_settings.cpp, absent in 4.5-stable |

Notes:

- The `format` number does not tell you the engine version. From 4.3 on, the saver starts with `use_compat = true` and writes `format=3`. It switches to `format=4` only if the file has a PackedVector4Array or a PackedByteArray over 64 bytes. Most 4.7 scenes still say `format=3`. Files saved by 4.6 or later can be recognized by `unique_id` on nodes and the absence of `load_steps`. Files from 4.5 or earlier have `load_steps` and no `unique_id`.
- The docs say a parser should ignore `load_steps` if present. A project upgraded to 4.7 can mix both styles until every file is re-saved.
- Godot 3 files use `format=2` and integer resource IDs. They are out of scope for a 4.7+ tool, but a parser should reject them with a clear error.
- Master (as of 2026-11-14) matches 4.7.2 on everything above.

## Existing Rust crates

Data from crates.io and the crates' published sources, fetched 2026-11-14. I read the sources but did not compile or run any of them.

| Crate | Version, date | License | What it is |
|---|---|---|---|
| [`tscn`](https://crates.io/crates/tscn) | 0.3.6, 2026-08-29 | MIT | Lossless parser, serializer and semantic model for `.tscn`/`.tres`. Part of [gdmerge](https://github.com/hyprtuna/gdmerge), a git merge driver. Its docs say the grammar mirrors `VariantParser` and `ResourceLoaderText`. `Document::to_source` reproduces the input byte for byte. Depends on `serde` and `thiserror`. Test fixtures include 4.6+ files with `unique_id`. Has section kinds for `editable`. Does not read `project.godot`. 208 downloads. |
| [`gdscript-scene`](https://crates.io/crates/gdscript-scene) | 0.6.1, 2026-07-05 | MIT OR Apache-2.0 | Part of [gdscript-analyzer](https://github.com/yanivkalfa/gdscript-analyzer). Builds a `SceneModel` with nodes (`script`, `instance`, `instance_placeholder`, `unique_name_in_owner`), ext/sub-resources, a `unique_nodes` map and connections, all with text spans. Built to type `$Path` and `%Unique` lookups in GDScript. Depends on `gdscript-base`, `rustc-hash` and `smol_str`. 553 downloads. |
| [`tree-sitter-godot-resource`](https://crates.io/crates/tree-sitter-godot-resource) | 0.7.0, 2025-05-14 | MIT | A tree-sitter grammar for `.tscn`/`.tres`. It gives syntax only, with no semantic model. The repo was last pushed 2025-09-27, before 4.6 shipped, so nobody has tested it against 4.6+ headers. 10,550 downloads, the most used crate here. |
| [`godot-properties-parser`](https://crates.io/crates/godot-properties-parser) | 0.4.0, 2025-11-25 | MIT | A `nom` parser for `.tscn` and `project.godot` (`parse_scene_file`, `parse_project_file`). The repository URL on crates.io returns 404. 650 downloads. |
| [`broquel`](https://crates.io/crates/broquel) | 0.1.0, 2026-07-24 | MIT | Describes itself (in Spanish) as a dependency-graph analyzer for Godot 4 projects with declarative architecture rules. Depends on `tree-sitter-gdscript`, `globset`, `miette` and `saphyr`. Repo on [Codeberg](https://codeberg.org/Hebranauta_Floss/gd-broquel). One release, 24 downloads. This is prior art for gdarch. I did not evaluate it further. |

No crate is an official or complete spec. Every one of them is a reimplementation of `ResourceLoaderText` and `VariantParser`.

## Evidence

- Godot docs, TSCN file format: https://docs.godotengine.org/en/stable/engine_details/file_formats/tscn.html (source: https://github.com/godotengine/godot-docs/blob/master/engine_details/file_formats/tscn.rst)
- Loader and saver: https://github.com/godotengine/godot/blob/4.7.2-stable/scene/resources/resource_format_text.cpp and `.h` (compared with the 4.0, 4.2, 4.3, 4.5 and 4.6 stable tags)
- project.godot parsing, autoloads and global groups: https://github.com/godotengine/godot/blob/4.7.2-stable/core/config/project_settings.cpp
- `.uid` sidecar files: https://github.com/godotengine/godot/blob/4.7.2-stable/core/io/resource_loader.cpp
- `unique_name_in_owner` property: https://github.com/godotengine/godot/blob/4.7.2-stable/scene/main/node.cpp
- Connect flags: https://github.com/godotengine/godot/blob/4.7.2-stable/core/object/object.h
- PR #106837, unique node IDs: https://github.com/godotengine/godot/pull/106837
- PR #103352, removal of `load_steps`: https://github.com/godotengine/godot/pull/103352
- PR #113078, `autoload_prepend`: https://github.com/godotengine/godot/pull/113078
- Real files: https://github.com/godotengine/godot-demo-projects (paths given next to each snippet)

## Open risks

- **Overrides need the other file.** Nodes inside instanced or inherited scenes appear with no `type`. Their type, script and groups come from the base scene. Building the full tree for one scene means loading every scene it instances or inherits, recursively.
- **Dynamic wiring is not in these files.** Code can call `connect()`, `add_to_group()`, `load()`/`preload()` and `get_node()`. A linter that reads only scenes misses all of it, so these files cover only part of the graph.
- **Built-in scripts** live in `script/source` strings inside `.tscn`/`.tres`. A GDScript analyzer has to read them there.
- **Binary formats.** `.scn`, `.res` and exported `project.binary` are binary. A text-only parser cannot read them. Projects can save scenes as `.scn` by choice.
- **UID resolution.** `path` in `ext_resource` can be stale. Correct resolution needs a project-wide UID table built from headers and `.uid` files. `.godot/` is usually not committed.
- **Mixed-version projects.** A 4.7 project can contain files saved by 4.5 or earlier (with `load_steps` and no `unique_id`) until someone re-saves them. A parser should accept both.
- **No spec.** The docs page defers to the C++ source for details. Future engine versions can add header keys without bumping `format`, as 4.6 did with `unique_id`.
- **Crates untested.** None of the listed crates was compiled or run against real projects for this research.
