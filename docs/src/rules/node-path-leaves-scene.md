---
tags:
  - Reference
  - Node access
  - recommended
  - strict
---

# `node-path-leaves-scene`

This `NodePath` points outside its own scene. The scene depends on a node it doesn't hold, so it may not work when you run it alone or use it elsewhere.

Flags an exported `NodePath` value in a `.tscn` file that points
outside the scene: a path that climbs with `..` above the scene's
root, or an absolute path such as `/root/Level/Player`. A `NodePath`
is relative to the node that holds the property, so `NodePath("..")`
on a child of the root passes and the same value on the root is
flagged.

Only a property that the node's script, or a project script it
extends, declares with `@export` counts. Engine properties that the
editor saves as a `NodePath`, such as `MeshInstance3D.skeleton`, pass.

A value that the parent scene sets on the node that instances the
scene passes. It is written in the parent's file and climbs only
inside the parent's tree, which is how a parent hands a node to its
child.

```ini
# enemy.tscn, on the root node Enemy
target = NodePath("../Player")     # flagged
home = NodePath("/root/Level")     # flagged
sprite = NodePath("Sprite")        # passes

# level.tscn, on the Enemy instance
target = NodePath("../Player")     # passes
```

## Diagram

```mermaid
flowchart TB
    accDescr: level.tscn holds Level, Player and an instance of enemy.tscn, whose root Enemy holds Sprite. Enemy's target = ../Player leaves enemy.tscn and is flagged. Enemy's sprite = Sprite stays inside it and passes.
    subgraph levelScene["level.tscn"]
        level["Level"]:::treeNode
        player["Player"]:::treeNode
        subgraph enemyScene["enemy.tscn"]
            enemy["Enemy (enemy.gd)"]:::treeNode
            sprite["Sprite"]:::treeNode
        end
    end
    level --- player
    level --- enemy
    enemy --- sprite
    enemy flagged1@-->|"target = ../Player (flagged)"| player
    enemy passes1@-->|"sprite = Sprite"| sprite
```

## How to fix

Leave the export empty in the scene, and set it on the instance in the parent scene, which holds both nodes. This is the `NodePath` form of the dependency injection that [scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) describes.

Below, `enemy.tscn` points its `target` at a `Player` beside it in some parent. After the fix, `level.tscn` sets `target` on its `Enemy` instance, where `../Player` is a node of its own.

### :lucide-circle-x:{ .fix-before } Before

`enemy.tscn`:

```ini
[gd_scene format=3 uid="uid://enemy_scene"]

[ext_resource type="Script" path="res://enemy.gd" id="1_script"]

[node name="Enemy" type="Node2D"]
script = ExtResource("1_script")
target = NodePath("../Player")
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_enemy"]

[node name="Level" type="Node2D"]

[node name="Player" type="Node2D" parent="."]

[node name="Enemy" parent="." instance=ExtResource("1_enemy")]
```

### :lucide-circle-check:{ .fix-after } After

`enemy.tscn`:

```ini
[gd_scene format=3 uid="uid://enemy_scene"]

[ext_resource type="Script" path="res://enemy.gd" id="1_script"]

[node name="Enemy" type="Node2D"]
script = ExtResource("1_script")
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_enemy"]

[node name="Level" type="Node2D"]

[node name="Player" type="Node2D" parent="."]

[node name="Enemy" parent="." instance=ExtResource("1_enemy")]
target = NodePath("../Player")
```

## Why

Godot saves an exported `NodePath` as text and resolves it when the game reads it, so a scene whose own file names a node above its root only works where some parent happens to hold that node. Run the scene alone, or instance it somewhere else, and the lookup finds nothing. The Godot docs ask for scenes that keep what they need inside themselves, and for the parent to hand a scene anything outside it.

## Settings

None besides `level`.

```toml
[rules]
node-path-leaves-scene = "error"
```

## Presets

Family: node access. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per value, keyed by the node, the property and the value, as in `.:target = NodePath("../Player")` for the root node.

## Sources

- Loose: [Godot, Instancing with signals](https://docs.godotengine.org/en/4.8/tutorials/scripting/instancing_with_signals.html). About code that reaches for its parent. A saved `NodePath` above the root does the same.

  > Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree.

- Verified: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). Then says "you must expose data and then rely on a parent context to initialize it", with "Initialize a NodePath" among the ways, which is the rule's fix.

  > If at all possible, you should design scenes to have no dependencies. That is, you should create scenes that keep everything they need within themselves.

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice)

  > The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected (see next tip).
