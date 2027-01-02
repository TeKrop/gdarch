---
tags:
  - Reference
  - Coupling
  - strict
---

# `unused-file`

gdarch found no way for the game to reach this file, tests aside. It probably never runs, but you still read it and keep it working.

Flags a project file that nothing reaches from a root. A file that no
root reaches never runs, but the team still reads it, keeps it working
and finds it in searches.

The roots are the files Godot loads with no project file using them:
the main scene, the autoloads, every `res://` or `uid://` path that
`project.godot` or an `.import` file writes, `default_bus_layout.tres`
when no setting names the bus layout, and every file under `addons/`,
where Godot finds editor plugins. The files that `entries` matches are
roots too. From the roots, gdarch follows every dependency, the scene
factory's included, every `ext_resource` of a scene or resource, and
every `res://` or `uid://` path a file writes, such as the argument of
`change_scene_to_file()` or an `@export_file` value. A group of files
that use only each other is flagged, file by file.

A test doesn't count as a user: the files that the top-level
`test-files` lists are no roots, so a file that only a test uses is
flagged. The rule never flags a test file itself.

A path that a script builds at run time, as in `load(folder + name)`,
reaches nothing, and the summary counts it as unresolved. List the
files it loads in `entries`, along with scripts you run by hand, such
as an `EditorScript` or a script for `godot --script`. The rule passes
when the main scene names no project file and `entries` is empty, as
in an addon project, whatever `test-files` lists.

For example, `old_menu.gd`, which no scene attaches and no file loads,
is flagged. `level.tscn`, which `main.gd` opens with
`change_scene_to_file("res://level.tscn")`, passes.

## How to fix

A test doesn't count as a user. If the game doesn't use the file, delete it, with its test if it has one. If you run the file by hand, or the game builds its path at run time, as in `load(folder + name)`, add the file or its folder to `entries`. If it is a test or a test helper, add it or its folder to the top-level `test-files`.

Below, `old_menu.gd` is a menu script that no scene attaches any more. After the fix, it is gone, and `main.gd` still opens the level.

### :lucide-circle-x:{ .fix-before } Before

`old_menu.gd`:

```gdscript
extends Control


func _on_play_pressed() -> void:
	get_tree().change_scene_to_file("res://level.tscn")
```

### :lucide-circle-check:{ .fix-after } After

`main.gd`:

```gdscript
extends Control


func _on_play_pressed() -> void:
	get_tree().change_scene_to_file("res://level.tscn")
```

## Why

Godot keeps and exports every file in the project, used or not. Its Orphan Resource Explorer lists a file only when no other file depends on it, so two dead files that use each other never show up. Knip, which finds unused files in JavaScript projects, starts from entry files instead and calls a file unused when no entry reaches it. gdarch does the same from Godot's roots. A path built at run time reaches nothing, so the rule sits in `strict` at `warn`.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `entries` | `[]` | Project-relative globs of more roots, in the gitignore syntax of the top-level `exclude`, anchored at the project root. A directory stands for every file below it. A glob that matches no project file is a config error. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.unused-file]
level = "warn"
entries = []
```

## Presets

Family: coupling. Added in gdarch 0.2.1.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry keyed by the rule ID, at the file.

## Sources

- Verified: [Knip, How Knip works](https://knip.dev/explanations/how-knip-works). About JavaScript and TypeScript projects, not Godot. gdarch's roots stand for Knip's entry files.

  > a file is unused when no entry reaches it

- Loose: [Godot, Source of the Orphan Resource Explorer](https://github.com/godotengine/godot/blob/4.8-stable/editor/file_system/dependency_editor.cpp#L1140-L1152). It checks incoming references only and has no roots, so it misses files that use only each other. At 4.7-stable the same code is at lines 1119-1131.

  > The explorer lists every file whose path no file's dependencies hold.
