---
tags:
  - Reference
  - Boundaries
  - recommended
  - strict
---

# `layer-dependency`

Your `layers` don't let this file use the other one. A change to that file can now break a part of the project that shouldn't depend on it.

Flags a dependency that goes against the layers in `layers`. The list
runs from the top layer to the bottom one. A file may depend on files
in its own layer and in any layer listed after it. A dependency on a
layer listed before it is flagged.

Each layer is a `name` and the `paths` of its files. When the paths of
two layers match a file, the deepest match wins, so `app/ui/debug`
can sit in a lower layer than `app/ui`. A file in no layer is
unrestricted, and gdarch doesn't follow paths through it. Every
mechanism counts, `autoload` included, and each dependency is one
violation.

With `independent = true`, the items of a layer may not depend on each
other. Each `paths` entry is one item. An entry
whose last segment is a glob gives one item per match: `app/features/*/`
gives one per folder, and `app/features/*` also makes each loose file an
item. Items may still depend on the layers listed after them.

The rule passes when `layers` is empty.

## Diagram

```mermaid
flowchart TB
    accDescr: Three layers from top to bottom: board, model and base. board/hud.gd names model/rules.gd, and rules.gd names base/card.gd, which passes. card.gd naming hud.gd, a layer above it, is flagged.
    subgraph board["Layer board"]
        hud["board/hud.gd"]:::script
    end
    subgraph model["Layer model"]
        rules["model/rules.gd"]:::script
    end
    subgraph base["Layer base"]
        card["base/card.gd"]:::script
    end
    hud compile1@-->|class-ref| rules
    rules compile2@-->|class-ref| card
    card compile3@-.->|"class-ref (flagged)"| hud
```

## Examples

### A stack of layers

Three layers, top to bottom. `ui` may use `gameplay` and `data`, `gameplay` may use `data`, and `data` may use neither.

```toml
[[rules.layer-dependency.layers]]
name = "ui"
paths = ["ui"]

[[rules.layer-dependency.layers]]
name = "gameplay"
paths = ["gameplay"]

[[rules.layer-dependency.layers]]
name = "data"
paths = ["data"]
```

```mermaid
flowchart TB
    accDescr: Three layers from top to bottom: ui, gameplay and data. ui/hud.gd names gameplay/player.gd, and player.gd names data/stats.gd, which passes. stats.gd naming player.gd, a layer above it, is flagged.
    subgraph ui["Layer ui"]
        hud["ui/hud.gd"]:::script
    end
    subgraph gameplay["Layer gameplay"]
        player["gameplay/player.gd"]:::script
    end
    subgraph data["Layer data"]
        stats["data/stats.gd"]:::script
    end
    hud compile1@-->|class-ref| player
    player compile2@-->|class-ref| stats
    stats compile3@-.->|"class-ref (flagged)"| player
```

### Features that don't know each other

`features/*/` gives one item per folder under `features`. Each feature may use `shared`, below it, and no other feature.

```toml
[[rules.layer-dependency.layers]]
name = "features"
paths = ["features/*/"]
independent = true

[[rules.layer-dependency.layers]]
name = "shared"
paths = ["shared"]
```

```mermaid
flowchart TB
    accDescr: The independent layer features holds shop.gd and inventory.gd, and both name shared/money.gd, which passes. shop.gd naming inventory.gd, its neighbor in the independent layer, is flagged.
    subgraph features["Layer features, independent"]
        shop["features/shop/shop.gd"]:::script
        inventory["features/inventory/inventory.gd"]:::script
    end
    subgraph shared["Layer shared"]
        money["shared/money.gd"]:::script
    end
    shop compile1@-->|class-ref| money
    inventory compile2@-->|class-ref| money
    shop compile3@-.->|"class-ref (flagged)"| inventory
```

### A folder in a lower layer than its parent

