---
tags:
  - Reference
  - Signals
  - strict
---

# `local-bus-signal`

Only one scene, or a scene and one inside it, uses this signal. Any script can use an autoload, so finding who does means searching the whole project.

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

## Diagram

```mermaid
flowchart TB
    accDescr: The autoload Events sits outside main.tscn. Inside main.tscn, Level holds Door and Player, and Hud sits beside Level. Door emits door_opened on Events and Level connects to it, which is flagged, since both are in level.tscn. Player emits player_died and Hud connects to it, across scenes, which passes.
    events["Events (events.gd), autoload"]:::script
    subgraph mainScene["main.tscn"]
        main["Main"]:::treeNode
        subgraph levelScene["level.tscn"]
            level["Level (level.gd)"]:::treeNode
            subgraph doorScene["door.tscn"]
                door["Door (door.gd)"]:::treeNode
            end
            subgraph playerScene["player.tscn"]
                player["Player (player.gd)"]:::treeNode
            end
        end
        subgraph hudScene["hud.tscn"]
            hud["Hud (hud.gd)"]:::treeNode
        end
    end
    main --- level
    main --- hud
    level --- door
    level --- player
    door flagged1@-->|"emit door_opened (flagged)"| events
    level flagged2@-->|"connect door_opened"| events
    player passes1@-->|"emit player_died"| events
    hud passes2@-->|"connect player_died"| events
```

## How to fix

Declare the signal on the node that emits it, and connect it in the scene that holds both ends, with a [signal connection](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) in the editor or in the scene's script.

Below, `door.gd` emits `door_opened` on the `Events` bus and `level.gd` connects to it, though `level.tscn` instances the door. After the fix, `door.gd` declares `opened`, and `level.gd` connects to `$Door.opened`.

When the emitter sits deeper in the scene, the scene root connects to it by its [scene unique name](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html), as in `%Door.opened.connect(_on_door_opened)`, or through an `@export var door: Door` set in the scene. That is one segment for [`long-node-path`](long-node-path.md), and not a lookup [`foreign-node-access`](foreign-node-access.md) flags.

### :lucide-circle-x:{ .fix-before } Before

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

### :lucide-circle-check:{ .fix-after } After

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

An event bus autoload lets two nodes far apart in the tree talk without a reference to each other. Every script can reach it, so finding who emits a bus signal means searching the whole project. When the emitter and the listener sit in the same scene, or in a scene and its direct child, the scene can connect them itself, in the editor or in its script, and the connection stays where it is used. GDQuest keeps the bus for the cases with no simpler option, such as a node group or a direct connection in a few steps, and keeps signals inside the scene that uses them. Neither source names the scene boundary, so the rule is in `strict` only.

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
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per bus signal, keyed by the signal name.

## Sources

- Loose: [GDQuest, The Events bus singleton](https://www.gdquest.com/library/pattern_event_bus_singleton/). The sentence ends "as discussed in the previous lesson", with no link. The lesson it means is GDQuest's guide on signals, the next source, whose "Avoid connections with many steps" section names node groups and the bus. The page doesn't say where a scene ends. Checked 2026-11-27.

  > We use it when we don't have an alternative that is simpler to manage, like node groups or a direct signal connection in a small number of steps

- Loose: [GDQuest, Best practices with Godot signals](https://www.gdquest.com/library/signals_good_practices/). The page doesn't say how far a signal may travel before the bus is the simpler option. Checked 2026-11-27.

  > we tend to encapsulate signals inside of scenes, limiting the need to map and track them around the project
