---
tags:
  - Reference
  - Node access
  - strict
---

# `editable-children`

This scene turns on Editable Children for a scene it instances. Renaming or moving a node inside that other scene can then break this one.

Flags each subscene that a scene reaches into with Editable Children
on, once per subscene.

The scene instances the subscene X, and then:

- adds a node below a node inside X, with Editable Children on for X;
- turns Editable Children on for X and adds nothing inside it, which
  opens X's inner nodes to edits.

Adding a node right under the instance itself passes, since the
subscene's root is the one node it shows. So does an inherited
scene adding nodes to the scene it inherits, and a scene reaching
into an imported model such as a `.glb`, which has no root script to
export anything. Scenes under `addons/` are never flagged.

A node added below X with Editable Children off is not this rule's:
Godot drops it on save, which `dropped-scene-child` flags.

```ini
[node name="Guard" parent="." instance=ExtResource("1")]
[node name="Shape" type="CollisionShape2D" parent="Guard/Body"]   # flagged, with [editable path="Guard"]
[node name="Label" type="Label" parent="Guard"]                   # passes
```

## Diagram

```mermaid
flowchart TB
    accDescr: Level holds an instance of enemy.tscn, whose root Enemy holds Sprite. Level turning on Editable Children to reach Sprite is flagged. Level setting the tint through Enemy passes.
    level["Level"]:::treeNode
    subgraph instance["enemy.tscn"]
        enemy["Enemy (enemy.gd)"]:::treeNode
        sprite["Sprite"]:::treeNode
    end
    level --- enemy
    enemy --- sprite
    level flagged1@-->|"Editable Children on (flagged)"| sprite
    level passes1@-->|"Enemy tint"| enemy
```

## How to fix

Have the subscene's root script export what the parent needs to change, and set it on the [instance](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html) with Editable Children off. The subscene's script applies the value to its own inner nodes.

Below, `level.tscn` turns on Editable Children to tint the enemy's sprite. After the fix, `enemy.gd` exports a `tint` and applies it to `$Sprite`, and `level.tscn` sets `tint` on its `Enemy` instance.

### :lucide-circle-x:{ .fix-before } Before

`enemy.gd`:

```gdscript
extends Node2D
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_enemy"]

[node name="Level" type="Node2D"]

[node name="Enemy" parent="." instance=ExtResource("1_enemy")]

[node name="Sprite" parent="Enemy"]
modulate = Color(1, 0, 0, 1)

[editable path="Enemy"]
```

### :lucide-circle-check:{ .fix-after } After

`enemy.gd`:

```gdscript
extends Node2D

@export var tint := Color.WHITE


func _ready() -> void:
	$Sprite.modulate = tint
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_enemy"]

[node name="Level" type="Node2D"]

[node name="Enemy" parent="." instance=ExtResource("1_enemy")]
tint = Color(1, 0, 0, 1)
```

## Why

Editable Children lets a scene change, or add to, the nodes inside a scene it instances. The subscene then has users that depend on its inner tree, so renaming or moving one of its nodes breaks a scene that gdarch, and Godot, give no warning about. abmarnie advises against it and allows exceptions such as collision shapes. Those go in the baseline or in `exclude`, since a `.tscn` file has no inline suppression.

## Settings

None besides `level`.

```toml
[rules]
editable-children = "warn"
```

## Presets

Family: node access. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per subscene, keyed by the instance's node path in the scene.

## Sources

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice). A community guide, checked 2026-11-25.

  > Keep subscene children non-editable for encapsulation. Exceptions can be made (e.g., for editing collision shapes), but a design requiring editable children generally indicates that the scene's root node controller script is insufficiently exposing data or functionality.
