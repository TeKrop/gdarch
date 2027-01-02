---
tags:
  - Reference
  - Boundaries
  - recommended
  - strict
---

# `forbidden-use`

Your config says this file may not use the other one. Using it makes one part of the project depend on another that you chose to keep apart.

Flags a direct dependency from files that may not use other files.
Each entry of `forbidden` lists the files that depend in `from` and
the files they may not use in `to`.

Every mechanism counts, `autoload` included, and each dependency is
one violation. A dependency that also goes against `layer-dependency`
or `protected-use` is flagged by each rule. Only direct dependencies
count, so a file in `from` may still use a file in `to` through
another file.

For example, with `from = ["app/rules"]` and `to = ["app/ui"]`,
`app/rules/score.gd` preloading `app/ui/hud.gd` is flagged, and
`app/ui/hud.gd` using `app/rules/score.gd` passes.

The rule passes when `forbidden` is empty.

## Diagram

```mermaid
flowchart TB
    accDescr: Files in app/rules may not use files in app/ui. app/rules/deal.gd names app/cards/card.gd, which passes, and app/ui/hud.gd naming card.gd passes too. app/rules/score.gd preloading app/ui/hud.gd is flagged, and app/rules/turn.gd calling hud.gd through an autoload is flagged.
    subgraph rules["From: app/rules"]
        deal["app/rules/deal.gd"]:::script
        score["app/rules/score.gd"]:::script
        turn["app/rules/turn.gd"]:::script
    end
    subgraph ui["To: app/ui"]
        hud["app/ui/hud.gd"]:::script
    end
    card["app/cards/card.gd"]:::script
    deal compile1@-->|class-ref| card
    hud compile2@-->|class-ref| card
    score compile3@-.->|"preload (flagged)"| hud
    turn runtime1@-.->|"autoload (flagged)"| hud
```

## Examples

### Game rules that don't know the UI

The files of `app/rules` may not use the files of `app/ui`, so the rules run without a screen, and the UI may still read the rules. Folders that the entry names in neither list stay unrestricted.

```toml
[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]
```

```mermaid
flowchart TB
    accDescr: app/ui/hud.gd names app/rules/score.gd, which passes. app/rules/score.gd calling hud.gd through an autoload is flagged.
    score["app/rules/score.gd"]:::script
    hud["app/ui/hud.gd"]:::script
    hud compile1@-->|class-ref| score
    score runtime1@-.->|"autoload (flagged)"| hud
```

### Two bans with no link

`app/rules` may not use `app/ui`, and `app/audio` may not use `app/net`. Each entry bans only its own pair, so `app/rules` may still use `app/net`, and `app/audio` may still use `app/ui`. A `layer-dependency` stack can't say this. With `app/ui` and `app/net` in the layer above `app/rules` and `app/audio`, it bans all four of these uses.

```toml
[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]

[[rules.forbidden-use.forbidden]]
from = ["app/audio"]
to = ["app/net"]
```

```mermaid
flowchart TB
    accDescr: app/rules/score.gd naming app/ui/hud.gd is flagged, and app/audio/mixer.gd naming app/net/sync.gd is flagged. score.gd naming sync.gd passes, and mixer.gd naming hud.gd passes.
    hud["app/ui/hud.gd"]:::script
    sync["app/net/sync.gd"]:::script
    score["app/rules/score.gd"]:::script
    mixer["app/audio/mixer.gd"]:::script
    score compile1@-.->|"class-ref (flagged)"| hud
    mixer compile2@-.->|"class-ref (flagged)"| sync
    score compile3@-->|class-ref| sync
    mixer compile4@-->|class-ref| hud
```

## How to fix

Move the code that needs the forbidden file out of the `from` files, or turn the dependency around. A `from` file can emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) that the other file connects to.

Below, `app/rules/score.gd` calls the `Hud` autoload to show the points. After the fix, `score.gd` emits `changed`, and `app/ui/hud.gd` connects to it.

### :lucide-circle-x:{ .fix-before } Before

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules.forbidden-use]
level = "error"

[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]
```

`app/rules/score.gd`:

```gdscript
extends Node

var points := 0


func add(amount: int) -> void:
	points += amount
	Hud.show_points(points)
```

### :lucide-circle-check:{ .fix-after } After

`app/rules/score.gd`:

```gdscript
extends Node

signal changed(points: int)

var points := 0


func add(amount: int) -> void:
	points += amount
	changed.emit(points)
```

`app/ui/hud.gd`:

```gdscript
extends CanvasLayer


func _ready() -> void:
	Score.changed.connect(show_points)


func show_points(points: int) -> void:
	print(points)
```

## Why

Godot lets any script name any `class_name`, preload any path and call any autoload, so nothing stops one folder from using another. import-linter's forbidden contract keeps one set of Python modules from importing another, and gdarch applies it to Godot files. `protected-use` names the files that may use a target, and this rule names the files that may not, so a new folder is unrestricted until an entry names it. A `layer-dependency` stack puts each file in one layer of one order, so banning `app/rules` from `app/ui` and `app/audio` from `app/net` also bans `app/rules` from `app/net` and `app/audio` from `app/ui`. Each entry of this rule bans only its own pair.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `forbidden` | `[]` | The forbidden entries, each a `[[rules.forbidden-use.forbidden]]` table with the fields below. An entry with no `from` or no `to`, a `from` or `to` entry that matches no project file, and a file that both the `from` and the `to` of one entry match are config errors. So `from = ["app"]` with `to = ["app/ui"]` is an error. To keep the rest of a folder from using a subfolder, use `layer-dependency`, where a file sits in the layer of its deepest match. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.forbidden-use]
level = "error"
```

[Examples](#examples) shows `forbidden` tables.

### Fields of a `forbidden` entry

| Field | Default | Meaning |
|---|---|---|
| `from` | required | Project-relative globs of the files that depend, in gitignore syntax, anchored at the project root. |
| `to` | required | Project-relative globs of the files they may not use. |

## Presets

Family: boundaries. Added in gdarch 0.2.2.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per dependency, keyed by its target's path, at the file that depends.

## Sources

- Verified: [import-linter, Forbidden contract](https://import-linter.readthedocs.io/en/stable/contract_types/forbidden/). About Python packages. The contract also checks indirect imports, and gdarch checks direct dependencies only. gdarch has none of the `allow_indirect_imports`, `as_packages`, `ignore_imports`, `unmatched_ignore_imports_alerting` or `broken_contract_guidance` options. A file in both `from` and `to` is a config error. The contract instead lets a package import a forbidden module inside it.

  > Forbidden contracts check that one set of modules is not imported by another set of modules.
