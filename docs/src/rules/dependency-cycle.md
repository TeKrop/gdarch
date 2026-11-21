# `dependency-cycle`

Flags each tangle: two or more project files that all reach each
other through dependencies. Cut one dependency on every cycle to fix it.

The violation sits on the tangle's first file in path order and lists
every dependency inside the tangle. A tangle made only of files under
`addons/` isn't reported, because the project can't fix it.

In the fixture below, `a.gd` and `b.gd` form a tangle: `A` types a
variable as `B`, and `B` extends `A`. `game/board.gd`, `game/card.gd`
and `game/pile.gd` form a second one. `log.gd` passes: `Board` uses
`Log`, but `Log` uses nothing back.

## Why

Godot doesn't stop most script cycles. GDScript 2.0 loads two scripts that type each other through `class_name`, two that `preload` each other, and a script that extends one that refers back to it. It rejects only an `extends` chain that loops back, and its editor refuses to instance a scene inside itself. A cycle couples its files, so you can't read, test, reuse or move one of them without the others. The Martin and import-linter sources state the rule for packages in other languages. gdarch applies it per file, since a Godot project has no package boundary.

## Diagram

```mermaid
flowchart LR
    subgraph first["First tangle"]
        a["a.gd"]:::script
        b["b.gd"]:::script
        a compile1@-->|class-ref| b
        b inheritance1@-->|extends| a
    end
    subgraph second["Second tangle, in game/"]
        board["game/board.gd"]:::script
        card["game/card.gd"]:::script
        pile["game/pile.gd"]:::script
        board compile2@-->|preload| card
        board compile3@-->|class-ref| pile
        card compile4@-->|preload| pile
        card runtime1@-->|load| board
        pile inheritance2@-->|extends| board
    end
    log["log.gd"]:::script
    board compile5@-->|class-ref| log
```

## Fixture

From the fixture project `tests/fixtures/dependency-cycle/`.

`a.gd`:

```gdscript
class_name A
var b: B
```

`b.gd`:

```gdscript
class_name B
extends A
```

`game/board.gd`:

```gdscript
class_name Board
extends Node
const Card = preload("res://game/card.gd")
var pile: Pile
var log: Log
```

`game/card.gd`:

```gdscript
extends Node
const PileScript = preload("pile.gd")
var board = load("game/board.gd")
```

`game/pile.gd`:

```gdscript
class_name Pile
extends "res://game/board.gd"
```

`log.gd`:

```gdscript
class_name Log
extends RefCounted
```

## Settings

None besides `level`.

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | error |
| [`strict`](../presets.md#strict) | error |

With no config, the rule's level is `error`.

## Baseline

One entry per distinct file pair inside the tangle. A tangle passes only when every file pair inside it is baselined.

## Sources

- Verified: [Robert C. Martin, Granularity, the Acyclic Dependencies Principle](https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf). About C++ packages, not Godot.

  > THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

- Verified: [import-linter, Acyclic siblings contract](https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/). About Python packages, not Godot.

  > An acyclic siblings contract forbids dependency cycles between siblings.

- Verified: [Godot 4.7 source, the GDScript analyzer](https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_analyzer.cpp#L613). The only cycle GDScript rejects is an `extends` chain that loops back.

  > Cyclic inheritance.

- Verified: [Godot 4.7 source, the scene tree dock](https://github.com/godotengine/godot/blob/4.7-stable/editor/docks/scene_tree_dock.cpp#L345). The editor refuses to instance a scene inside itself.

  > Cannot instantiate the scene '%s' because the current scene exists within one of its nodes.
