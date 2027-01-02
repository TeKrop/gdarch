---
tags:
  - Reference
  - Coupling
  - strict
---

# `overloaded-script`

This script is over the limits for its length and the files it uses, so it probably does several jobs. A change to any of those files can break it.

Flags a script that depends on more than `max-dependencies` distinct
project files and has at least `min-lines` lines of code. Such a script
often does several jobs, and it can break whenever any of the files it
uses changes. Split it so each part does one job.

Both conditions must hold. A short script that only assembles others
passes, and so does a long script that uses few files. Blank lines and
comments aren't lines of code. Set `min-lines` to 0 to count
dependencies alone.

Each target counts once, however many times the script uses it, and a
script using itself doesn't count. A scene and the script on its root
node are one target, and a script doesn't count a scene whose root it
runs on. An inherited scene that sets no script has its base scene's.

Targets matching an `exempt` glob don't count either, which suits a
logger or a constants file that every script may use. A glob that
matches only the scene or only its root script leaves the other one
counted.

The rule never flags a scene or a resource. It never flags a script that
the top-level `wiring-scripts` lists, since a composition root uses every
adapter it creates, or one that `test-files` lists, since a test uses the
files it checks and the helpers it needs. The violation reports both
measures.

For example, with `max-dependencies = 2` and `min-lines = 4`, a script
of 4 lines that uses `score.gd`, `clock.gd` and `lives.gd` is flagged,
and a script of 3 lines that uses the same files passes. With
`exempt = ["log.gd"]`, a script that uses `score.gd`, `clock.gd` and
`log.gd` counts two and passes.

## Diagram

```mermaid
flowchart LR
    accDescr: hud.gd has 4 lines of code and preloads score.gd, clock.gd and lives.gd, 3 targets, and is flagged. short.gd preloads the same 3 files but has only 3 lines of code, and passes. menu.gd has 4 lines of code and preloads score.gd and clock.gd, and the exempt log.gd, which counts 2 targets, and passes.
    subgraph flagged["Flagged, 3 targets and 4 lines"]
        hud["hud.gd"]:::script
    end
    subgraph small["Passes, 3 targets but 3 lines"]
        short["short.gd"]:::script
    end
    subgraph clean["Passes, 4 lines but 2 targets counted"]
        menu["menu.gd"]:::script
    end
    score["score.gd"]:::script
    clock["clock.gd"]:::script
    lives["lives.gd"]:::script
    log["log.gd (exempt)"]:::script
    hud compile1@-->|preload| score
    hud compile2@-->|preload| clock
    hud compile3@-->|preload| lives
    short compile4@-->|preload| score
    short compile5@-->|preload| clock
    short compile6@-->|preload| lives
    menu compile7@-->|preload| score
    menu compile8@-->|preload| clock
    menu compile9@-.->|preload| log
```

## Examples

### A menu script and its subscenes

`menu.gd` runs on a scene that instances `alert.tscn` and `shop.tscn`. It declares `@onready var _alert: Alert = %Alert`, and the same for `Shop`. Each line depends on a script and on the scene whose root runs it, which are one target, so `menu.gd` counts two and passes.

```toml
[rules]
overloaded-script = { level = "warn", max-dependencies = 2, min-lines = 0 }
```

```mermaid
flowchart LR
    accDescr: menu.gd names the class of alert.gd and reaches alert.tscn by node path, one target, and does the same with shop.gd and shop.tscn, a second target. It counts 2 targets and passes.
    menu["menu.gd, 2 targets"]:::script
    subgraph alertpair["One target"]
        alertscene["alert.tscn"]:::scene
        alert["alert.gd"]:::script
    end
    subgraph shoppair["One target"]
        shopscene["shop.tscn"]:::scene
        shop["shop.gd"]:::script
    end
    menu compile1@-->|class-ref| alert
    menu runtime1@-->|node-path| alertscene
    menu compile2@-->|class-ref| shop
    menu runtime2@-->|node-path| shopscene
```

## How to fix

Split the script so each part does one job and uses fewer files. In a scene, give each part its own node and script, as the [scene organization guide](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) suggests. Passing dependencies in through [exported node references](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) doesn't help on its own, since the script still names each node's class.

Below, with `max-dependencies = 2` and `min-lines = 5`, `hud.gd` has 7 lines of code and uses three files. After the fix, `stats_label.gd` uses `score.gd` and `lives.gd`, `clock_label.gd` uses `clock.gd`, and `hud.tscn` puts each script on its own `Label`.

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

Many dependencies alone don't make a script worth splitting, since a short one may only assemble others. Neither does size alone. Together they point at a script that does several jobs. PMD's `GodClass` and NDepend's class coupling rule also ask for both a large class and heavy use of other classes, though they measure size by complexity. Martin counts the classes a package depends on outside itself, and calls a package with many of them unstable, because any change around it forces a change in it.

No source gives a number for GDScript. The defaults of 10 and 300 are gdarch's, chosen by [reading scripts of 8 Godot projects](https://github.com/TeKrop/gdarch/issues/374), so the rule sits in `strict` at `warn`.

Counting a scene and its root script as one target is gdarch's choice too: `@onready var _alert: Alert = %Alert` uses one thing and depends on both files.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max-dependencies` | `10` | The most distinct project files a script of `min-lines` or more may depend on. |
| `min-lines` | `300` | The fewest lines of code a flagged script has. Blank lines and comments don't count, and 0 drops this condition. |
| `exempt` | `[]` | Project-relative globs of targets that don't count, in the gitignore syntax of the top-level `exclude`. A directory stands for every file below it, and a glob with no `/` matches at any depth. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.overloaded-script]
level = "warn"
max-dependencies = 10
min-lines = 300
exempt = []
```

## Presets

Family: coupling. Added in gdarch 0.4.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `overloaded-script` that stores the number of dependencies. gdarch accepts the violation while its number stays at or below the stored one, even if the script gains lines. The entry goes stale, which fails the check, when the number drops below the stored one or the script drops below `min-lines`. Run `gdarch baseline` to lower or remove it.

## Sources

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). About scenes, not scripts. No number.

  > If at all possible, you should design scenes to have no dependencies.

- Loose: [PMD, GodClass](https://docs.pmd-code.org/latest/pmd_rules_java_design.html#godclass). About Java classes. Measures complexity, not lines.

  > God classes do too many things, are very big and overly complex. They should be split apart to be more object-oriented.

- Loose: [NDepend, Avoid excessive class coupling](https://www.ndepend.com/default-rules/NDepend-Rules-Explorer.html). About .NET types. Its numbers don't fit GDScript.

  > High coupling suggests too many responsibilities, violating the Single Responsibility Principle

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). About C++ class categories, not Godot. No number.

  > Ce : Efferent Couplings : The number of classes inside this category that depend upon classes outside this categories.
