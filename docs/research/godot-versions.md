# Godot's supported versions and the `config/features` key

Ticket: [#247](https://github.com/TeKrop/gdarch/issues/247), under map [#179](https://github.com/TeKrop/gdarch/issues/179). Researched 2026-12-05 against Godot `4.6-stable`, `4.7-stable` and `4.8-rc2`. The `4.8-rc2` release in `godotengine/godot-builds` (published 2026-12-04) says it was built from commit `5ba7e0ac415f3c73859c42241a0c4c174f7d29a1`, shortened below to `5ba7e0a`. Every `5ba7e0a` citation needs a re-check at `4.8-stable` before SPEC.md relies on it.

## Answer

Today Godot 4.7 and 4.6 have full support, 4.5 has partial support (security and platform fixes only), and 4.4 and older 4.x releases are end of life. The release policy page gives no end-of-life date for 4.5 or 4.6. Its only rule is a minimum: a release is supported "at least until the next stable version is released and has received its first patch update", then on a best-effort basis. That minimum ran out for 4.6 when 4.7.1 shipped on 2026-07-14, so 4.6 is on best effort now.

At the next gdarch release, which will most likely follow 4.8-stable, 4.8 and 4.7 will have full support. Going by the last two minor releases, 4.6 will drop to partial and 4.5 to end of life within a few months of 4.8-stable. That is a projection from the page's edit history, not a published date.

The engine writes `config/features` in the `[application]` section of `project.godot`. Its value is a sorted `PackedStringArray` that always holds the major and minor version as a bare string, such as `"4.7"`. The code is the same at `4.6-stable`, `4.7-stable` and `5ba7e0a`, and the rc2 build writes `"4.8"`, never `"4.8-rc2"`. A typical line:

```ini
config/features=PackedStringArray("4.7", "Forward Plus")
```

The version records the editor that last saved `project.godot`, not the editor that created the project. Every editor save drops any other minor version and adds its own. A project without the key is a Godot 3 project (it also has `config_version=4`), or a hand-written file. Every one of gdarch's 80 fixture projects is hand-written and has no key.

## 1. Release support

Source: [`about/release_policy.rst`](https://github.com/godotengine/godot-docs/blob/798c94adaa/about/release_policy.rst) on `godot-docs` `master` at commit `798c94adaa` (2026-11-22). The support table is lines 106 to 153. The rule quoted above is lines 100 to 103.

| Godot version | Released | Support level on the page | Newest patch (godot-builds) |
|---|---|---|---|
| 4.8 | Q4 2026 (estimate) | Development | `4.8-rc2`, 2026-12-04 |
| 4.7 | June 2026 | Full: bug, security and platform fixes | `4.7.2-stable`, 2026-08-18 |
| 4.6 | January 2026 | Full: bug, security and platform fixes | `4.6.3-stable`, 2026-05-20 |
| 4.5 | September 2025 | Partial: security and platform fixes only | `4.5.2-stable`, 2026-03-19 |
| 4.4 | March 2025 | End of life (last update 4.4.1) | |

The page has no end-of-life dates. It labels each end-of-life release by its last patch instead, so the newest patch column is the closest thing to a date. 4.6 has had no patch for six and a half months while it is labelled full support.

The page's git history shows when the levels change:

- `08f524c79b` (2025-10-23), about two weeks after 4.5 shipped: 4.4 to partial, 4.3 to end of life.
- `00873c99a2` (2026-03-19), about two months after 4.6 shipped: 4.5 to partial, 4.4 to end of life.
- `44e7c877c5` (2026-06-18), the day 4.7 shipped: it added the 4.7 row and changed no other level. No later commit moved 4.6 or 4.5.

The two commits after that, `0a0e061236` (2026-11-20, "new backwards compatibility policy") and `798c94adaa` (link fixes), reworded the prose but left the table alone.

So the pattern of one step down per minor release stopped at 4.7. 4.5 has been partial for nine months and is not end of life, which corrects the map's "4.5 reaches end of life soon". Both moves will probably happen together after 4.8-stable, but nothing on the page commits to it.

## 2. Where the engine writes `config/features`

The full setting name is `application/config/features`. The engine declares it internal, with an empty default:

| What | `4.6-stable` | `4.7-stable` | `5ba7e0a` |
|---|---|---|---|
| `GLOBAL_DEF_INTERNAL("application/config/features", PackedStringArray())` in `core/config/project_settings.cpp` | 1846 | 1857 | 1910 |

Two code paths write it. Both are editor code, so a running game or an export template never rewrites it.

1. **A new project.** The project manager's create dialog starts from `ProjectSettings::get_required_features()`, appends the renderer name (`"Forward Plus"`, `"Mobile"` or `"GL Compatibility"`), sorts the list and passes it as an initial setting. See `editor/project_manager/project_dialog.cpp`, lines 566 to 591 at `4.6-stable`, 570 to 595 at `4.7-stable` and 573 to 598 at `5ba7e0a`.
2. **Every save of `project.godot`.** `ProjectSettings::save()` calls `save_custom()` (`project_settings.cpp` line 1062 at `4.6-stable`, 1069 at `4.7-stable`, 1085 at `5ba7e0a`). Under `#ifdef TOOLS_ENABLED`, `save_custom()` reads the current list. When the list is empty, it starts from the required features. It then adds the renderer, adds or removes `"C#"` depending on whether a `.csproj` exists, trims the list through `_trim_to_supported_features()`, and writes it back. See lines 1215 to 1241 at `4.6-stable`, 1222 to 1248 at `4.7-stable` and 1238 to 1264 at `5ba7e0a`.

`save_custom()` writes `[application]` and then `config/features=` followed by the value from `VariantWriter`. A `PackedStringArray` comes out as `PackedStringArray("a", "b")`, each item a quoted, C-escaped string separated by `, `. See `core/variant/variant_parser.cpp` line 2480 at `4.6-stable`, 2481 at `4.7-stable` and 2278 at `5ba7e0a`.

`save_custom()` can also write a top-level `custom_features="..."` line before the first section (`project_settings.cpp` line 1156 at `4.6-stable`, 1163 at `4.7-stable`, 1179 at `5ba7e0a`). That line is a different key for export presets. It does not hold the version.

## 3. What the value holds

`get_required_features()` returns `GODOT_VERSION_BRANCH`, plus `"Double Precision"` in a double-precision build:

| What | `4.6-stable` | `4.7-stable` | `5ba7e0a` |
|---|---|---|---|
| `get_required_features()` in `project_settings.cpp` | 76 to 83 | 81 to 88 | 81 to 88 |
| `_get_supported_features()` in `project_settings.cpp` | 86 to 111 | 91 to 116 | 91 to 120 |
| `_trim_to_supported_features()` in `project_settings.cpp` | 131 to 149 | 136 to 154 | 140 to 158 |
| `#define GODOT_VERSION_BRANCH _MKSTR(GODOT_VERSION_MAJOR) "." _MKSTR(GODOT_VERSION_MINOR)` in `core/version.h` | 50 | 48 | 48 |
| `minor =` in `version.py` (line 4) | `6` | `7` | `8` (`status = "rc"`) |

`GODOT_VERSION_BRANCH` is major and minor only, so the rc2 build writes `"4.8"`. The status (`rc`) and patch never enter the required features.

`_get_supported_features()` adds the renderer names, `"C#"` in a Mono build, `"LibGodot"` in a LibGodot build, and three version strings: `GODOT_VERSION_BRANCH "." GODOT_VERSION_PATCH` (such as `"4.7.2"`), `GODOT_VERSION_FULL_CONFIG` and `GODOT_VERSION_FULL_BUILD`. A comment there says the engine never adds those three itself. A user can add one by hand to pin a patch or build. The only difference between the three refs is in this function: at `5ba7e0a` the renderer names sit behind `FORWARD_RD_ENABLED` and `MOBILE_RD_ENABLED` instead of one `RD_ENABLED`.

`_trim_to_supported_features()` removes every item the running build does not support, adds the missing required features, and sorts the result. This is why the version tracks the last editor that saved the file. When a 4.7 editor saves a project whose list holds `"4.6"`, `"4.6"` is not a supported feature of that build, so the editor drops it and adds `"4.7"`. A pinned `"4.6.3"` goes the same way. The sort puts the version first in practice, since digits sort before letters, but a reader should not rely on the position.

## 4. How the engine itself reads the version

The engine has two readers, and they disagree on what counts as a version.

The project loader, in `ProjectSettings::_load_settings_text_or_binary()` under `#ifndef DISABLE_DEPRECATED`, takes the first item that contains a `.` and splits into exactly two parts on `.`. It parses those as major and minor. When the version is 4.x with a minor below 6, it turns on `animation/compatibility/default_parent_skeleton_in_mesh_instance_3d`. See `project_settings.cpp` lines 1003 to 1018 at `4.6-stable`, 1009 to 1024 at `4.7-stable` and 1025 to 1040 at `5ba7e0a`. The comment says "projects created before 4.6". The code checks the version of the last save, so the source wins over the comment: a project created in 4.5 and saved once in 4.6 no longer gets the compatibility setting.

The project manager uses `ProjectList::project_feature_looks_like_version()`: the item contains a `.` and its first three characters are numeric (`editor/project_manager/project_list.cpp` line 493 at `4.6-stable`, 594 at `4.7-stable`, 640 at `5ba7e0a`). That test also accepts a pinned `"4.7.2"`. The project manager reads the key with `ConfigFile::get_value("application", "config/features", PackedStringArray())` and shows `"?"` when no item looks like a version (line 672 at `4.6-stable`, 773 at `4.7-stable`, 821 at `5ba7e0a`).

The loader's rule, exactly two dot-separated parts, is the safer one for gdarch to copy, because it skips a pinned patch string. #252 decides that.

## 5. Projects without the key

- **Godot 3.** `CONFIG_VERSION` is `4` at `3.6-stable` (`core/project_settings.h` line 150), and `config/features` appears nowhere in `core/project_settings.cpp` there. A Godot 3 project has `config_version=4` and no key. The 4.x project manager labels such a project `"3.x"` (`project_list.cpp` lines 786 to 788 at `4.7-stable`).
- **Godot 4.0 and later.** `CONFIG_VERSION` became `5` at `4.0-stable` (`core/config/project_settings.h` line 147), and the key and `get_required_features()` exist there (`core/config/project_settings.cpp` lines 86 and 1351). `CONFIG_VERSION` is still `5` at `4.6-stable` (line 160), `4.7-stable` (line 161) and `5ba7e0a` (line 164). So `config_version` cannot tell 4.x minors apart. Any project an editor from 4.0 on has saved has the key with a version in it, because `save_custom()` forces the required features into an empty list.
- **Hand-written files.** Godot loads a `project.godot` that has no key and uses the empty default. The project manager shows `"?"` as the version, and the loader's 4.6 compatibility check finds no version and does nothing. The file gains the key on its first editor save. All 80 `project.godot` fixtures under `tests/fixtures/` are of this kind: `config_version=5`, an `[application]` section with `config/name`, and no `config/features`. A file can also hold other values, such as an empty `PackedStringArray()` or a version Godot never shipped. Nothing in Godot rejects them at load time.

## Scope notes for the map

- Reading the version costs the same for 4.6 as for 4.7 and 4.8. The key, its format and both writers are identical at all three refs, apart from the renderer `#ifdef`s.
- 4.6 still has full support on the page, on a best-effort basis. It is likely to drop to partial after 4.8-stable.
- 4.5 is partial, not end of life. That matters only if the map revisits "4.5 and older are out".
- #252 needs a rule for a missing or unparseable key. Otherwise every gdarch fixture counts as an unknown version.
- The engine branches on `minor_version < 6` for one animation setting. It does not touch anything a gdarch rule reads.
