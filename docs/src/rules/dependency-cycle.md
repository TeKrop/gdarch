---
tags:
  - Reference
  - Coupling
  - recommended
  - strict
---

# `dependency-cycle`

These files depend on each other, directly or through one another. You can't read, test, reuse or move one without the others.

Flags each tangle: two or more project files that all reach each
other through dependencies other than a `class-ref`. Cut one
dependency on every cycle to fix it.

The violation sits on the tangle's first file in path order and lists
every dependency inside the tangle. A tangle made only of files under
`addons/` isn't reported, because the project can't fix it.

For example, `a.gd` and `b.gd` form a tangle when `A` preloads `B` and
`B` loads `A`. A file that others use but that uses none of them back,
such as a logger, stays out of every tangle. So does a pair where `A`
types a variable as `B` and `B` extends `A`, since that cycle needs the
`class-ref`. `class-ref-cycle` reports it.

A file matching an `exempt` glob is in no tangle, because the rule
drops its dependencies before it looks for tangles. That suits a hub,
such as an autoload that every subsystem calls back into, that you
accept in cycles for good. The other files of the hub's tangle can
still form smaller tangles, which the rule reports.

## Diagram

```mermaid
flowchart LR
    accDescr: On the left, a.gd names b.gd as a class and b.gd extends a.gd, which is no tangle. On the right, game/board.gd, game/card.gd and game/pile.gd depend on each other through preload, load, class-ref and extends, which is a tangle. board.gd also names log.gd, which stays outside the tangle.
    subgraph first["No tangle"]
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
        board compile3@-->|class-ref| pile
        card compile4@-->|preload| pile
        card runtime1@-->|load| board
        pile inheritance2@-->|extends| board
    end
    log["log.gd"]:::script
    board compile5@-->|class-ref| log
```

## How to fix

Find the dependency that points the wrong way. It is often the one from a child back to its owner, the script that creates or holds it. Then take the first answer that fits:

1. Do both sides use the same type or the same code? Move it into its own file, which both use.

2. Does the child only read values from its owner? Pass it the values, not the owner, as in `show_health(health: int)` instead of `show_health(player: Player)`.

3. Does the child tell its owner that something happened? Give the child a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) to emit, and let the owner connect to it.

> [!WARNING]
> Don't hide the cycle behind an untyped variable, a call by name or `get_parent()`. The child still needs its owner, even when gdarch no longer sees the dependency.

Other rules flag some of these:

- `upward-node-access`, in `recommended` and `strict`, flags a script that calls its own `get_parent()`.
- `member-by-name`, in `strict`, flags a call by name such as `level.call("add_score", 1)`. It misses some calls, such as one whose name isn't a literal, or `get()` and `set()` on an untyped variable.
- No rule flags a public member used on an untyped variable, as in `level.add_score(1)`.

The `class-ref-cycle` page shows a script before and after it takes the value.

Below, `item.gd` preloads `shop.gd` to call `earn`, and `shop.gd` preloads `item.gd` to create items. After the fix, `item.gd` emits `sold` and `shop.gd` connects to it, so only `shop.gd` depends on `item.gd`.

### :lucide-circle-x:{ .fix-before } Before

`shop.gd`:

```gdscript
extends Node

const Item := preload("res://item.gd")

var coins := 0


func add_item() -> Node:
	return Item.new()


func earn(amount: int) -> void:
	coins += amount
```

`item.gd`:

```gdscript
extends Node

const Shop := preload("res://shop.gd")


func sell(shop: Shop) -> void:
	shop.earn(1)
```

### :lucide-circle-check:{ .fix-after } After

`shop.gd`:

```gdscript
extends Node

const Item := preload("res://item.gd")

var coins := 0


func add_item() -> Node:
	var item := Item.new()
	item.sold.connect(_on_item_sold)
	return item


func _on_item_sold() -> void:
	coins += 1
```

`item.gd`:

```gdscript
extends Node

signal sold


func sell() -> void:
	sold.emit()
```

## Why

Godot doesn't stop most script cycles. GDScript 2.0 loads two scripts that `preload` each other, and a script that extends one that refers back to it. It rejects only an `extends` chain that loops back, and its editor refuses to instance a scene inside itself. A cycle couples its files, so you can't read, test, reuse or move one of them without the others. The Martin and import-linter sources state the rule for packages in other languages. gdarch applies it per file, since a Godot project has no package boundary.

A `class-ref` dependency, a type hint or a call to a `class_name`, is left out here. A tangle that needs one is reported by `class-ref-cycle`, in `strict`.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `exempt` | `[]` | Project-relative globs of files that are in no tangle, in the gitignore syntax of the top-level `exclude`. A directory stands for every file below it, and a glob with no `/` matches at any depth. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.dependency-cycle]
level = "error"
exempt = []
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per distinct file pair inside the tangle. A tangle passes only when every file pair inside it is baselined.

## Sources

- Verified: [Robert C. Martin, Granularity, the Acyclic Dependencies Principle](https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf). About C++ packages, not Godot.

  > THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

- Verified: [import-linter, Acyclic siblings contract](https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/). About Python packages, not Godot.

  > An acyclic siblings contract forbids dependency cycles between siblings.

- Verified: [Godot, Source of the GDScript analyzer](https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_analyzer.cpp#L645). The only cycle GDScript rejects is an `extends` chain that loops back.

  > Cyclic inheritance.

- Verified: [Godot, Source of the scene tree dock](https://github.com/godotengine/godot/blob/4.8-stable/editor/docks/scene_tree_dock.cpp#L395). The editor refuses to instance a scene inside itself.

  > Cannot instantiate the scene '%s' because the current scene exists within one of its nodes.
