---
tags:
  - Reference
  - Node access
  - strict
---

# `root-attach`

This script adds a node outside its own scene. The node can stay when you change scenes, and no scene file shows that it's there.

Flags `add_child()` called on `get_tree().root` or
`get_tree().get_root()`, directly or through its `Callable`, as in
`get_tree().root.add_child.call_deferred(popup)`. A root stored in a
variable is not followed. An `add_child` `Callable` passed on without
a call, as in `connect(get_tree().root.add_child)`, passes. So does
`get_tree().root.call_deferred("add_child", popup)`, which
`member-by-name` flags. A `Callable` from `bind()` passes too, as in
`get_tree().root.add_child.bind(popup).call()`.

```gdscript
get_tree().root.add_child(popup)                 # flagged
get_tree().root.add_child.call_deferred(popup)   # flagged
add_child(popup)                                 # passes
get_tree().root.content_scale_factor = 2.0       # passes
```

## How to fix

Add the node under a node of your own scene. When it must outlive your scene, emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) and let the scene that owns the node's place add it.

Below, `enemy.gd` adds its blast to the root. After the fix, the enemy emits `blast_spawned`, and `level.gd` adds the blast under its `Effects` node.

### :lucide-circle-x:{ .fix-before } Before

`enemy.gd`:

```gdscript
extends CharacterBody3D

const Blast := preload("res://blast.tscn")


func explode() -> void:
	var blast := Blast.instantiate()
	blast.position = position
	get_tree().root.add_child(blast)
```

### :lucide-circle-check:{ .fix-after } After

`enemy.gd`:

```gdscript
extends CharacterBody3D

signal blast_spawned(blast: Node3D)

const Blast := preload("res://blast.tscn")


func explode() -> void:
	var blast := Blast.instantiate()
	blast.position = position
	blast_spawned.emit(blast)
```

`level.gd`:

```gdscript
extends Node3D


func _ready() -> void:
	$Enemy.blast_spawned.connect(_on_enemy_blast_spawned)


func _on_enemy_blast_spawned(blast: Node3D) -> void:
	$Effects.add_child(blast)
```

## Why

A script that adds a node to the root of the scene tree places it outside its own subtree. The scene then reaches into the running game, so it can't be instanced or tested alone, and no scene owns the node it added. Godot's own scene switching tutorial adds scenes to the root, and its scene organization page lets a GUI go there, so the rule sits in `strict` at `warn`. A script that manages scenes this way, such as an autoload, goes in `exclude` or the baseline.

## Settings

None besides `level`.

```toml
[rules]
root-attach = "warn"
```

## Presets

Family: node access. Added in gdarch 0.2.1.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per call, keyed by the call as written with whitespace collapsed.

## Sources

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). The same page lets a GUI be "manually added as a direct child of the root".

  > If at all possible, you should design scenes to have no dependencies.

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). About relationships between nodes, not where a node is added.

  > Whichever object owns the other objects should manage the relationships between them.

- Loose: [KidsCanCode, Node communication (the right way)](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html). Says nothing of the root.

  > As a general rule, nodes should manage their children, not the other way around.

- Loose: [Godot, Change scenes manually](https://docs.godotengine.org/en/4.8/tutorials/scripting/change_scenes_manually.html). A counterexample: the page adds scenes with `get_tree().root.add_child()`.

  > There are also cases where you may wish to have many scenes present at the same time, such as adding your own singleton at runtime, or preserving a scene's data between scene changes (adding the scene to the root node).
