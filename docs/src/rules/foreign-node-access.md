---
tags:
  - Reference
  - Node access
  - strict
---

# `foreign-node-access`

This script looks for a node through another node. It can break when that node's children or parent change, and you only find out when the line runs.

Flags `get_node()`, `get_node_or_null()`, `has_node()` and
`get_parent()` called on another node, your own children included, so
`$Hud.get_node("Label")` is flagged. The script then depends on how
that node arranges its children or where it sits in the tree.

A `get_parent()` whose result is only tested for null, or compared
with `==` or `!=`, passes. So do `get_child()` and `get_children()`.
`get_viewport().get_parent()` belongs to `upward-node-access`.

The rule never flags a script that the top-level `test-files` lists,
since a test looks inside the scene it checks.

```gdscript
$Hud.get_node("Label").show()                # flagged
$Hud.has_node("Label")                       # flagged
owner.get_node_or_null("Hud")                # flagged
$Body.get_parent().move_child($Body, 0)      # flagged
$Body.get_parent().remove_child($Body)       # flagged
var parent := $Body.get_parent() as Node2D   # flagged
get_node("Hud").show()                       # passes, on the node itself
if $Body.get_parent(): pass                  # passes, a null test
var home := $Body.get_parent() == self       # passes, a comparison
$Hud.get_child(0).show()                     # passes
$Hud.get_children()                          # passes
get_viewport().get_parent()                  # passes, upward-node-access
```

## Diagram

```mermaid
flowchart TB
    accDescr: Hud holds Panel, which holds Score. Hud reaching Score with $Panel/Score and Panel with %Panel passes. Score calling get_parent() to reach Panel is flagged.
    hud["Hud (hud.gd)"]:::treeNode
    panel["Panel"]:::treeNode
    score["Score"]:::treeNode
    hud --- panel
    panel --- score
    hud passes1@-->|"$Panel/Score"| score
    score flagged1@-->|"_score.get_parent() (flagged)"| panel
    hud passes2@-->|"%Panel"| panel
```

## How to fix

Reach the node yourself. Mark the container in your own scene as a [scene unique node](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html) and keep it in a `%` field. To delete a node, call `free()` or `queue_free()` on it without the `remove_child()`: the node leaves its parent on its own. For a position, use the node's own transform instead of its parent's.

Below, `hud.gd` shows the panel around its score label through the label's parent. After the fix, `hud.tscn` marks `Panel` and `Score` as unique, and `hud.gd` keeps both in `%` fields.

### :lucide-circle-x:{ .fix-before } Before

`hud.gd`:

```gdscript
extends Control

@onready var _score: Label = $Panel/Score


func show_score(score: int) -> void:
	_score.text = str(score)
	(_score.get_parent() as Control).visible = true
```

### :lucide-circle-check:{ .fix-after } After

`hud.gd`:

```gdscript
extends Control

@onready var _panel: Control = %Panel
@onready var _score: Label = %Score


func show_score(score: int) -> void:
	_score.text = str(score)
	_panel.visible = true
```

`hud.tscn`:

```ini
[gd_scene format=3 uid="uid://hud_scene"]

[ext_resource type="Script" path="res://hud.gd" id="1_hud"]

[node name="Hud" type="Control"]
script = ExtResource("1_hud")

[node name="Panel" type="PanelContainer" parent="."]
unique_name_in_owner = true

[node name="Score" type="Label" parent="Panel"]
unique_name_in_owner = true
```

## Why

Godot lets a script look up nodes inside any node it holds, and climb to that node's parent. The script then breaks when the other node renames or moves a child, or when the node moves to another parent, and only when the line runs. The Law of Demeter asks a unit to talk to its friends only, and the Godot docs offer scene unique nodes so a script doesn't depend on node paths.

## Settings

None besides `level`.

```toml
[rules]
foreign-node-access = "warn"
```

## Presets

Family: node access. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per lookup, keyed by the call as written with whitespace collapsed.

## Sources

- Verified: [Karl Lieberherr, Law of Demeter: General Formulation](https://www2.ccs.neu.edu/research/demeter/demeter-method/LawOfDemeter/general-formulation.html). A general principle, not about Godot.

  > Each unit should only talk to its friends; Don't talk to strangers.

- Loose: [Godot, Scene unique nodes](https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html)

  > Using `get_node()` to reference nodes from a script can sometimes be fragile.

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). Backs an ancestor that mediates between siblings, but the page's own example, `$Left.target = $Right.get_node("Receiver")`, reaches into a sibling's child. `Right` could expose `receiver` as a property instead.

  > If at all possible, you should design scenes to have no dependencies.

- Loose: [KidsCanCode, Node communication (the right way)](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html). About a node's own parent, not another node's.

  > If you're using `get_parent()` or `get_node("..")`, then you're probably headed for trouble.

- Loose: [abmarnie, Game Project Architecture and Organization Advice for Godot 4.0+](https://github.com/abmarnie/godot-architecture-organization-advice)

  > Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too.
