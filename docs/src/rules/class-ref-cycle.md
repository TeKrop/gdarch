---
tags:
  - Reference
  - Coupling
  - strict
---

# `class-ref-cycle`

Flags each tangle that needs a `class-ref` dependency: two or more
project files that all reach each other through dependencies, where
the files don't reach each other without the `class-ref` ones. Cut one
dependency on every cycle to fix it.

The violation sits on the tangle's first file in path order and lists
every dependency inside the tangle. A tangle made only of files under
`addons/` isn't reported, because the project can't fix it. A tangle
that stays whole without its `class-ref` dependencies is the business
of `dependency-cycle`. When a `class-ref` joins more files to such a
tangle, both rules report: `dependency-cycle` the core, and this rule
the larger tangle.

For example, `a.gd` and `b.gd` form a tangle when `A` types a variable
as `B` and `B` extends `A`.

A file matching an `exempt` glob sits in no tangle, as in
`dependency-cycle`. Each rule reads its own `exempt`.

## Diagram

```mermaid
flowchart LR
    accDescr: On the left, a.gd names b.gd as a class and b.gd extends a.gd, which the rule flags as a cycle only through a class-ref. On the right, game/board.gd and game/card.gd preload each other, and game/pile.gd and board.gd name each other as classes, which makes one tangle in game/.
    subgraph first["Only through a class-ref"]
        a["a.gd"]:::script
        b["b.gd"]:::script
        a compile1@-->|class-ref| b
        b inheritance1@-->|extends| a
    end
    subgraph second["Tangle, in game/"]
        board["game/board.gd"]:::script
        card["game/card.gd"]:::script
        pile["game/pile.gd"]:::script
        board compile2@-->|preload| card
        card compile3@-->|preload| board
        pile compile4@-->|class-ref| board
        board compile5@-->|class-ref| pile
    end
```

## How to fix

Find a dependency on the cycle that you can cut. When a child node calls its parent, give the child a [signal](https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html) to emit instead, and let the parent connect to it. The child then no longer refers to the parent's script. When two scripts share code, move that code into a third script that both use.

Below, `Player` casts its parent to `Level` to add a point, and `Level` types its child as `Player`. After the fix, `Player` emits `coin_collected` and `Level` connects to it, so only `Level` depends on `Player`.

### :lucide-circle-x:{ .fix-before } Before

`player.gd`:

```gdscript
class_name Player
extends CharacterBody2D


func collect_coin() -> void:
	var level := get_parent() as Level
	level.add_score(1)
```

`level.gd`:

```gdscript
class_name Level
extends Node2D

var score := 0

@onready var player: Player = $Player


func add_score(points: int) -> void:
	score += points
```

### :lucide-circle-check:{ .fix-after } After

`player.gd`:

```gdscript
class_name Player
extends CharacterBody2D

signal coin_collected


func collect_coin() -> void:
	coin_collected.emit()
```

`level.gd`:

```gdscript
class_name Level
extends Node2D

var score := 0

@onready var player: Player = $Player


func _ready() -> void:
	player.coin_collected.connect(_on_player_coin_collected)


func _on_player_coin_collected() -> void:
	score += 1
```

## Why

Godot compiles a cycle that needs a `class-ref` dependency, a type hint or a use of a `class_name`, so it is no defect. It is still coupling: each script knows the other's type, and a change to one means checking the other. What the engine does, in source order (in the GDScript module):

- To resolve a type hint, the analyzer takes the other script only as far as its name and base class, the first of the cache's three solved stages.
- A cyclic reference is an error only when a class, type, member or function is still resolving when something needs it.
- An `extends` chain that loops back is an error.
- `preload` uses its own loader to permit cycles, since the regular resource loader rejects them.

A cycle couples its files, so you can't read, test, reuse or move one of them without the others. The Martin and import-linter sources state the rule for packages in other languages. gdarch applies it per file, since a Godot project has no package boundary.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `exempt` | `[]` | Project-relative globs of files that sit in no tangle, in the gitignore syntax of the top-level `exclude`. A directory stands for every file below it, and a glob with no `/` matches at any depth. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.class-ref-cycle]
level = "warn"
exempt = []
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per distinct file pair inside the tangle. A tangle passes only when every file pair inside it is baselined.

## Sources

- Verified: [Robert C. Martin, Granularity, the Acyclic Dependencies Principle](https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf). About C++ packages, not Godot.

  > THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

- Verified: [import-linter, Acyclic siblings contract](https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/). About Python packages, not Godot.

  > An acyclic siblings contract forbids dependency cycles between siblings.

- Verified: [Godot, Source of the GDScript analyzer](https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_analyzer.cpp#L613). The only cycle GDScript rejects is an `extends` chain that loops back.

  > Cyclic inheritance.

- Verified: [Godot, Source of the GDScript analyzer, preload](https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_analyzer.cpp#L4755-L4756). A `preload` cycle works only through this special loader.

  > A comment says the loader for a preload is separate on purpose: the regular resource loader detects and rejects cyclic references.

- Verified: [Godot, Source of the GDScript cache](https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_cache.h#L47-L53). The stages a script goes through. A type hint raises the other script only to `INHERITANCE_SOLVED`.

  > A parsed script goes through three solved stages in turn: inheritance, interface, then fully solved.
