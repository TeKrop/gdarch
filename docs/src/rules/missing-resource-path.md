# `missing-resource-path`

Flags a `res://` or `uid://` path that names no file or folder on
disk, as happens when a file moves outside the Godot editor.

The rule checks:

- a complete `"res://..."` or `"uid://..."` string literal anywhere in
  a `.gd` file, but not a string that `%` or `+` builds a path from;
- every `ext_resource` in a `.tscn` or `.tres` file;
- a complete `res://` or `uid://` string value in a `.tscn` or `.tres`
  property, such as an `@export_file` value;
- the main scene and the autoload paths in `project.godot`.

Any file on disk counts, such as a `.png`, and so does a folder. A
`uid://` counts when a scene's or resource's header, a `.uid` file or
the `[remap]` section of an `.import` file gives it. An
`ext_resource` with a known `uid` passes even when its `path` is
stale, because Godot loads it by uid. One with an unknown `uid` fails
even when its `path` is valid, because Godot then warns on every load.

```gdscript
preload("res://events.gd")           # passes, the file exists
preload("res://sprites/player.png")  # flagged, no file there
load("uid://cvd2m6m1bw3on")          # flagged, no file has that uid
load("res://levels/%s.tscn" % name)  # passes, built with %
load("res://Office.tscn")            # flagged, the file is office.tscn
```

## How to fix

Do every move, rename and delete in Godot's [FileSystem dock](https://docs.godotengine.org/en/4.7/tutorials/scripting/filesystem.html), which updates the references to the file. When a file already moved outside the editor, point each reference at its new path, or at its `uid://`, which keeps working after the next move.

Below, `player.png` moved from `sprites/` to `art/` in a file manager, and `player.gd` still preloads the old path. After the fix, it preloads the new one.

### :lucide-circle-x:{ .fix-before } Before

`player.gd`:

```gdscript
extends Sprite2D


func _ready() -> void:
	texture = preload("res://sprites/player.png")
```

### :lucide-circle-check:{ .fix-after } After

`player.gd`:

```gdscript
extends Sprite2D


func _ready() -> void:
	texture = preload("res://art/player.png")
```

## Why

Godot updates every reference to a file that moves in its FileSystem dock, but not to one moved in a file manager or by `git mv`. The reference then breaks only when Godot loads it, often in a scene nobody opened since. Godot's docs say never to move assets from outside the editor. Since Godot 4.4, a `uid://` reference survives such a move, and a stale uid makes Godot fall back to the path with a warning on every load.

## Settings

None besides `level`.

```toml
[rules]
missing-resource-path = "error"
```

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per path, keyed by the path as written: an `ext_resource`'s `uid` when it has one.

## Sources

- Verified: [Godot, File system](https://docs.godotengine.org/en/4.7/tutorials/scripting/filesystem.html)

  > Never move assets from outside Godot, or dependencies will have to be fixed manually

- Verified: [Godot, UID changes coming to Godot 4.4](https://godotengine.org/article/uid-changes-coming-to-godot-4-4/). About paths written as `res://`, which a `uid://` replaces.

  > these paths will break if files are moved to a different location in the project
