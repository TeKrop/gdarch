---
tags:
  - Reference
  - Boundaries
  - strict
---

# `private-member-access`

A leading `_` marks a member as private. The script that declares it can change or remove it without notice, and this code would then break.

Flags `x._name`, a member with a leading `_` read or called on
anything but `self`. The style guide of Godot's scripting language
marks private functions and variables with that `_`, so the script
reaches into code its author may change without notice.

Engine virtual methods such as `_ready` pass, because the engine
declares them with the `_` itself.

```gdscript
player._health -= 10           # flagged
hud._refresh()                 # flagged
get_parent()._score += 1       # flagged
self._health -= 10             # passes
_refresh()                     # passes
super._ready()                 # passes
player.health -= 10            # passes
$Child._ready()                # passes, an engine virtual method
```

The rule never flags a script that the top-level `test-files` lists,
since a test sometimes has to use private members.

## How to fix

Give the owner a public member for what others need: a method, a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html), or a property without the `_`.

Below, `hud.gd` reads the player's private `_health` each frame. After the fix, `player.gd` emits `health_changed` when its health changes, and `hud.gd` connects to it.

### :lucide-circle-x:{ .fix-before } Before

`hud.gd`:

```gdscript
extends Control

@export var player: Player


func _process(_delta: float) -> void:
	%Health.text = str(player._health)
```

`player.gd`:

```gdscript
class_name Player
extends CharacterBody2D

var _health := 100
```

### :lucide-circle-check:{ .fix-after } After

`hud.gd`:

```gdscript
extends Control

@export var player: Player


func _ready() -> void:
	player.health_changed.connect(_on_player_health_changed)


func _on_player_health_changed(health: int) -> void:
	%Health.text = str(health)
```

`player.gd`:

```gdscript
class_name Player
extends CharacterBody2D

signal health_changed(health: int)

var _health := 100


func take_damage(amount: int) -> void:
	_health -= amount
	health_changed.emit(_health)
```

## Why

GDScript has no private members. The leading `_` is a naming convention that the style guide sets, and Godot lets any script read or call such a member. The convention only helps when other scripts keep to it, so gdarch checks it. The member then stays free to change, and the script that owns it decides what others see.

## Settings

None besides `level`.

```toml
[rules]
private-member-access = "warn"
```

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per access, keyed by the access as written with whitespace collapsed.

## Sources

- Loose: [Godot, GDScript style guide](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_styleguide.html#functions-and-variables). Defines the convention only. It says nothing about other scripts.

  > Prepend a single underscore (_) to virtual methods/functions the user must override, private functions, and private variables:

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice). One of its dependency injection techniques, not a rule against private access.

  > Scene controller has a public (non-underscore-prefixed) method for externals to directly call.
