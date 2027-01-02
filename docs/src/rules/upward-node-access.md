---
tags:
  - Reference
  - Node access
  - recommended
  - strict
---

# `upward-node-access`

This script looks for a node above or beside its own. It only works under the parent it expects, so moving the node breaks the scene.

Flags a script that reaches up the scene tree: a `get_parent()` call
on the node itself or on `get_viewport()`, and a node path that
climbs more than `max` levels with `..`. A sibling path such as
`$"../Hud"` climbs one level, so siblings count too.

`owner` passes, because the scene root sets it. A parent that writes
`".."` into a child's property, as in `$Arrow.target_path = ".."`,
looks no node up and passes too.

```gdscript
get_parent().add_score(1)       # flagged
self.get_parent().hide()        # flagged
get_viewport().get_parent()     # flagged
$"../Hud".show()                # flagged
get_node("../Hud").show()       # flagged
owner.get_node("Hud").show()    # passes
$Body.get_parent()              # passes, another node's parent
$Arrow.target_path = ".."       # passes, no lookup
```

The [Godot notifications](https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_notifications.html)
page shows a child that caches `get_parent()` on
`NOTIFICATION_PARENTED` and connects to the parent's signal. The rule
flags it. Let the node that adds the child connect the signal
instead, so the child never looks above itself.

## Diagram

```mermaid
flowchart TB
    accDescr: Level holds Coin. Coin calling get_parent() to reach Level is flagged. Level reaching Coin with $Coin passes.
    level["Level (level.gd)"]:::treeNode
    coin["Coin (coin.gd)"]:::treeNode
    level --- coin
    coin flagged1@-->|"get_parent() (flagged)"| level
    level passes1@-->|"$Coin"| coin
```

## How to fix

Emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) and let the parent connect it, so the child calls nothing above it.

Below, `coin.gd` adds to the score through its parent. After the fix, the coin emits `collected`, and `level.gd` connects it to `add_score`.

### :lucide-circle-x:{ .fix-before } Before

`coin.gd`:

```gdscript
extends Area2D


func _on_body_entered(_body: Node2D) -> void:
	get_parent().add_score(1)
	queue_free()
```

`level.gd`:

```gdscript
extends Node2D

var score := 0


func add_score(points: int) -> void:
	score += points
```

### :lucide-circle-check:{ .fix-after } After

`coin.gd`:

```gdscript
extends Area2D

signal collected(points: int)


func _on_body_entered(_body: Node2D) -> void:
	collected.emit(1)
	queue_free()
```

`level.gd`:

```gdscript
extends Node2D

var score := 0


func _ready() -> void:
	$Coin.collected.connect(add_score)


func add_score(points: int) -> void:
	score += points
```

## Why

Godot lets any node call `get_parent()` or climb the tree with `..`, and a wrong path fails only when the line runs. A node that reaches up works only under the parent it expects, so moving it breaks the scene. KidsCanCode and the Godot docs both name `get_parent()` as the sign of this problem, and both point to signals. gdarch sets `max` to 0, because a path to a sibling climbs too.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `0` | How many levels a node path may climb with `..`. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.upward-node-access]
level = "error"
max = 0
```

## Presets

Family: node access. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per lookup, keyed by the call as written with whitespace collapsed.

## Sources

- Verified: [KidsCanCode, Node communication (the right way)](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html)

  > If you're using `get_parent()` or `get_node("..")`, then you're probably headed for trouble.

- Verified: [Godot, Instancing with signals](https://docs.godotengine.org/en/4.8/tutorials/scripting/instancing_with_signals.html)

  > Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree.

- Verified: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). Backs counting a sibling path such as `$"../Hud"`.

  > Nodes which are siblings should only be aware of their own hierarchies while an ancestor mediates their communications and references.

- Verified: [Godot, Autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html). Backs letting `owner` pass.

  > Store the data in an object to which each node has access, for example using the owner property to access the scene's root node.

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice)

  > The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected
