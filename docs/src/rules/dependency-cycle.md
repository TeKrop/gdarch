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

```mermaid
flowchart LR
    subgraph first["First tangle"]
        a["a.gd"] -->|class-ref| b["b.gd"]
        b -->|extends| a
    end
    subgraph second["Second tangle, in game/"]
        board["game/board.gd"] -->|preload| card["game/card.gd"]
        board -->|class-ref| pile["game/pile.gd"]
        card -->|preload| pile
        card -->|load| board
        pile -->|extends| board
    end
    board -->|class-ref| log["log.gd"]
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

- Verified: [Robert C. Martin, Granularity, the Acyclic Dependencies Principle](https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf)

  > THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

- Verified: [import-linter, Acyclic siblings contract](https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/)

  > An acyclic siblings contract forbids dependency cycles between siblings.
