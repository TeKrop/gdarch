# `allowed-autoloads`

Flags an autoload in `project.godot` whose name isn't in `allow`.
Every autoload is global state that any file can reach, so this rule
keeps the set to the ones the team agreed on.

The rule is in no preset, because its empty default `allow` would
flag every autoload. Turn it on in `[rules]` with the list. The
violation sits on the autoload's line in `project.godot`.

In the fixture further down, `allow` lists `Events`, so the `Events`
autoload passes and the `Sound` autoload is flagged.

## How to fix

If the team agrees that the autoload stays, add its name to `allow`. Otherwise make it a node that the scene owns, and pass it to the nodes that use it through an [exported node reference](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html#nodes). The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html) page explains when a node is the better choice.

Below, `player.gd` plays its jump sound through the `Sound` autoload. After the fix, `project.godot` declares no autoload, `level.tscn` holds a `Sound` node, and the `Player` node gets it through its exported `sound` property.

Before, from `tests/fixtures/allowed-autoloads-fix/before/`:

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

After, from `tests/fixtures/allowed-autoloads-fix/after/`:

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

## Fixture

From the fixture project `tests/fixtures/allowed-autoloads/`.

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules]
allowed-autoloads = { level = "error", allow = ["Events"] }
```

`project.godot`:

```ini
; Engine configuration file.

config_version=5

[application]

config/name="allowed-autoloads"

[autoload]

Events="*res://events.gd"
Sound="*res://sound.gd"
```

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `allow` | `[]` | The autoload names `project.godot` may declare. |

## Presets

Family: coupling. Added in gdarch 0.1.0.

The rule is in no preset.

With no config, the rule's level is `off`.

## Baseline

One entry keyed by the autoload name, at `project.godot`.

## Sources

- Loose: [Godot 4.7 docs, Autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html). Verified on avoiding global state. The page proposes no allow list.

  > Godot offers many ways to avoid global state thanks to the node tree and signals.
