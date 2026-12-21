---
tags:
  - Reference
  - Coupling
  - strict
---

# `fan-in`

Flags a project file that more than `max` distinct project files
depend on. Every change to such a file can break all of them, so it
is hard to change.

Each user counts once, however many times it uses the file, and a
file using itself doesn't count. A file that the top-level `test-files`
lists is no user either, since a test of a file is no reason to split
it. The rule never flags a file under
`addons/`. It never flags an event bus, an autoload whose script
declares only signals, since every node that talks through it uses it by
design. The violation reports the measured count.

For example, with `max = 2`, a file that three files use is flagged,
and a file that two files use passes.

## Diagram

```mermaid
flowchart LR
    accDescr: hud.gd, menu.gd and level.gd all preload score.gd, which has 3 users and is flagged. hud.gd and level.gd preload lives.gd, which has 2 users and passes.
    hud["hud.gd"]:::script
    menu["menu.gd"]:::script
    level["level.gd"]:::script
    subgraph flagged["Flagged, 3 users"]
        score["score.gd"]:::script
    end
    subgraph clean["Passes, 2 users"]
        lives["lives.gd"]:::script
    end
    hud compile1@-->|preload| score
    menu compile2@-->|preload| score
    level compile3@-->|preload| score
    hud compile4@-->|preload| lives
    level compile5@-->|preload| lives
```

## How to fix

First decide whether the file is a utility that rarely changes, such as a constants file. Many users are then fine, as the Why section explains, so keep the warning or raise `max`. Otherwise split the file so each part serves fewer files.

Below, with `max = 2`, `hud.gd`, `menu.gd` and `level.gd` all preload `game_state.gd`, which holds the score and the high score in [static variables](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#static-variables). After the fix, `score.gd` and `high_score.gd` hold one each. `hud.gd` preloads only `score.gd`, `menu.gd` only `high_score.gd`, and `level.gd` both, so each file has two users.

### :lucide-circle-x:{ .fix-before } Before

`game_state.gd`:

```gdscript

static var score := 0
static var high_score := 0
```

`hud.gd`:

```gdscript
extends Label

const GameState = preload("res://game_state.gd")


func _process(_delta: float) -> void:
	text = "Score: %d" % GameState.score
```

### :lucide-circle-check:{ .fix-after } After

`score.gd`:

```gdscript

static var value := 0
```

`high_score.gd`:

```gdscript

static var value := 0
```

`hud.gd`:

```gdscript
extends Label

const Score = preload("res://score.gd")


func _process(_delta: float) -> void:
	text = "Score: %d" % Score.value
```

`level.gd`:

```gdscript
extends Node2D

const Score = preload("res://score.gd")
const HighScore = preload("res://high_score.gd")


func add_score(points: int) -> void:
	Score.value += points
	HighScore.value = maxi(HighScore.value, Score.value)
```

## Why

Godot puts no limit on how many files use one script or scene. Martin counts a package's afferent couplings, the classes outside it that depend on it, and calls a heavily used package responsible. Such a package is hard to change, since every change reaches its users. He also calls that fine for code that rarely changes, so a high count isn't always a fault. The source backs the measure only loosely and gives no number, so the default of 8 is gdarch's, and the rule sits in `strict` at `warn`.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `8` | The most distinct project files that may depend on a file. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.fan-in]
level = "warn"
max = 8
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `fan-in` that stores the measured count. The file passes while its count stays at or below the stored one.

## Sources

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). About C++ class categories, not Godot. No number.

  > Ca : Afferent Couplings : The number of classes outside this category that depend upon classes within this category.

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). Martin calls high fan-in fine for stable code.

  > Responsible classes tend to be stable because any change has a large impact.
