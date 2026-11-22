# `layer-dependency`

Flags a dependency that goes against the layers in `layers`. The list
runs from the top layer to the bottom one. A file may depend on files
in its own layer and in any layer listed after it. A dependency on a
layer listed before it is flagged, unless the file's layer names that
layer in `also_use`.

Each layer is a `name` and the `paths` of its files. When the paths of
two layers match a file, the deepest match wins, so `app/ui/debug`
can sit in a lower layer than `app/ui`. A file in no layer is
unrestricted, and gdarch doesn't follow paths through it. Every
mechanism counts, `autoload` included, and each dependency is one
violation.

With `independent = true`, the items of a layer may not depend on each
other, with no exception. Each `paths` entry is one item. An entry
whose last segment is a glob gives one item per match: `app/features/*/`
gives one per folder, and `app/features/*` also makes each loose file an
item. Items may still depend on the layers listed after them.

For example, the four layers `presentation`, `logic`, `infrastructure`
and `data`, in that order, let `presentation` use the three below it and
let `data` use none. No published source gives that scheme. Another
scheme puts `app/features/*/` in an independent layer above
`app/shared`, so each feature uses the shared code and no other feature.

The rule passes when `layers` is empty.

## Diagram

```mermaid
flowchart TB
    subgraph board["Layer board"]
        hud["board/hud.gd"]:::script
    end
    subgraph model["Layer model, also_use board"]
        rules["model/rules.gd"]:::script
    end
    subgraph base["Layer base"]
        card["base/card.gd"]:::script
    end
    hud compile1@-->|class-ref| rules
    rules compile2@-->|class-ref| card
    card compile3@-.->|"class-ref (flagged)"| hud
```

## How to fix

Move the code the lower layer needs down into it, or let the upper layer pass it in. A [signal](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) lets a lower file announce an event without naming the file that handles it.

Below, `base/card.gd` in the bottom layer types a variable with `Hud` from the top layer to refresh it. After the fix, `card.gd` emits a `flipped` signal, and `hud.gd` connects to it.

### ❌ Before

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

### ✅ After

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
| `layers` | `[]` | The layers from top to bottom. Each is a table of `name`, a kebab-case name, `paths`, project-relative globs of its files, `also_use`, the names of layers listed before it that its files may use, and `independent`, `true` to forbid dependencies between its items. Paths are anchored at the project root, so `ui` never matches `app/ui`. A path that matches no project file, two layers matching a file at the same depth, and an independent layer with fewer than two items are config errors. An `also_use` entry that no dependency uses gives a config warning. |

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | error |
| [`strict`](../presets.md#strict) | error |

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
