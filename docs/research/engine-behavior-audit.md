# Engine behavior audit across Godot 4.6, 4.7 and 4.8

Research for [issue #249](https://github.com/TeKrop/gdarch/issues/249), part of the map [#179](https://github.com/TeKrop/gdarch/issues/179). Read on 2026-12-05.

## Answer

No engine behavior that gdarch relies on differs between 4.6 and 4.7. Every cited line has the same code at `4.6-stable`, only at other line numbers. So no 4.6 difference forks a rule, and on this axis 4.6 costs the same as 4.8: new line numbers in the citations.

4.8-rc2 changes three engine behaviors. None forks a rule:

1. `extends "<path>"` must name a `.gd` file at 4.8. Godot now rejects `extends "uid://..."`, which 4.7 accepts. gdarch resolves that uid to the script and draws an `extends` dependency, which a 4.8 project can't compile. This affects the resolver. The rules that walk `extends` (`script-inheritance-depth`, `port-only-use`, the cycle rules) keep their logic.
2. A `[node]` tag without `name` makes Godot reject the whole scene at 4.8. 4.7 loads it. Today `src/scene/mod.rs` drops such a node without a warning. At 4.8 the scene parser should report the file as unparsed. This is a parse warning, not a rule.
3. In an inherited scene, Godot 4.8 resolves the base scene's exported `Node` properties after it has built the whole inheritance chain, so they can reach nodes that the inheriting scene adds. A path that stays inside the root is still the only kind it can reach, so `node-path-leaves-scene` is unaffected.

4.8 also adds compile errors for code that was already broken: a global class that isn't GDScript as a base, and a class that extends itself or one of its own inner classes. gdarch already counts such a base as unresolved, so nothing changes.

The GDScript grammar is the same at all three: the token list, the 40 keywords, the 30 annotations and the parser's rule table match after whitespace is stripped. The full grammar diff belongs to [#250](https://github.com/TeKrop/gdarch/issues/250), and the engine name tables (`src/engine/*.txt`) to [#251](https://github.com/TeKrop/gdarch/issues/251). Either ticket can still move 4.6 in or out.

The 4.8 rows cite the 4.8-rc2 build commit and need a re-check at `4.8-stable` before SPEC.md cites them, as the map requires.

## Method

I downloaded the raw source files at three refs into fresh scratch folders and ran nothing from them:

- `4.6-stable`
- `4.7-stable`
- commit [`5ba7e0ac415f3c73859c42241a0c4c174f7d29a1`](https://github.com/godotengine/godot/commit/5ba7e0ac415f3c73859c42241a0c4c174f7d29a1), which the [`4.8-rc2` release notes](https://github.com/godotengine/godot-builds/releases/tag/4.8-rc2) in `godotengine/godot-builds` name as the build commit. `godotengine/godot` has no 4.8 tag yet.

I collected the engine behaviors from every `4.7-stable` citation in SPEC.md, `src/rules/`, `src/scene/`, `src/discover.rs`, `src/project.rs`, `src/model/` and `src/graph/`, and from uncited claims such as "Godot rejects" or "as Godot finds it". For each I found the cited code at each ref and diffed it. "Same" means the logic is identical. The line numbers may move.

Line numbers below are 4.6 / 4.7 / 4.8-rc2.

## Discovery and project settings

| Engine behavior | Where gdarch relies on it | 4.6 / 4.7 / 4.8 | Affects |
|---|---|---|---|
| The project data folder is `.godot`, or `godot` when `application/config/use_hidden_project_data_directory=false`. | SPEC.md discovery, `src/project.rs` line 30 | Same. `core/config/project_settings.cpp` 879-880 / 885-886 / 901-902 | discovery |
| The editor scan skips the project data folder. | SPEC.md discovery, `src/discover.rs` line 256 | Same. `editor/file_system/editor_file_system.cpp` 3450-3453 / 3477-3480 / 3476-3479 | discovery |
| The editor scan skips a folder that holds `.gdignore`, and a nested project. | `src/discover.rs` line 249 | Same. `editor_file_system.cpp` 3455-3464 / 3482-3491 / 3481-3490 | discovery |
| The editor scan skips every folder whose name starts with `.`. | SPEC.md discovery | Same. `editor_file_system.cpp` 1151-1153 / 1179-1181 / 1176-1178 | discovery |
| A hidden file: a leading `.` on Linux, the Finder flag on macOS, the hidden attribute on Windows. | SPEC.md discovery | Same. `drivers/unix/dir_access_unix.cpp` 688-690 at all three; `platform/macos/dir_access_macos.mm` 83-91 at all three; `drivers/windows/dir_access_windows.cpp` 112 / 111 / 118 | discovery |
| `editor/script/templates_search_path` defaults to `res://script_templates`. | SPEC.md discovery | Same. `doc/classes/ProjectSettings.xml` 1191 / 1206 / 1213 | discovery |
| The editor writes a new autoload as `*` plus its `uid://`. | `src/graph/mod.rs` autoload table | Same. `editor/settings/editor_autoload_settings.cpp` 803 / 787 / 808 | resolver |

## Scene and resource files

| Engine behavior | Where gdarch relies on it | 4.6 / 4.7 / 4.8 | Affects |
|---|---|---|---|
| An `.import` file holds `uid=` in `[remap]` and `source_file=` in `[deps]`. | SPEC.md, `src/scene/mod.rs` `import_uid` | Same. The import writer is `editor/file_system/editor_file_system.cpp` 2657-2691 / 2683-2717 / 2688-2722, and `ResourceFormatImporterSaver::set_uid` is `core/io/resource_importer.cpp` 597 / 609 / 606. SPEC.md cites only `set_uid`, so the writer is the better citation. | scene parser, uid table |
| Godot writes `format=4` only for a byte array over 64 bytes or a `PackedVector4Array`, else `format=3`. | SPEC.md scene format | Same. `scene/resources/resource_format_text.h` 46-48 at all three; `resource_format_text.cpp` 1726-1731 / 1738-1743 / 1682-1687 | scene parser |
| A node may carry `unique_id`, `parent_id_path` and `owner_uid_path`, and a connection `from_uid_path` and `to_uid_path`. Godot writes no `load_steps`. | SPEC.md scene format (gdarch reads none of them) | Same. `resource_format_text.cpp` 2020-2035 and 2106-2113 / 2032-2047 and 2118-2125 / 1976-1991 and 2062-2069. No `load_steps` at any of the three. | scene parser |
| An `ext_resource` without `path`, `type` or `id` makes Godot reject the file with `ERR_FILE_CORRUPT`. | SPEC.md unparsed scenes, `src/scene/mod.rs` line 103 | Same. `resource_format_text.cpp` 465-484 / 466-485 / 457-473. 4.8 reports through `ERR_FAIL_V_MSG` instead of `_printerr`, with the same messages. | scene parser |
| A `[node]` tag without `name` | `src/scene/mod.rs` `node`, which skips it silently | **Differs at 4.8.** 4.6 and 4.7 load it with no name. 4.8 rejects the file: "Missing 'name' field from node tag" (`resource_format_text.cpp` 4.8-rc2 lines 201-207). | scene parser: an `unparsed` warning at 4.8 |
| A `[connection]` tag without `from`, `to`, `signal` or `method` makes Godot reject the file. | `src/scene/mod.rs` `connection`, which skips it silently | Same. `resource_format_text.cpp` 311-333 / 312-334 / 313-335. 4.8 capitalizes the messages. gdarch misses this at every version, so it is a gap, not a version difference. | scene parser |
| A known uid wins over the path. An unknown uid warns, except in the editor when the file at the path has that uid. | SPEC.md `missing-resource-path`, `src/graph/missing.rs` line 57 | Same. `resource_format_text.cpp` 490-503 / 491-504 / 479-492 | `missing-resource-path` |
| A binary resource keeps its uid in the header. | `src/graph/missing.rs` line 60 | Same. `core/io/resource_format_binary.cpp` 1041-1050 / 977-986 / 968-977 | `missing-resource-path` |
| Godot reads `a.gd.uid` next to `a.gd`. | `src/graph/mod.rs` line 254 | Same. `core/io/resource_loader.cpp` 119 / 123 / 123 | uid table |
| A UTF-8 byte order mark is skipped. | `src/model/facts.rs` line 106 | Same. `core/string/ustring.cpp` 1744-1753 / 1756-1765 / 1762-1771 | every parser |
| A second load of one path returns the cached instance. | `allowed-autoloads` why text | Same. `core/io/resource_loader.cpp` 616-624 / 800-808 / 800-808 | `allowed-autoloads` |
| The text saver writes no comments. | SPEC.md inline allows | Source only: `resource_format_text.cpp` has no comment path at any of the three. SPEC.md rests on a headless test of 4.7.2, which I did not repeat at 4.6 or 4.8. | inline allows |

## Scene trees

| Engine behavior | Where gdarch relies on it | 4.6 / 4.7 / 4.8 | Affects |
|---|---|---|---|
| The packer skips a node whose owner is a non-editable instance, and its subtree. | SPEC.md `dropped-scene-child`, its rule source | Same. `scene/resources/packed_scene.cpp` 797 / 799 / 883 | `dropped-scene-child`, `editable-children` |
| An export packs a text scene again when `editor/export/convert_text_resources_to_binary` is on, the default. | `dropped-scene-child` source note | Same. `editor/export/editor_export_platform.cpp` 942-950 / 1086-1094 / 1090-1098 | `dropped-scene-child` |
| The editor refuses to instance a scene into one that it holds. | `dependency-cycle` source | Same. `editor/docks/scene_tree_dock.cpp` 325 / 345 / 395 | `dependency-cycle` |
| `get_node` walks `..`, names and `%Name`. A `%Name` looks in the node's owned unique nodes, then its owner's. | `src/graph/node_paths/composed.rs` `unique`, SPEC.md node paths | Same. `Node::get_node_or_null` in `scene/main/node.cpp` 1892-1960 / 1904-1972 / 1922-1990 is identical text. | node-access rules |
| An exported `Node` property in a base scene resolves when the scene is instanced. | `node-path-leaves-scene` why text | **Differs at 4.8.** 4.8 defers the lookup until the whole inheritance chain exists, so it can find a node the inheriting scene adds (`packed_scene.cpp` 4.8-rc2 lines 300-304, 459-467 and 673-685). The rule flags only a path that climbs above the root or starts at `/`, and the change reaches no such node. | none |

## GDScript compiler

| Engine behavior | Where gdarch relies on it | 4.6 / 4.7 / 4.8 | Affects |
|---|---|---|---|
| A relative `preload()` path joins the script's folder. | SPEC.md constant `load` paths, `src/graph/resolver/mod.rs` line 61 | Same. `modules/gdscript/gdscript_analyzer.cpp` 4727-4728 / 4740-4741 / 4807-4808 | resolver |
| A preloaded GDScript loads as a shallow script, so a cycle of `class-ref` dependencies compiles. | `class-ref-cycle` sources | Same. `gdscript_analyzer.cpp` 4742-4747 / 4755-4760 / 4822-4827; `modules/gdscript/gdscript_cache.h` 47-53 at all three | `class-ref-cycle`, `dependency-cycle` |
| A cycle of `extends` is a compile error. | `class-ref-cycle` and `dependency-cycle` sources, the resolver's loop guards | Same. `gdscript_analyzer.cpp` 611 / 613 / 645. 4.8 adds the same error for an inner class that names itself (579, 622). | `dependency-cycle` |
| A singleton autoload must be a `.gd` file to be a base. | `src/graph/resolver/mod.rs` `resolve_class` | Same. `gdscript_analyzer.cpp` 495-499 / 497-501 / 506-510 | resolver |
| A singleton autoload's path is a resolved path, even when `project.godot` holds a `uid://`. | `src/graph/resolver/mod.rs` line 226 | Same. `core/config/project_settings.cpp` 1511 / 1518 / 1565 (`ResourceUID::ensure_path`) | resolver |
| A relative `extends "<path>"` joins the script's folder. | SPEC.md relative paths | Same. `gdscript_analyzer.cpp` 436-438 / 438-440 / 440-442 | resolver |
| `extends "<path>"` must name a `.gd` file. | `src/graph/resolver/mod.rs` `resolve`, which resolves the string like a `preload` path and follows `uid://` | **Differs at 4.8.** 4.8-rc2 tests the extension of the written path before it loads (`gdscript_analyzer.cpp` lines 443-446). `uid://...` has no extension, so 4.8 rejects `extends "uid://..."` with `"uid://..." is not a GDScript.` 4.6 and 4.7 pass the string to `GDScriptCache::get_parser`, and `FileAccess::fix_path` turns the uid into a path (`core/io/file_access.cpp` 261-264 / 262-265 / 262-265). | resolver: no `extends` dependency from a uid at 4.8 |
| A global class that isn't GDScript, or a class that extends one of its own inner classes, can't be a base. | resolver treats such a base as unresolved | **New errors at 4.8** (`gdscript_analyzer.cpp` 4.8-rc2 lines 480-485, 543-544, 579-584, 622-627). 4.7 already failed to compile most of these, with other messages. | none |
| Tokens, keywords, annotations and the parser's rule table | `src/script/` | Same after whitespace is stripped: `gdscript_tokenizer.h` token enum, the 40 `KEYWORD` entries in `gdscript_tokenizer.cpp`, the 30 `register_annotation` calls and the `rules[]` table in `gdscript_parser.cpp`. Detail belongs to #250. | script parser |

SPEC.md's "Unresolved names" decision lists two readings that differ from Godot 4.7: an enclosing class's members resolving inside an inner class, and a sibling inner class as a base. 4.8's change removes only the class itself from the candidate bases (`script_classes.erase(p_class)`, line 544). Siblings are still candidates, and member lookup didn't change, so both readings differ from 4.8 the same way.

## What it means for the map

- 4.6 stays in on this axis. Supporting it adds only line numbers to the citations.
- 4.8 needs two version checks in code, both outside the rules: the resolver drops a `uid://` `extends` at 4.8, and the scene parser reports a nameless `[node]` at 4.8. [#254](https://github.com/TeKrop/gdarch/issues/254) decides how such checks sit in the code.
- The rest of the citations can name one tag and say the behavior holds at all three. [#179](https://github.com/TeKrop/gdarch/issues/179) lists that choice under "Not yet specified".
- One gap holds at every version: a `[connection]` without one of its four fields makes Godot reject the scene, and gdarch skips it with no warning.
