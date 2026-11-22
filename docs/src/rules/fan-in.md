# `fan-in`

Flags a project file that more than `max` distinct project files
depend on. Every change to such a file can break all of them, so it
is hard to change.

Each user counts once, however many times it uses the file, and a
file using itself doesn't count. A file under `addons/` is never
flagged. The violation reports the measured count.

In the fixture below, with `max = 2`, `score.gd` is used by `hud.gd`,
`menu.gd` and `level.gd`, three files, so it is flagged. `lives.gd`
is used by `hud.gd` and `level.gd` only, so it passes.

## Why

Godot puts no limit on how many files use one script or scene. Martin counts a package's afferent couplings, the classes outside it that depend on it, and calls a heavily used package responsible. Such a package is hard to change, since every change reaches its users. He also calls that fine for code that rarely changes, so a high count isn't always a fault. The source backs the measure only loosely and gives no number, so the default of 8 is gdarch's, and the rule sits in `strict` at `warn`.

## Diagram

```mermaid
flowchart LR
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

## Fixture

From the fixture project `tests/fixtures/fan-in/`.

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules]
fan-in = { level = "warn", max = 2 }
```

`hud.gd`:

```gdscript
extends Node
const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")
```

`menu.gd`:

```gdscript
extends Node
const Score = preload("res://score.gd")
```

`level.gd`:

```gdscript
extends Node
const Score = preload("res://score.gd")
const Lives = preload("res://lives.gd")
```

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `8` | The most distinct project files that may depend on a file. |

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `fan-in` that stores the measured count. The file passes while its count stays at or below the stored one.

## Sources

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). About C++ class categories, not Godot. No number.

  > Ca : Afferent Couplings : The number of classes outside this category that depend upon classes within this category.

- Loose: [Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies](https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf). Martin calls high fan-in fine for stable code.

  > Responsible classes tend to be stable because any change has a large impact.
