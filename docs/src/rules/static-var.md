# `static-var`

Flags every `static var`, in any script, with or without
`class_name`. A static variable belongs to the class, so every
instance and every script that names the class reads and writes the
same value: it is global state. Inner classes and private caches
such as `_cache` are flagged too. `static func` and `const` pass.

Files that may keep static state go in `allow`.

The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html)
page offers `static var` as a way to share variables without an
autoload. gdarch counts both as global state, so the fix below uses a
custom resource, which that page also suggests for shared data.

```gdscript
# flagged
static var best := 0
```

```gdscript
# flagged, a private cache in an inner class
class Icons:
    static var _cache := {}
```

```gdscript
# passes
const MAX_SCORE := 999

static func clamp_score(score: int) -> int:
    return clampi(score, 0, MAX_SCORE)
```

## How to fix

Keep the state on an object that a scene owns, and hand it to the scripts that need it, through an [exported property](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html) or a method argument. A [custom resource](https://docs.godotengine.org/en/4.7/tutorials/scripting/resources.html#creating-your-own-resources) suits data that several scenes share.

Below, `game.gd` writes the best score to a static variable of `Score`. After the fix, `Score` is a resource with an exported `best`, and `game.gd` exports the `Score` it writes to.

### :lucide-circle-x:{ .fix-before } Before

`game.gd`:

```gdscript
extends Node


func _on_level_won(points: int) -> void:
	Score.best = maxi(Score.best, points)
```

`score.gd`:

```gdscript
class_name Score
extends RefCounted

static var best := 0
```

### :lucide-circle-check:{ .fix-after } After

`game.gd`:

```gdscript
extends Node

@export var score: Score


func _on_level_won(points: int) -> void:
	score.best = maxi(score.best, points)
```

`score.gd`:

```gdscript
class_name Score
extends Resource

@export var best := 0
```

## Why

GDScript 4.1 added `static var`. Its value lives on the class, so any script that names the class can change it, and it keeps its value between scenes and between tests. That is a global variable with a class name in front. Nystrom's chapter on singletons says such global state makes code harder to reason about and couples the code that shares it. gdarch flags private ones too, because every instance still shares them.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `allow` | `[]` | Project-relative globs of files whose static variables pass, in the gitignore syntax of the top-level `exclude`, anchored at the project root. A glob that matches no project file is a config error. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.static-var]
level = "warn"
allow = []
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per static variable, keyed by its name.

## Sources

- Verified: [Robert Nystrom, Game Programming Patterns, Singleton](https://gameprogrammingpatterns.com/singleton.html). The reasons that follow include "They make it harder to reason about code." and "They encourage coupling."

  > One lesson we learned is that global variables are bad for a variety of reasons:

- Verified: [Godot, GDScript reference, Static variables](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#static-variables). Backs the fact that the value is shared, not the advice against it.

  > This means that static variables share values between multiple instances, unlike regular member variables.
