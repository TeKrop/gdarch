---
tags:
  - Reference
  - Signals
  - recommended
  - strict
---

# `signal-bubbling`

Each parent passes this signal on by emitting one of its own. To find where the event starts, you have to open every file on the way.

Flags a signal that bubbles up through two or more parents in a row:
a node re-emits its child's signal, and its own parent re-emits that
one again. The second re-emit is flagged, at the place that makes
its connection: a script, or the `.tscn` file of an editor
connection.

A node re-emits a signal in one of two ways. It connects the child's
signal straight to one of its own signals' `emit`, or it connects it
to a function or lambda whose whole body is one `emit` of its own
signal. Only a signal of a node below it counts: a child, the node
a `$` path names, or the `from` of an editor connection below its
`to`. A script that re-emits the same signal of a child running the
same script, as nested menu items do, is flagged too, since the tree
can nest it any number of times.

```text
# level.gd, the parent of Player
$Player.died.connect(player_died.emit)       # passes, one level up

# main.gd, the parent of Level
$Level.player_died.connect(_on_player_died)  # flagged, a second level

func _on_player_died() -> void:
    game_over.emit()
```

## Diagram

```mermaid
flowchart TB
    accDescr: Main holds Level, which holds Player. Level re-emitting Player's died as player_died passes. Main re-emitting Level's player_died as game_over, a second hop, is flagged.
    main["Main (main.gd)"]:::treeNode
    level["Level (level.gd)"]:::treeNode
    player["Player (player.gd)"]:::treeNode
    main --- level
    level --- player
    player passes1@-->|"died, re-emitted as player_died"| level
    level flagged1@-->|"player_died, re-emitted as game_over (flagged)"| main
```

## How to fix

Connect the signal where it starts. Which way depends on where the emitter and the listener sit.

When they sit in one scene, or in a scene and a scene it instances directly, the listener connects to the emitter itself, in the editor or through a node path. An event bus there would be flagged by [`local-bus-signal`](local-bus-signal.md) under `strict`. With Main, Level and Player all in `main.tscn`, `main.gd` connects to the player, and `level.gd` re-emits nothing:

```gdscript
# main.gd
func _ready() -> void:
	$Level/Player.died.connect(game_over.emit)
```

A deep path reads better as a [scene unique name](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html): `%Player.died.connect(game_over.emit)` counts as one segment for [`long-node-path`](long-node-path.md), and the scene root looking up its own descendant isn't flagged by [`foreign-node-access`](foreign-node-access.md). An `@export var player: Player` set in the scene works too.

When they sit further apart, declare the signal in an event bus [autoload](https://docs.godotengine.org/en/4.8/tutorials/scripting/singletons_autoload.html) that both reach. Below, `player.tscn` sits in `level.tscn`, which sits in `main.tscn`, so `main.tscn` doesn't instance the player directly. `level.gd` re-emits the player's `died`, and `main.gd` re-emits it again. After the fix, `player.gd` emits `player_died` on the `Events` autoload, and `main.gd` connects to it there.

### :lucide-circle-x:{ .fix-before } Before

`player.gd`:

```gdscript
extends CharacterBody2D

signal died


func take_hit() -> void:
	died.emit()
```

`level.gd`:

```gdscript
extends Node2D

signal player_died


func _ready() -> void:
	$Player.died.connect(player_died.emit)
```

`main.gd`:

```gdscript
extends Node

signal game_over


func _ready() -> void:
	$Level.player_died.connect(_on_player_died)


func _on_player_died() -> void:
	game_over.emit()
```

### :lucide-circle-check:{ .fix-after } After

`events.gd`:

```gdscript
extends Node

signal player_died
```

`player.gd`:

```gdscript
extends CharacterBody2D


func take_hit() -> void:
	Events.player_died.emit()
```

`level.gd`:

```gdscript
extends Node2D
```

`main.gd`:

```gdscript
extends Node


func _ready() -> void:
	Events.player_died.connect(_on_player_died)


func _on_player_died() -> void:
	get_tree().reload_current_scene()
```

## Why

Godot lets any node connect a child's signal and emit its own in turn, so a signal can climb the tree one parent at a time. Each step is one more connection and one more file to open to find where the event starts. GDQuest's guide on signals advises against bubbling a signal more than once and suggests handing the node a reference or using an event bus instead. gdarch accepts one re-emit, a parent that exposes its child's event as its own, and flags the second.

## Settings

None besides `level`.

```toml
[rules]
signal-bubbling = "error"
```

## Presets

Family: signals. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per second re-emit, keyed by the name of the child's signal it connects to, such as `player_died` in `$Level.player_died.connect(game_over.emit)`.

## Sources

- Verified: [GDQuest, Best practices with Godot signals](https://www.gdquest.com/library/signals_good_practices/). The page gives no number of re-emits. Its next guideline avoids signals that need "more than two or three steps to connect the source node to its target", and a second re-emit makes three. Checked 2026-11-27.

  > We avoid bubbling signals too many times. That is to say, re-emitting a child's signal from its parent or owner.
