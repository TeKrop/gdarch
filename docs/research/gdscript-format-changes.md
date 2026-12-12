# GDScript and scene format changes from Godot 4.6 to 4.8

Ticket: [#250](https://github.com/TeKrop/gdarch/issues/250), part of map [#179](https://github.com/TeKrop/gdarch/issues/179). Researched 2026-12-05 against `4.6-stable`, `4.7-stable` and commit [`5ba7e0ac`](https://github.com/godotengine/godot/commit/5ba7e0ac415f3c73859c42241a0c4c174f7d29a1), the commit the [`4.8-rc2` build](https://github.com/godotengine/godot-builds/releases/tag/4.8-rc2) names. `godotengine/godot` has no 4.8 tag yet, so every 4.8 citation below points at rc2 and needs a re-check at `4.8-stable`.

## Answer

Between 4.6 and 4.8-rc2, nothing in GDScript's grammar or in the `.tscn`, `.tres`, `.import`, `.uid` and `project.godot` formats changes in a way that makes gdarch reject or misread a file. Only one change could make gdarch report a false error. 4.8 moves its identifier tables from Unicode 17 to Unicode 18, which grows the `XID_Start` table by 11 ranges and the `XID_Continue` table by 15. The `gdsyntax` crate that gdarch used until [#281](https://github.com/TeKrop/gdarch/issues/281) (0.1.6) was generated from Godot 4.7.2, so a 4.8 script that named a variable with one of the new characters got a syntax error from gdarch. The fix belonged in `gdsyntax`, not gdarch, and the case is rare. Since #281, gdarch uses `gdsyntax` 0.3.0, which takes its tables from `4.8-stable` and closes the gap.

The rest:

- The GDScript keyword table, the 36 registered annotations, the expression rule table and the set of tokens the statement parser switches on are the same in all three versions.
- `FORMAT_VERSION` stays 4 and `CONFIG_VERSION` stays 5.
- 4.7 adds a few rules for scripts that are errors, not syntax: `class_name` in a built-in script, an override that inherits a typed return. 4.8 adds one: a class can't extend its own inner class. gdarch never parses built-in script code and runs no type analysis, so none of these reach it.
- 4.8 writes an inline `Object(...)` value across several lines, and drops the trailing newline after `)`. gdarch's reader already accepts newlines inside a value.
- 4.8 treats a `[node]` header with no `name` as a corrupt file. gdarch already skips such a node.
- 4.8 makes a standalone string a "standalone expression" warning, but still parses it. gdarch reports no Godot warnings, so nothing changes.
- Text-scene metadata (GH-121920) was merged for the 4.8 betas and reverted by GH-126014 before rc2, so it is not part of 4.8.

For the map: nothing in syntax or file formats forks 4.6 from 4.7. The only 4.6 differences, a tab counting as 4 columns in error positions and Unicode 16 identifier tables, can't make gdarch report a false error on a 4.6 project.

## Method

The GitHub compare API caps its file list at 300, so it can't list every change between two tags. I downloaded the files below at each of the three refs and diffed them:

- `modules/gdscript/gdscript_tokenizer.{h,cpp}`, `gdscript_parser.{h,cpp}`, `gdscript_warning.h`
- `scene/resources/resource_format_text.{h,cpp}`, `scene/resources/packed_scene.cpp`
- `core/variant/variant_parser.cpp`, `core/io/config_file.cpp`
- `core/config/project_settings.{h,cpp}`, `editor/register_editor_types.cpp`, `editor/file_system/editor_paths.cpp`
- `core/io/resource_importer.cpp`, `core/io/resource_uid.cpp`, `editor/file_system/editor_file_system.cpp`
- `core/string/char_range.inc` (4.6) and `core/string/char_range.cpp` (4.7 and later)

I also read the [4.7 release page](https://godotengine.org/releases/4.7/), the [4.8 beta 1](https://godotengine.org/article/dev-snapshot-godot-4-8-beta-1/), [RC 1](https://godotengine.org/article/release-candidate-godot-4-8-rc-1/) and [RC 2](https://godotengine.org/article/release-candidate-godot-4-8-rc-2/) posts, and the [4.7](https://docs.godotengine.org/en/4.7/tutorials/migrating/upgrading_to_godot_4.7.html) and [4.8](https://docs.godotengine.org/en/latest/tutorials/migrating/upgrading_to_godot_4.8.html) upgrade guides. None of them lists a GDScript grammar change or a scene format change. Where a post and the source disagree, the source wins. For example, the beta 1 post lists GH-121833 as "Disallow strings as comments", but the rc2 parser still accepts them and only warns.

A smaller set of checks ran on gdarch itself: reading `src/text.rs`, `src/scene/mod.rs`, `src/project.rs` and `src/script/mod.rs` at `main` (0.1.1), reading the `gdsyntax` 0.1.6 sources, and running a release build of `main` on a small probe project. The probe had a scene with a BOM and a 4.8-style multi-line `Object(...)` value, and an `.import` file with a multi-line `metadata=` dictionary. gdarch reported `unparsed: 0` and `unresolved: 0`, and the scene's `uid://` reference resolved through the `.import` file.

## GDScript

gdarch doesn't parse GDScript itself. `src/script/mod.rs` calls `gdsyntax::parse_bytes`. At research time gdarch used `gdsyntax` 0.1.6, whose `godot.toml` says it is translated from `4.7.2-stable`. Since [#281](https://github.com/TeKrop/gdarch/issues/281), gdarch uses `gdsyntax` 0.3.0, whose `godot.toml` pins `tag = "4.8-stable"`. It has no Godot version switch, so it always parses as 4.8.

### Unchanged in all three versions

- Keywords: the `KEYWORDS` macro lists the same words, from `as` to `TAU` (`gdscript_tokenizer.cpp`, 4.6-stable lines 486-549, 4.7-stable and rc2 lines 486-546). 4.7 only reformats the macro's line continuations.
- Annotations: the same 36 `register_annotation` calls, from `@tool` to `@rpc`, with the same arguments and targets (`gdscript_parser.cpp`, 4.6-stable lines 149-190, 4.7-stable and rc2 lines 146-187).
- Expressions: the `static ParseRule rules[]` table is the same line for line (`gdscript_parser.cpp`, 4.6-stable line 4206, 4.7-stable line 4250, rc2 line 4254).
- Statements: the parser switches on the same set of `case GDScriptTokenizer::Token::` values in all three files.
- Error messages: the set of parser error strings is the same, apart from the two lines covered below.

### Changes

| Change | Version | Source | Effect on gdarch |
| --- | --- | --- | --- |
| A tab inside a line counts as 1 column in token positions, no longer as `tab_size` | 4.7 | `gdscript_tokenizer.cpp`, 4.6-stable lines 1171 and 1318 removed. 4.7-stable line 1167 keeps `tab_size` for indentation only | None. gdarch reports its own character columns. `gdsyntax` already counts like 4.7 (`TAB_SIZE` is used for indentation only). |
| `class_name` in a built-in script is an error | 4.7 | `gdscript_parser.cpp`, 4.7-stable lines 999-1001 | None. gdarch stores `script/source` (`SubResource::source`) but never passes it to `gdsyntax` (`src/scene/mod.rs`, `property`: "A built-in script's code holds none"). |
| An override inherits its parent's typed return (GH-115763) | 4.7 | Analyzer. Listed in the 4.7 upgrade guide | None. It's an analyzer error, not syntax, and gdarch runs no analyzer. |
| New warning `CONFUSABLE_TEMPORARY_MODIFICATION` | 4.7 | `gdscript_warning.h`, 4.7-stable line 90 | None. A warning name only appears as a string argument to `@warning_ignore`, which `gdsyntax` doesn't check. |
| Identifier tables move from Unicode 16 to 17 | 4.7 | `core/string/char_range.inc`, 4.6-stable line 38. `char_range.cpp`, 4.7-stable line 36 | None. `gdsyntax` uses the 4.7.2 (Unicode 17) tables, which are a superset of Unicode 16, since Unicode never removes a character from `XID_Start` or `XID_Continue`. |
| Identifier tables move from Unicode 17 to 18 | 4.8 | `char_range.cpp`, rc2 line 36. `xid_start_size` goes from 692 to 703 and `xid_continue_size` from 806 to 821 (4.7-stable lines 38 and 734, rc2 lines 38 and 745). For example, U+0558 and U+058B-058C become identifier characters | **Fixed** in [#281](https://github.com/TeKrop/gdarch/issues/281): `gdsyntax` 0.3.0 has the Unicode 18 tables. Before that, `gdsyntax` 0.1.6 had `(0x559, 0x559)` where rc2 has `{ 0x558, 0x559 }`, and had no `0x58b` range, so a 4.8 identifier with a new character was a false syntax error. Since `gdsyntax` has no version switch, a 4.7 project that uses such an identifier now gets no parse error from gdarch, though Godot 4.7 rejects it. That missed error is the accepted trade-off. |
| A standalone string is a `STANDALONE_EXPRESSION` warning, and is still accepted (GH-121833) | 4.8 | `parse_standalone_string`, `gdscript_parser.cpp`, rc2 lines 3917-3929. The warning is at line 3922. The statement-level exemption at 4.7-stable line 2178 is gone | None. The grammar is the same, and gdarch doesn't report Godot warnings. |
| A class can't extend its own inner class (GH-121171) | 4.8 | Analyzer test `analyzer/errors/inner_base.gd` at rc2. Listed in the 4.8 upgrade guide | None. Analyzer error, and such a script can't load in 4.8. |
| New warning `ONREADY_WITH_CAST` | 4.8 | `gdscript_warning.h`, rc2 line 95 | None, same as the 4.7 warning. |
| `Expected ":" after "for" condition.` adds `found "X" instead` | 4.8 | `gdscript_parser.cpp`, rc2 `parse_for`, `parse_if`, `parse_while` | The message and its position change, the grammar doesn't. 4.7 says `Expected ":" after "if" condition.` on the condition's last token (`gdscript_parser.cpp`, 4.7-stable lines 238-242, 606-611 and 2371). 4.8 says `Expected ":" after "if" condition, found "Newline" instead.` on the token after it (4.8-stable line 2394). Since [#281](https://github.com/TeKrop/gdarch/issues/281), `gdsyntax` 0.3.0 gives 4.8's message and position at every version. The maintainer chose this. |

The rest of the parser diff is refactoring: `Vector` becomes `LocalVector`, `datatype` fields are renamed, error positions gain an end line and column, and completion contexts are added. None of it changes what parses.

## Text scenes and resources

gdarch reads `.tscn`, `.tres` and `project.godot` with its own reader, `src/text.rs`.

| Change | Version | Source | Effect on gdarch |
| --- | --- | --- | --- |
| The loader skips a UTF-8 BOM | 4.7 | `resource_format_text.cpp`, 4.7-stable lines 1127-1136 | Handled. `text::decode` strips it (`src/text.rs` line 8, through `model::without_bom`). In 4.6 a BOM breaks the header, so 4.6 projects won't have one. |
| An inline `Object(...)` value is written with a newline after the class name and between properties, and no newline after `)` (GH-92102) | 4.8 | `variant_parser.cpp`, 4.7-stable line 2215, rc2 lines 2085-2109. `resource_format_text.cpp` passes `p_pretty_print = true` (rc2 line 1941 and the other `write_to_string` calls) | Handled. `Cursor::items` calls `skip_blank`, which skips newlines, between items. The probe parsed. |
| A `[node]` header with no `name` is `ERR_FILE_CORRUPT` | 4.8 | `resource_format_text.cpp`, rc2 lines 201-206. 4.7-stable line 202 accepted it silently | Handled the same way. `Extractor::node` (`src/scene/mod.rs`) returns without the node when `name` is missing. |
| Typed arrays and dictionaries are written through one helper, `write_container_type` | 4.8 | `variant_parser.cpp`, rc2 lines 2362-2386 | None. The output is the same `Array[T]([...])` and `Dictionary[K, V]({...})` text. |
| Metadata in text scenes (GH-121920), then reverted (GH-126014) | 4.8 beta, gone in rc2 | The rc2 `resource_format_text.cpp` diff from 4.7 has no metadata handling | None. A beta-saved scene that used it needs the data removed before rc2 loads it, as the RC 2 post says. |

These stay the same in all three versions: `FORMAT_VERSION = 4` (`resource_format_text.h` line 46), the section tags the loader accepts, the `[ext_resource]` keys (`path`, `type`, `id`, `uid`), the node IDs 4.6 added (`unique_id` and the `*_id_path` keys), and the set of Variant constructor names `VariantParser::parse_value` accepts. The `packed_scene.cpp` changes in 4.8 are about instancing at run time: local-to-scene resources inside arrays, and deferred node paths in inherited scenes. They don't touch the file format.

## `.import` and `.uid` files

| Change | Version | Source | Effect on gdarch |
| --- | --- | --- | --- |
| `metadata=` and `generator_parameters=` are written by `VariantWriter::write_to_string(..., true)` instead of `get_construct_string()` | 4.8 | `editor_file_system.cpp`, 4.7-stable line 2978, rc2 lines 2982-2991 | None. The value is the same Variant text, and the `[remap]` `uid=` and `path=` lines and the `[deps]` `source_file=` line are written as before. The probe's multi-line `metadata=` parsed and its uid resolved. |

4.7 and 4.8 change how the editor's UID cache is stored in memory and on disk (`resource_uid.cpp`), but that cache lives in the project data folder, which gdarch doesn't read. The `.uid` file holds one `uid://` line in every version.

## `project.godot`

gdarch reads five things from `project.godot` (`src/project.rs`): `[autoload]`, `[global_group]`, `application/run/main_scene`, `application/config/use_hidden_project_data_directory` and `editor/script/templates_search_path`. All five keep their names and meaning:

- `autoload/` and `global_group/`: `project_settings.cpp`, 4.6-stable lines 296-301, 4.7-stable lines 301-306, rc2 lines 305-310.
- `application/run/main_scene`: 4.6-stable line 1689, 4.7-stable line 1696, rc2 line 1743.
- `application/config/use_hidden_project_data_directory`: 4.6-stable lines 879 and 1694, 4.7-stable lines 885 and 1701, rc2 lines 901 and 1748.
- `editor/script/templates_search_path`: `editor/register_editor_types.cpp`, 4.6-stable line 286, 4.7-stable line 298, rc2 line 302.

`CONFIG_VERSION` is 5 in all three (`project_settings.h`, 4.6-stable line 160, 4.7-stable line 161, rc2 line 164). 4.8 moves one project setting into the editor settings, `editor/script/search_in_file_extensions` (`project_settings.cpp`, rc2 line 653), but gdarch doesn't read it. The other new keys in 4.7 and 4.8 are engine settings with defaults, and gdarch ignores keys it doesn't know.

`application/config/features` is still where the editor writes the project's Godot version (for example `PackedStringArray("4.7", "Forward Plus")`), in all three versions (`project_settings.cpp`, 4.6-stable line 1846). gdarch doesn't read it today, as the map notes.

## Follow-ups

- ~~Bump `gdsyntax` when it syncs to 4.8 (Unicode 18).~~ Done in [#281](https://github.com/TeKrop/gdarch/issues/281) with `gdsyntax` 0.3.0.
- Re-check every rc2 citation here at `4.8-stable`.
