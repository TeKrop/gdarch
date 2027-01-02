---
tags:
  - Reference
  - Coupling
  - strict
---

# `allowed-autoloads`

This autoload isn't in the rule's `allow` list. Any script can use and change an autoload, so bugs that involve one are hard to trace.

Flags an autoload in `project.godot` whose name isn't in `allow`.
Every autoload is global state that any file can reach, so this rule
keeps the set to the ones the team agreed on.

The rule is in `strict` at `warn`. Its empty default `allow` flags
every autoload, so on the first run list the autoloads you already
have in `allow`. Each one then becomes a decision the team wrote down.
`recommended` leaves the rule off. The violation sits on the
autoload's line in `project.godot`.

For example, with `allow = ["Events"]`, an `Events` autoload passes
and a `Sound` autoload is flagged.

## How to fix

If the team agrees that the autoload stays, add its name to `allow`. Otherwise make it a node that the scene owns, and pass it to the nodes that use it through an [exported node reference](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes). The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html) page explains when a node is the better choice.

Instead of a global:

| Need | Instead of a global |
|---|---|
| State for one level or screen | A variable on the scene's root, read through `owner` or set on an `@export` |
| Data shared by several scenes | A `Resource` (`.tres`) on an `@export`. Loads of the same path share one instance |
| A service (audio, saves) | Created in a script listed in `wiring-scripts` and passed in, as [`port-only-use`](port-only-use.md) describes |
| Global on purpose | An autoload in `allow`, or a `static var` file in `exclude` |

Loads of one path share an instance because Godot's `ResourceLoader` returns the cached instance for a path it has loaded (`core/io/resource_loader.cpp`, 4.7-stable and 4.8-stable, lines 800-808).

Below, `player.gd` plays its jump sound through the `Sound` autoload. After the fix, `project.godot` declares no autoload, `level.tscn` holds a `Sound` node, and the `Player` node gets it through its exported `sound` property.

### :lucide-circle-x:{ .fix-before } Before

`project.godot`:

```ini
; Engine configuration file.

config_version=5

[application]

config/name="allowed-autoloads-fix"

[autoload]

Sound="*res://sound.gd"
```

`player.gd`:

```gdscript
extends CharacterBody2D

@export var jump_sound: AudioStream


func jump() -> void:
	Sound.play_effect(jump_sound)
```

### :lucide-circle-check:{ .fix-after } After

`project.godot`:

```ini
; Engine configuration file.

config_version=5

[application]

config/name="allowed-autoloads-fix"
```

`sound.gd`:

```gdscript
class_name Sound
extends AudioStreamPlayer


func play_effect(effect: AudioStream) -> void:
	stream = effect
	play()
```

`player.gd`:

```gdscript
extends CharacterBody2D

@export var jump_sound: AudioStream
@export var sound: Sound


func jump() -> void:
	sound.play_effect(jump_sound)
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="Script" path="res://sound.gd" id="1_sound"]
[ext_resource type="Script" path="res://player.gd" id="2_player"]

[node name="Level" type="Node2D"]

[node name="Sound" type="AudioStreamPlayer" parent="."]
script = ExtResource("1_sound")

[node name="Player" type="CharacterBody2D" parent="." node_paths=PackedStringArray("sound")]
script = ExtResource("2_player")
sound = NodePath("../Sound")
```

## Why

Godot lets any project add autoloads, and every script reaches one by name from anywhere. The Godot docs show how a global sound manager makes bugs hard to trace, and point to the node tree and signals instead. They don't propose a list of allowed autoloads. The list is gdarch's way to make each new autoload a reviewed decision.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `allow` | `[]` | The autoload names `project.godot` may declare. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.allowed-autoloads]
level = "warn"
allow = []
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry keyed by the autoload name, at `project.godot`.

## Sources

- Loose: [Godot, Autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html). Verified on avoiding global state: the page lists global state, global access and global resource allocation as the costs of an autoload. It approves an autoload that manages its own data and proposes no allow list.

  > Global access: now that any object can call Sound.play(sound_path) from anywhere, there's no longer an easy way to find the source of a bug.
