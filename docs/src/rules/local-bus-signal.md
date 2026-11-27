# `local-bus-signal`

Flags a signal of an event bus that only one corner of the project
uses: every script that emits, connects or awaits it sits in one
scene, or in a scene and a scene it instances directly. A script attached in
several scenes counts as being in each. The signal is flagged at its
declaration in the bus.

An event bus is a singleton autoload whose script declares only
signals. A bus signal that no script both emits and connects passes,
and so does one that a script no scene attaches uses.

```text
# door.gd, in door.tscn, which level.tscn instances
Events.door_opened.emit()                         # flagged with the line below

# level.gd, in level.tscn
Events.door_opened.connect(_on_door_opened)

# hud.gd, in hud.tscn, which level.tscn doesn't instance
Events.player_died.connect(_on_player_died)       # passes
```

## How to fix

Declare the signal on the node that emits it, and connect it in the scene that holds both ends, with a [signal connection](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) in the editor or in the scene's script.

Below, `door.gd` emits `door_opened` on the `Events` bus and `level.gd` connects to it, though `level.tscn` instances the door. After the fix, `door.gd` declares `opened`, and `level.gd` connects to `$Door.opened`.

### ❌ Before

`events.gd`:

```gdscript
extends Node

signal door_opened
signal level_finished
```

`door.gd`:

```gdscript
extends Area2D


func open() -> void:
	Events.door_opened.emit()
```

`level.gd`:

```gdscript
extends Node2D


func _ready() -> void:
	Events.door_opened.connect(_on_door_opened)


func _on_door_opened() -> void:
	Events.level_finished.emit()
```

### ✅ After

`events.gd`:

```gdscript
extends Node

signal level_finished
```

`door.gd`:

```gdscript
extends Area2D

signal opened


func open() -> void:
	opened.emit()
```

`level.gd`:

```gdscript
extends Node2D


func _ready() -> void:
	$Door.opened.connect(_on_door_opened)


func _on_door_opened() -> void:
	Events.level_finished.emit()
```

## Why

An event bus autoload lets two nodes far apart in the tree talk without a reference to each other. Every script can reach it, so finding who emits a bus signal means searching the whole project. When the emitter and the listener sit in the same scene, or in a scene and its direct child, the scene can connect them itself, in the editor or in its script, and the connection stays where it is used. GDQuest keeps the bus for the cases with no simpler option. The source doesn't name the scene boundary, so the rule is in `strict` only.

## Settings

None besides `level`.

```toml
[rules]
local-bus-signal = "warn"
```

## Presets

Family: signals. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | warn |

With no config, the rule's level is `off`.

## Baseline

One entry per bus signal, keyed by the signal name.

## Sources

- Loose: [GDQuest, The Events bus singleton](https://www.gdquest.com/tutorial/godot/design-patterns/event-bus-singleton/). The sentence goes on to name node groups and a direct connection in a few steps. The page doesn't say where a scene ends. Checked 2026-11-27.

  > We use it when we don’t have an alternative that is simpler to manage
