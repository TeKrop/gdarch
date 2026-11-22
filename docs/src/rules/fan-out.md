# `fan-out`

Flags a project file that depends on more than `max` distinct project
files. A file that uses many others changes whenever any of them
changes. Split it, or move what it coordinates behind fewer files.

Each target counts once, however many times the file uses it, and a
file using itself doesn't count. Targets matching an `exempt` glob
don't count either, which suits a logger or a constants file that
every file may use. The violation reports the measured count.

In the fixture further down, with `max = 2`, `hud.gd` uses `score.gd`,
`clock.gd` and `lives.gd`, three files, so it is flagged. `menu.gd`
uses `score.gd`, `clock.gd` and `log.gd`, but `log.gd` is exempt, so
it counts two and passes.

## How to fix

Split the file so each part uses fewer files. In a scene, give each part its own node and script, as the [scene organization guide](https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html) suggests. Passing dependencies in through [exported node references](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html#nodes) also takes them off the file, but the scene that wires the nodes then depends on each node's script.

Below, with `max = 2`, `hud.gd` uses three files. After the fix, `stats_label.gd` uses `score.gd` and `lives.gd`, `clock_label.gd` uses `clock.gd`, and `hud.tscn` puts each script on its own `Label`.

Before, from `tests/fixtures/fan-out-fix/before/`:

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

After, from `tests/fixtures/fan-out-fix/after/`:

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

Godot puts no limit on how many scripts, scenes and resources a file uses, but its scene organization guide asks for scenes with no dependencies, and for injecting the ones a scene can't avoid. Martin counts a package's efferent couplings, the classes it depends on outside itself, and calls a package with many of them unstable, because any change around it forces a change in it. He gives no number, so the default of 10 is gdarch's, and the rule sits in `strict` at `warn`.

## Diagram

```mermaid
flowchart LR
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

## Fixture

From the fixture project `tests/fixtures/fan-out/`.

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules]
fan-out = { level = "warn", max = 2, exempt = ["log.gd"] }
```

`hud.gd`:

```gdscript
extends Node
const Score = preload("res://score.gd")
const Clock = preload("res://clock.gd")
const Lives = preload("res://lives.gd")
```

`menu.gd`:

```gdscript
extends Node
const Score = preload("res://score.gd")
const Clock = preload("res://clock.gd")
const Log = preload("res://log.gd")
```

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `10` | The most distinct project files a file may depend on. |
| `exempt` | `[]` | Project-relative globs of targets that don't count, in the gitignore syntax of the top-level `exclude`. A directory stands for every file below it, and a glob with no `/` matches at any depth. |

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `fan-out` that stores the measured count. The file passes while its count stays at or below the stored one.

## Sources

- Loose: [Godot 4.7 docs, Scene organization](https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html). About scenes, not every file. No number.

  > If at all possible, you should design scenes to have no dependencies.

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). About C++ class categories, not Godot. No number.

  > Ce : Efferent Couplings : The number of classes inside this category that depend upon classes outside this categories.
