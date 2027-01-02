---
tags:
  - Reference
  - Node access
  - strict
---

# `node-search`

This script searches for a node by name or type. The scene can't show which node the script needs, and a second match can change the result.

Flags `find_child()` and `find_children()`, on any node. A search
finds whatever node below matches a name or type, so the script
depends on nodes it never names, and it walks the subtree on each call.

The rule never flags a script that the top-level `test-files` lists,
since a test looks inside the scene it checks.

```gdscript
find_child("Player")                                  # flagged
get_tree().current_scene.find_children("*", "Enemy")  # flagged
%Player.show()                                        # passes
```

## Diagram

```mermaid
flowchart TB
    accDescr: Level has two children, Player and GameOver. GameOver finds Player with current_scene.find_child, which searches all of Level and is flagged. GameOver reaching Player through the exported path ../Player passes.
    level["Level"]:::treeNode
    player["Player (player.gd)"]:::treeNode
    gameOver["GameOver (game_over.gd)"]:::treeNode
    level --- player
    level --- gameOver
    gameOver flagged1@-->|"current_scene.find_child(#quot;Player#quot;) searches all of Level (flagged)"| player
    gameOver passes1@-->|"player = ../Player"| player
```

## How to fix

Give the script an [exported node property](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) and assign the node in the scene that holds both.

Below, `game_over.gd` searches the current scene for the player. After the fix, it exports `player`, and `level.tscn` assigns the `Player` node.

### :lucide-circle-x:{ .fix-before } Before

`game_over.gd`:

```gdscript
extends Control


func _ready() -> void:
	var player = get_tree().current_scene.find_child("Player")
	player.died.connect(show)
```

### :lucide-circle-check:{ .fix-after } After

`game_over.gd`:

```gdscript
extends Control

@export var player: Player


func _ready() -> void:
	player.died.connect(show)
```

`level.tscn`:

```ini
[gd_scene format=3 uid="uid://level_scene"]

[ext_resource type="Script" path="res://player.gd" id="1_player"]
[ext_resource type="Script" path="res://game_over.gd" id="2_game_over"]

[node name="Level" type="Node2D"]

[node name="Player" type="CharacterBody2D" parent="."]
script = ExtResource("1_player")

[node name="GameOver" type="Control" parent="." node_paths=PackedStringArray("player")]
script = ExtResource("2_game_over")
player = NodePath("../Player")
```

## Why

Godot lets a script search any subtree by name or type. The search hides which node the script needs, so the scene can't show it, and a second node that matches changes the result. GDQuest's page on dependency injection uses such a search in its own sample, then says a team should avoid it and pass the node in instead.

## Settings

None besides `level`.

```toml
[rules]
node-search = "warn"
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

- Verified: [GDQuest, Dependency injection](https://www.gdquest.com/library/glossary/dependency_injection/). The pattern is the UI searching the tree for the player with `find_children()`.

  > in a team you'll generally want to avoid this pattern to make the UI easier to replace
