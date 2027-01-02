---
tags:
  - Reference
  - Coupling
  - strict
---

# `static-var`

Any script can change this value, and it carries over from one scene or test to the next. That makes the code that uses it hard to follow.

Flags every public `static var`, in any script, with or without
`class_name`. A static variable belongs to the class, so every
instance and every script that names the class reads and writes the
same value: it is global state. Inner classes are checked too.
`static func` and `const` pass.

A private `static var`, whose name starts with `_`, passes, so a cache
such as `_cache` needs no suppression. This relies on
`private-member-access`, which flags a script that reads or writes
`Icons._cache`. gdarch doesn't flag such an access in a file that
`private-member-access` excludes or that `test-files` lists, or
anywhere when `private-member-access` is `off`. Neither rule flags a
subclass that uses the bare name `_cache`.

Files that may keep static state go in the rule's `exclude`.

The [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html)
page offers `static var` as a way to share variables without an
autoload. gdarch counts both as global state, so the fix below uses a
custom resource, which that page also suggests for shared data.

```gdscript
# flagged
static var best := 0
```

```gdscript
# flagged, in an inner class
class Icons:
    static var cache := {}
```

```gdscript
# passes, a private cache
static var _cache := {}
```

```gdscript
# passes
const MAX_SCORE := 999

static func clamp_score(score: int) -> int:
    return clampi(score, 0, MAX_SCORE)
```

## How to fix

Keep the state on an object that a scene owns, and hand it to the scripts that need it, through an [exported property](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html) or a method argument. A [custom resource](https://docs.godotengine.org/en/4.8/tutorials/scripting/resources.html#creating-your-own-resources) suits data that several scenes share.

Instead of a global:

| Need | Instead of a global |
|---|---|
| State for one level or screen | A variable on the scene's root, read through `owner` or set on an `@export` |
| Data shared by several scenes | A `Resource` (`.tres`) on an `@export`. Loads of the same path share one instance |
| A service (audio, saves) | Created in a script listed in `wiring-scripts` and passed in, as [`port-only-use`](port-only-use.md) describes |
| Global on purpose | An autoload in `allow`, or a `static var` file in `exclude` |

Loads of one path share an instance because Godot's `ResourceLoader` returns the cached instance for a path it has loaded (`core/io/resource_loader.cpp`, 4.7-stable and 4.8-stable, lines 800-808). The first row follows the [autoloads versus regular nodes](https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html) page: "Store the data in an object to which each node has access, for example using the owner property to access the scene's root node."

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

GDScript 4.1 added `static var`. Its value lives on the class, so any script that names the class can change it, and it keeps its value between scenes and between tests. That is a global variable with a class name in front. Nystrom's chapter on singletons says such global state makes code harder to reason about and couples the code that shares it. Every instance shares a private one too, but its name tells other scripts to leave it alone, so gdarch passes it.

## Settings

None besides `level`.

```toml
[rules]
static-var = "warn"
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

- Verified: [Godot, GDScript reference, Static variables](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#static-variables). Backs the fact that the value is shared, not the advice against it.

  > This means that static variables share values between multiple instances, unlike regular member variables.
