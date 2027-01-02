---
tags:
  - Reference
  - Coupling
  - strict
---

# `scene-inheritance-depth`

This scene inherits through too many scenes. A change to any of them also changes this one, and it can't remove the nodes it inherits.

Flags an inherited scene, one whose root node is an instance of
another scene, that is more than `max` steps deep. Each change to a
base scene reaches every scene that inherits it, and Godot doesn't
let an inherited scene remove the nodes it inherits.

Each `instance=` step on the root counts, the step from an imported
`.glb`, `.gltf`, `.blend` or `.fbx` included. So with the default
`max = 1`, `robot.tscn` inheriting `robot.glb` passes, and
`boss.tscn` inheriting `robot.tscn` is flagged. Only the scene over
`max` is flagged, at its root node, and the violation reports the
measured depth.

## Diagram

```mermaid
flowchart LR
    accDescr: robot.tscn instances robot.glb, 1 step of inheritance, which passes. boss.tscn instances robot.tscn, 2 steps, which is flagged.
    glb["robot.glb"]
    subgraph clean["Passes, 1 step"]
        robot["robot.tscn"]:::scene
    end
    subgraph flagged["Flagged, 2 steps"]
        boss["boss.tscn"]:::scene
    end
    robot wiring1@-->|instances| glb
    boss wiring2@-->|instances| robot
```

## How to fix

Instance the base scene as a child of a new scene instead of inheriting it. [Instancing](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html) keeps the base whole, and the new scene adds its own nodes next to it. Keep [scene inheritance](https://docs.godotengine.org/en/4.8/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html) for the step from an imported file.

Below, `robot.tscn` inherits `robot.glb` and `boss.tscn` inherits `robot.tscn`, so `boss.tscn` is 2 deep. After the fix, `boss.tscn` has a `Node3D` root with `robot.tscn` instanced under it.

### :lucide-circle-x:{ .fix-before } Before

`robot.tscn`:

```ini
[gd_scene format=3 uid="uid://robot_scene"]

[ext_resource type="PackedScene" path="res://robot.glb" id="1_base"]

[node name="Robot" instance=ExtResource("1_base")]
```

`boss.tscn`:

```ini
[gd_scene format=3 uid="uid://boss_scene"]

[ext_resource type="PackedScene" path="res://robot.tscn" id="1_base"]

[node name="Boss" instance=ExtResource("1_base")]
```

### :lucide-circle-check:{ .fix-after } After

`boss.tscn`:

```ini
[gd_scene format=3 uid="uid://boss_scene"]

[ext_resource type="PackedScene" path="res://robot.tscn" id="1_robot"]

[node name="Boss" type="Node3D"]

[node name="Robot" parent="." instance=ExtResource("1_robot")]
```

## Why

Godot lets a scene inherit from a scene that inherits from another, with no limit. An inherited scene can add nodes and change properties, but can't remove what it inherits, and a change to a base reaches every scene below it. Inheriting an imported 3D file is the case Godot's own docs give for it, since that is how a scene keeps local changes when the file is imported again. abmarnie advises one layer, which is the default.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `1` | The most inherited scenes deep a scene may be. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.scene-inheritance-depth]
level = "warn"
max = 1
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `depth` that stores the measured depth. The scene passes while its depth stays at or below the stored one.

## Sources

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice). A community guide. "inherting" is the guide's spelling.

  > Limit inheritance to one layer if it's too convenient to pass up. It is most useful and necessary when inherting from an imported scene (from a `.blend` or a `.gltf` file).

- Loose: [Godot, Import configuration](https://docs.godotengine.org/en/4.8/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html). Backs the step from an imported file. No number.

  > However, it is possible to make local modifications by using *scene inheritance*.