`ui/debug` matches deeper than `ui`, so its files sit in the `debug` layer. `ui` may use the debug overlay, and the overlay may not use the rest of `ui`.

```toml
[[rules.layer-dependency.layers]]
name = "ui"
paths = ["ui"]

[[rules.layer-dependency.layers]]
name = "debug"
paths = ["ui/debug"]
```

```mermaid
flowchart TB
    accDescr: Layer ui holds ui/hud.gd and layer debug holds ui/debug/overlay.gd, a deeper folder. hud.gd preloading overlay.gd passes, and overlay.gd naming hud.gd is flagged.
    subgraph ui["Layer ui"]
        hud["ui/hud.gd"]:::script
    end
    subgraph debug["Layer debug"]
        overlay["ui/debug/overlay.gd"]:::script
    end
    hud compile1@-->|preload| overlay
    overlay compile2@-.->|"class-ref (flagged)"| hud
```

## How to fix

When the upper layer never uses the lower one, swap their order. Otherwise move the code the lower layer needs down into it, or let the upper layer pass it in, which is dependency injection. A [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) lets a lower file announce an event without naming the file that handles it.

Below, `base/card.gd` in the bottom layer types a variable with `Hud` from the top layer to refresh it. After the fix, `card.gd` emits a `flipped` signal, and `hud.gd` connects to it.

### :lucide-circle-x:{ .fix-before } Before

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules.layer-dependency]
level = "error"

[[rules.layer-dependency.layers]]
name = "board"
paths = ["board"]

[[rules.layer-dependency.layers]]
name = "base"
paths = ["base"]
```

`base/card.gd`:

```gdscript
class_name Card

var hud: Hud


func flip() -> void:
	hud.refresh()
```

### :lucide-circle-check:{ .fix-after } After

`base/card.gd`:

```gdscript
class_name Card

signal flipped


func flip() -> void:
	flipped.emit()
```

`board/hud.gd`:

```gdscript
class_name Hud
extends Control

@export var card: Card


func _ready() -> void:
	card.flipped.connect(queue_redraw)
```

## Why

Godot puts no boundary between folders: any script can name any `class_name` or preload any path. import-linter's layers and independence contracts check such boundaries for Python packages, and gdarch applies them to Godot files. An ordinary layer is import-linter's siblings separated by `:`, and an independent layer its siblings separated by `|`. import-linter also follows indirect imports, and gdarch checks direct dependencies only. Martin's Dependency Rule asks for the same direction in his clean architecture.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `layers` | `[]` | The layers from top to bottom, each a `[[rules.layer-dependency.layers]]` table with the fields below. A path that matches no project file, two layers matching a file at the same depth, and an independent layer with fewer than two items are config errors. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.layer-dependency]
level = "error"
```

[Examples](#examples) shows `layers` tables.

### Fields of a `layers` entry

| Field | Default | Meaning |
|---|---|---|
| `name` | required | A kebab-case name, unique among the layers. |
| `paths` | required | Project-relative globs of the layer's files, in gitignore syntax. They are anchored at the project root, so `ui` matches the folder `ui` and never `app/ui`. Each entry is one item of an independent layer. |
| `independent` | `false` | `true` forbids dependencies between the layer's items. Files of one item may still depend on each other. |

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per dependency, keyed by its target's path, at the file that depends.

## Sources

- Verified: [import-linter, Layers contract](https://import-linter.readthedocs.io/en/stable/contract_types/layers/). About Python packages. import-linter also checks indirect imports.

  > Layers contracts enforce a 'layered architecture', where higher layers may depend on lower layers, but not the other way around.

- Verified: [import-linter, Independence contract](https://import-linter.readthedocs.io/en/stable/contract_types/independence/). About Python packages.

  > Independence contracts check that a set of modules do not depend on each other.

- Loose: [Robert C. Martin, The Clean Architecture](https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html). About concentric circles of an application, not configured layers.

  > This rule says that source code dependencies can only point inwards.
