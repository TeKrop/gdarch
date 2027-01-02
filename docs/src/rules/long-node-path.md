---
tags:
  - Reference
  - Node access
  - strict
---

# `long-node-path`

This path depends on several nodes between the script and its target. Moving or renaming one can break it, and you only find out when the line runs.

Flags a node path with more than `max` segments, in `$`, `%`,
`get_node()`, `get_node_or_null()` and `has_node()`. Every segment
counts, `..` and a `%` name included, so with the default `max = 2`,
`$A/B` passes and `$A/B/C` and `%A/B/C` are flagged.

The rule never flags a script that the top-level `test-files` lists,
since a test looks inside the scene it checks.

```gdscript
$Margin/Panel/Score.text = "0"      # flagged
%Hud/Panel/Score.text = "0"         # flagged
get_node("Margin/Panel/Score")      # flagged
$Margin/Panel.show()                # passes
%Score.text = "0"                   # passes
```

## Diagram

```mermaid
flowchart TB
    accDescr: Hud holds Margin, which holds Panel, which holds Score. Hud reaching Score with $Margin/Panel/Score, 3 segments, is flagged. Hud reaching it with %Score, 1 segment, passes.
    hud["Hud (hud.gd)"]:::treeNode
    margin["Margin"]:::treeNode
    panel["Panel"]:::treeNode
    score["Score"]:::treeNode
    hud --- margin
    margin --- panel
    panel --- score
    hud flagged1@-->|"$Margin/Panel/Score, 3 segments (flagged)"| score
    hud passes1@-->|"%Score, 1 segment"| score
```

## How to fix

Mark the node as a [scene unique node](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html) in the editor and reach it with `%Name`, which keeps working when the node moves inside the scene.

Below, `hud.gd` reaches the score label through two containers. After the fix, `hud.tscn` marks `Score` as unique, and `hud.gd` uses `%Score`.

### :lucide-circle-x:{ .fix-before } Before

`hud.gd`:

```gdscript
extends Control


func set_score(score: int) -> void:
	$Margin/Panel/Score.text = str(score)
```

`hud.tscn`:

```ini
[gd_scene format=3 uid="uid://hud_scene"]

[ext_resource type="Script" path="res://hud.gd" id="1_hud"]

[node name="Hud" type="Control"]
script = ExtResource("1_hud")

[node name="Margin" type="MarginContainer" parent="."]

[node name="Panel" type="PanelContainer" parent="Margin"]

[node name="Score" type="Label" parent="Margin/Panel"]
```

### :lucide-circle-check:{ .fix-after } After

`hud.gd`:

```gdscript
extends Control


func set_score(score: int) -> void:
	%Score.text = str(score)
```

`hud.tscn`:

```ini
[gd_scene format=3 uid="uid://hud_scene"]

[ext_resource type="Script" path="res://hud.gd" id="1_hud"]

[node name="Hud" type="Control"]
script = ExtResource("1_hud")

[node name="Margin" type="MarginContainer" parent="."]

[node name="Panel" type="PanelContainer" parent="Margin"]

[node name="Score" type="Label" parent="Margin/Panel"]
unique_name_in_owner = true
```

## Why

Godot resolves a node path when the line runs, so a path that names every node on the way breaks as soon as one of them moves or is renamed. The Godot docs call such paths fragile and offer scene unique nodes instead, but give no length. The default of 2 segments is gdarch's choice: a direct child and one level below it.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `2` | How many segments a node path may have. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.long-node-path]
level = "warn"
max = 2
```

## Presets

Family: node access. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per lookup, keyed by the node path.

## Sources

- Loose: [Godot, Scene unique nodes](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html). Calls paths fragile, gives no length.

  > Using `get_node()` to reference nodes from a script can sometimes be fragile.

- Loose: [Godot, Godot interfaces](https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html). A code comment on `@export var child: Node`. Prefers an export to a path, gives no length.

  > Fastest. Doesn't break if node is moved in the Scene tree dock.

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice)

  > Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too.
