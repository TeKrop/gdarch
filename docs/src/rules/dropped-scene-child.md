---
tags:
  - Reference
  - Boundaries
  - recommended
  - strict
---

# `dropped-scene-child`

This scene adds a node inside another scene without Editable Children. Godot drops that node, with no warning, when it saves or exports the scene.

Flags a scene that adds a node below a node inside a subscene X
without `[editable path="X"]`, once per subscene. Godot drops the
node when it saves or exports the scene.

Adding a node right under the instance itself passes, since the
subscene's root is the one node it shows. So does an inherited
scene adding nodes to the scene it inherits, and a scene reaching
into an imported model such as a `.glb`. Scenes under `addons/` are
never flagged. With the tag on, `editable-children` flags the scene
instead.

```ini
[node name="Guard" parent="." instance=ExtResource("1")]
[node name="Hat" type="Sprite2D" parent="Guard/Body"]   # flagged
[node name="Label" type="Label" parent="Guard"]         # passes
```

## Diagram

```mermaid
flowchart TB
    accDescr: Level holds an instance of enemy.tscn, with Enemy, Body and Sprite. Level adds a child Hat under Sprite while Editable Children is off, which is flagged, since Godot drops Hat when it saves the scene.
    level["Level"]:::treeNode
    subgraph instance["enemy.tscn"]
        enemy["Enemy"]:::treeNode
        body["Body"]:::treeNode
        sprite["Sprite"]:::treeNode
    end
    hat["Hat (dropped on save)"]:::treeNode
    level --- enemy
    enemy --- body
    body --- sprite
    level flagged1@-->|"adds Hat, Editable Children off"| hat
    hat -.- sprite
```

## How to fix

Add the node in the subscene's own scene, so every instance has it, or below the instance's root, which Godot keeps. Turning on Editable Children for the subscene keeps the node too, but `editable-children` then flags the scene.

Below, `level.tscn` adds a `Hat` below the enemy's `Sprite` without Editable Children, so Godot drops it on the next save. After the fix, `enemy.tscn` holds the `Hat`.

### :lucide-circle-x:{ .fix-before } Before

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="PackedScene" path="res://enemy.tscn" id="1_enemy"]

[node name="Level" type="Node2D"]

[node name="Enemy" parent="." instance=ExtResource("1_enemy")]

[node name="Hat" type="Sprite2D" parent="Enemy/Body/Sprite"]
```

### :lucide-circle-check:{ .fix-after } After

`enemy.tscn`:

```ini
[gd_scene format=3 uid="uid://enemy_scene"]

[node name="Enemy" type="CharacterBody2D"]

[node name="Body" type="Node2D" parent="."]

[node name="Sprite" type="Sprite2D" parent="Body"]

[node name="Hat" type="Sprite2D" parent="Body/Sprite"]
```

## Why

When Godot packs a scene to save or export it, it skips each node owned by a subscene that isn't editable, and every node below it. A node the scene adds inside such a subscene is lost the next time the editor saves the scene, or when the game is exported, with no warning. The rule has no false positives, since the scene loses the node whatever the project does.

## Settings

None besides `level`.

```toml
[rules]
dropped-scene-child = "error"
```

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per subscene, keyed by the instance's node path in the scene.

## Sources

- Verified: [Godot, scene/resources/packed_scene.cpp, 4.8-stable, SceneState::_parse_node](https://github.com/godotengine/godot/blob/4.8-stable/scene/resources/packed_scene.cpp#L882-L885). The engine source, read at the 4.7-stable and 4.8-stable tags. The comment sits on line 882 (798 at 4.7-stable), above the check that returns for a node whose owner is neither the packed scene nor an editable instance of it (lines 883-885, and 799-801 at 4.7-stable). The editor packs a scene with it on every save, and an export packs each scene again (`editor/export/editor_export_platform.cpp`, lines 1090-1098, and 1086-1094 at 4.7-stable).

  > discard nodes that do not belong to be processed
