---
tags:
  - Reference
  - Node access
  - recommended
  - strict
---

# `root-node-access`

This lookup depends on where nodes sit under the root. Moving or renaming one on the way breaks it, and you only find out when the line runs.

Flags a node lookup that starts at the root of the scene tree:
`get_node()`, `get_node_or_null()` or `has_node()` called on
`get_tree().root` or `get_tree().get_root()`, and a node path that
starts at `/root`. Using the root `Window` without looking a node up,
as in `get_tree().root.add_child(popup)`, names no node and passes
(`root-attach` flags that one). A
path to an autoload, `/root/<Name>` or `get_tree().root.get_node("<Name>")`
with nothing after the name, passes too, because Godot adds each
autoload as a child of the root.

```gdscript
get_tree().root.get_node("Main/Hud")  # flagged
get_node("/root/Main/Hud")            # flagged
get_tree().root.add_child(popup)      # passes, names no node
get_node("/root/Events")              # passes, an autoload
get_tree().root.get_node("Events")    # passes, an autoload
```

## Diagram

```mermaid
flowchart TB
    accDescr: /root holds Main, which holds Player and Hud. Player reaching Hud with get_tree().root.get_node("Main/Hud") is flagged. Main reaching Player with $Player and Hud with $Hud passes.
    root["/root"]:::treeNode
    main["Main (main.gd)"]:::treeNode
    player["Player (player.gd)"]:::treeNode
    hud["Hud"]:::treeNode
    root --- main
    main --- player
    main --- hud
    player flagged1@-->|"get_tree().root.get_node(#quot;Main/Hud#quot;) (flagged)"| hud
    main passes1@-->|"$Player"| player
    main passes2@-->|"$Hud"| hud
```

## How to fix

Emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) and let the scene that holds both nodes connect it.

Below, `player.gd` finds the HUD from the root. After the fix, the player emits `health_changed`, and `main.gd` connects it to the HUD.

### :lucide-circle-x:{ .fix-before } Before

`player.gd`:

```gdscript
extends CharacterBody2D

var health := 3


func take_damage(amount: int) -> void:
	health -= amount
	get_tree().root.get_node("Main/Hud").update_health(health)
```

### :lucide-circle-check:{ .fix-after } After

`player.gd`:

```gdscript
extends CharacterBody2D

signal health_changed(health: int)

var health := 3


func take_damage(amount: int) -> void:
	health -= amount
	health_changed.emit(health)
```

`main.gd`:

```gdscript
extends Node


func _ready() -> void:
	$Player.health_changed.connect($Hud.update_health)
```

## Why

Godot lets any script start a lookup at the root of the scene tree. The path then names every node between the root and the target, so a change anywhere in the main scene breaks it, and only when the line runs. KidsCanCode shows such a lookup and says these references break easily. An autoload is the one node whose place under the root is fixed, so `/root/<Name>` passes.

## Settings

None besides `level`.

```toml
[rules]
root-node-access = "error"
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

- Loose: [KidsCanCode, Node communication (the right way)](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html). The sentence follows an example that calls `get_tree().get_root().get_node()`.

  > If you do this, you'll soon find that node references like this break easily.

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice). About a scene's own root, not the root of the tree.

  > The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected

- Loose: [Godot, Singletons (Autoload)](https://docs.godotengine.org/en/4.8/tutorials/scripting/singletons_autoload.html). Its C# sample reaches an autoload at `/root/Global`, hence the exemption.

  > Note that autoload objects (scripts and/or scenes) are accessed just like any other node in the scene tree.
