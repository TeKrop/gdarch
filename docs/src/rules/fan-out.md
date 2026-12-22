---
tags:
  - Reference
  - Coupling
  - strict
---

# `fan-out`

Flags a project file that depends on more than `max` distinct project
files. A file that uses many others changes whenever any of them
changes. Split it, or move what it coordinates behind fewer files.

Each target counts once, however many times the file uses it, and a
file using itself doesn't count. A scene and the script on its root
node are one target, and a scene doesn't count its own root script, or
another scene with the same root script. An inherited scene that sets no
script has its base scene's.

Instancing a scene doesn't count, and neither does inheriting one. If
the file also uses that scene another way, such as with a `preload`, the
scene still counts.

Targets matching an `exempt` glob don't count either, which suits a
logger or a constants file that every file may use. A glob that matches
only the scene or only its root script leaves the other one counted.

The rule never flags a script that the top-level `wiring-scripts` lists,
since a composition root uses every adapter it creates, or a file that
`test-files` lists, since a test uses the files it checks and the
helpers it needs. The violation reports the measured count.

For example, with `max = 2`, a file that uses `score.gd`, `clock.gd`
and `lives.gd` is flagged. With `exempt = ["log.gd"]`, a file that uses
`score.gd`, `clock.gd` and `log.gd` counts two and passes.

## Diagram

```mermaid
flowchart LR
    accDescr: hud.gd preloads score.gd, clock.gd and lives.gd, 3 targets, and is flagged. menu.gd preloads score.gd and clock.gd, and the exempt log.gd, which counts 2 targets and passes.
    subgraph flagged["Flagged, 3 targets"]
        hud["hud.gd"]:::script
    end
    subgraph clean["Passes, 2 targets counted"]
        menu["menu.gd"]:::script
    end
    score["score.gd"]:::script
    clock["clock.gd"]:::script
    lives["lives.gd"]:::script
    log["log.gd (exempt)"]:::script
    hud compile1@-->|preload| score
    hud compile2@-->|preload| clock
    hud compile3@-->|preload| lives
    menu compile4@-->|preload| score
    menu compile5@-->|preload| clock
    menu compile6@-.->|preload| log
```

## Examples

### A menu and its subscenes

`menu.tscn` instances `alert.tscn` and `shop.tscn`, and its root node runs `menu.gd`. None of the three counts for `menu.tscn`. `menu.gd` declares `@onready var _alert: Alert = %Alert`, and the same for `Shop`. Each line depends on a script and on the scene whose root runs it, which are one target, so `menu.gd` counts two and passes.

```toml
[rules]
fan-out = { level = "warn", max = 2 }
```

```mermaid
flowchart LR
    accDescr: menu.tscn attaches its root script menu.gd and instances alert.tscn and shop.tscn, which counts 0 targets. menu.gd names the class of alert.gd and reaches alert.tscn by node path, one target, and does the same with shop.gd and shop.tscn, a second target. Nothing is flagged.
    menuscene["menu.tscn, 0 targets"]:::scene
    menu["menu.gd, 2 targets"]:::script
    subgraph alertpair["One target"]
        alertscene["alert.tscn"]:::scene
        alert["alert.gd"]:::script
    end
    subgraph shoppair["One target"]
        shopscene["shop.tscn"]:::scene
        shop["shop.gd"]:::script
    end
    menuscene wiring1@-.->|"attaches (not counted)"| menu
    menuscene wiring2@-.->|"instances (not counted)"| alertscene
    menuscene wiring3@-.->|"instances (not counted)"| shopscene
    menu compile1@-->|class-ref| alert
    menu runtime1@-->|node-path| alertscene
    menu compile2@-->|class-ref| shop
    menu runtime2@-->|node-path| shopscene
```

## How to fix

Split the file so each part uses fewer files. In a scene, give each part its own node and script, as the [scene organization guide](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) suggests. Passing dependencies in through [exported node references](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) also takes them off the file, but the scene that wires the nodes then depends on each node's script.

Below, with `max = 2`, `hud.gd` uses three files. After the fix, `stats_label.gd` uses `score.gd` and `lives.gd`, `clock_label.gd` uses `clock.gd`, and `hud.tscn` puts each script on its own `Label`.

### :lucide-circle-x:{ .fix-before } Before

`hud.gd`:

```gdscript
extends Control

const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")
const Clock = preload("res://clock.gd")


func _process(_delta: float) -> void:
	$Stats.text = "Score: %d  Lives: %d" % [Score.value, Lives.value]
	$Clock.text = "%d s" % Clock.value
```

### :lucide-circle-check:{ .fix-after } After

`stats_label.gd`:

```gdscript
extends Label

const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")


func _process(_delta: float) -> void:
	text = "Score: %d  Lives: %d" % [Score.value, Lives.value]
```

`clock_label.gd`:

```gdscript
extends Label

const Clock = preload("res://clock.gd")


func _process(_delta: float) -> void:
	text = "%d s" % Clock.value
```

`hud.tscn`:

```ini
[gd_scene format=3 uid="uid://hud_scene"]

[ext_resource type="Script" path="res://stats_label.gd" id="1_stats"]
[ext_resource type="Script" path="res://clock_label.gd" id="2_clock"]

[node name="Hud" type="Control"]

[node name="Stats" type="Label" parent="."]
script = ExtResource("1_stats")

[node name="Clock" type="Label" parent="."]
script = ExtResource("2_clock")
```

## Why

Godot puts no limit on how many scripts, scenes and resources a file uses, but its scene organization guide asks for scenes with no dependencies, and for injecting the ones a scene can't avoid. Martin counts a package's efferent couplings, the classes it depends on outside itself, and calls a package with many of them unstable, because any change around it forces a change in it. He gives no number, so the default of 15 is gdarch's, and the rule sits in `strict` at `warn`. In seven Godot projects, 36 of the 832 scripts with a counted dependency go over 15. Another 47 count 11 to 15, and most of those do one job, such as a color field or a drawing tool.

An instance is a real dependency, and no source says that a metric should ignore it. Leaving it out is gdarch's choice, because Godot's docs present instancing as the way to structure a game. Counting a scene and its root script as one target is gdarch's choice too: `@onready var _alert: Alert = %Alert` uses one thing and depends on both files.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `15` | The most distinct project files a file may depend on. |
| `exempt` | `[]` | Project-relative globs of targets that don't count, in the gitignore syntax of the top-level `exclude`. A directory stands for every file below it, and a glob with no `/` matches at any depth. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.fan-out]
level = "warn"
max = 15
exempt = []
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `fan-out` that stores the measured count. The file passes while its count stays at or below the stored one.

## Sources

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). About scenes, not every file. No number.

  > If at all possible, you should design scenes to have no dependencies.

- Loose: [Godot, Creating instances](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html). Why instances don't count. The page names no metric.

  > using a design based on scene instantiation means you need little other architectural code.

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). About C++ class categories, not Godot. No number.

  > Ce : Efferent Couplings : The number of classes inside this category that depend upon classes outside this categories.
