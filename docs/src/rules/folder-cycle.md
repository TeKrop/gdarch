---
tags:
  - Reference
  - Coupling
  - recommended
  - strict
---

# `folder-cycle`

Flags each tangle of folder groups: two or more groups in the same
folder that all reach each other through dependencies, even when no
file pair forms a cycle. Cut or move dependencies until the groups
depend one way.

Every folder, the project root included, splits into folder groups:
each subfolder with every file below it, and the files directly in
the folder as one more group, named after the folder (`.` for the
root). A file pair is compared only in the deepest folder that holds
both files. `addons/` is never a folder group, and dependencies to or
from it don't count.

For example, `app/magik/magik.gd` preloads `app/magik/spells/fire.gd`,
and `app/magik/spells/ice.gd` extends `app/magik/base.gd`. No file
reaches back to the file that uses it, but the group `app/magik` and
the group `app/magik/spells` depend on each other. `ui/hud.gd` uses
`app/magik` too, and stays out of the tangle because nothing in `app`
uses `ui`.

## Diagram

```mermaid
flowchart LR
    accDescr: Inside app/magik, magik.gd preloads app/magik/spells/fire.gd, and spells/ice.gd extends app/magik/base.gd, so the folders app/magik and app/magik/spells depend on each other, which is flagged. ui/hud.gd preloading magik.gd adds no folder cycle and passes.
    subgraph flagged["Tangle in app/magik"]
        subgraph loose["app/magik"]
            magik["app/magik/magik.gd"]:::script
            base["app/magik/base.gd"]:::script
        end
        subgraph spells["app/magik/spells"]
            fire["app/magik/spells/fire.gd"]:::script
            ice["app/magik/spells/ice.gd"]:::script
        end
        magik compile1@-->|preload| fire
        ice inheritance1@-->|extends| base
    end
    subgraph clean["Passes"]
        hud["ui/hud.gd"]:::script
    end
    hud compile2@-->|preload| magik
```

## How to fix

Find the dependency that points the wrong way, and move the file it points to into a folder that both sides may use. A script with a [`class_name`](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#registering-named-classes) keeps its name when it moves, so the scripts that use it by name don't change.

Below, `ui/health_bar.gd` uses `Damage` from `combat`, and `Damage` uses `Palette` from `ui`, so `combat` and `ui` depend on each other. After the fix, `palette.gd` sits in `theme`, and `ui` depends on `combat`, which depends on `theme`.

### :lucide-circle-x:{ .fix-before } Before

`combat/damage.gd`:

```gdscript
class_name Damage
extends Node


static func color_for(amount: int) -> Color:
	return Palette.HURT if amount > 0 else Palette.HEAL
```

`ui/health_bar.gd`:

```gdscript
extends ProgressBar


func show_hit(amount: int) -> void:
	value -= amount
	modulate = Damage.color_for(amount)
```

`ui/palette.gd`:

```gdscript
class_name Palette
extends RefCounted

const HURT := Color.RED
const HEAL := Color.GREEN
```

### :lucide-circle-check:{ .fix-after } After

`combat/damage.gd`:

```gdscript
class_name Damage
extends Node


static func color_for(amount: int) -> Color:
	return Palette.HURT if amount > 0 else Palette.HEAL
```

`ui/health_bar.gd`:

```gdscript
extends ProgressBar


func show_hit(amount: int) -> void:
	value -= amount
	modulate = Damage.color_for(amount)
```

`theme/palette.gd`:

```gdscript
class_name Palette
extends RefCounted

const HURT := Color.RED
const HEAL := Color.GREEN
```

## Why

Godot has no packages, so nothing stops two folders from using each other. A folder is the closest thing a Godot project has to a package: you move it, reuse it in another project or hand it to another team as a whole. When two folders depend on each other, you can't do any of that to one of them without the other. The Martin and import-linter sources state the rule for packages in other languages. gdarch compares sibling folders at every depth, as import-linter's acyclic siblings contract does.

## Settings

None besides `level`.

```toml
[rules]
folder-cycle = "error"
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per distinct file pair between the tangle's folder groups. A tangle passes only when every such file pair is baselined.

## Sources

- Verified: [Robert C. Martin, Granularity, the Acyclic Dependencies Principle](https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf). About C++ packages, not Godot.

  > THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

- Verified: [import-linter, Acyclic siblings contract](https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/). About Python packages, not Godot. gdarch has none of the contract's `ancestors`, `depth` or `skip_descendants` settings: `exclude` and the baseline do their job.

  > An acyclic siblings contract forbids dependency cycles between siblings.
