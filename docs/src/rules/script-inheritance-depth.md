---
tags:
  - Reference
  - Coupling
  - strict
---

# `script-inheritance-depth`

This class inherits through too many of your classes. You have to read them all to understand it, and a change to any of them can break it.

Flags a class more than `max` project classes deep in its `extends`
chain. A deep chain spreads one object's behavior over many files,
and a change near the top reaches every class below it.

The class counts itself and each project class it inherits, so a
script that extends `Node` is 1 deep. Engine classes don't count,
and neither do classes under `addons/`, whose chain the project
can't shorten.
Each inner class counts on its own. Only the class over `max` is
flagged, not the classes it inherits. The violation is file-level
and reports the measured depth.

```gdscript
# flagged, Boss is 4 project classes deep
class Actor:
    var speed := 120.0

class Mob extends Actor:
    var health := 3

class Enemy extends Mob:
    var damage := 1

class Boss extends Enemy:
    var phase := 1
```

```gdscript
# passes, Enemy is 3 project classes deep
class Actor:
    var speed := 120.0

class Mob extends Actor:
    var health := 3

class Enemy extends Mob:
    var damage := 1
```

## How to fix

Move what the deepest class adds into a node of its own, and add that node as a child of the scene that needs it. The child reaches its owner through an [exported property](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html). Keep [inheritance](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) for what every subclass shares.

Below, `Boss` extends `Enemy`, which extends `Mob` and then `Actor`, so `Boss` is 4 deep. After the fix, `BossPhases` is a node that changes the `Enemy` it exports, and no class is more than 3 deep.

### :lucide-circle-x:{ .fix-before } Before

`enemy.gd`:

```gdscript
class_name Enemy
extends Mob

@export var damage := 1
```

`boss.gd`:

```gdscript
class_name Boss
extends Enemy

var phase := 1


func enter_next_phase() -> void:
	phase += 1
	damage *= 2
```

### :lucide-circle-check:{ .fix-after } After

`boss_phases.gd`:

```gdscript
class_name BossPhases
extends Node

@export var enemy: Enemy

var phase := 1


func enter_next_phase() -> void:
	phase += 1
	enemy.damage *= 2
```

## Why

GDScript puts no limit on how long an `extends` chain gets. Each class in it adds members that the classes below inherit and may override, so reading one class means reading every file above it. Chidamber and Kemerer's depth of inheritance measures how many ancestors can affect a class, and the Gang of Four's advice is to favor composition over inheritance. Godot builds behavior that way: a scene adds a child node for each job. The .NET rule CA1501 flags a type five or more levels deep. Engine classes such as `CharacterBody2D` are part of every chain, so gdarch counts project classes only, and its default of 3 is its own choice.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max` | `3` | The most project classes deep a class may be, itself included. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.script-inheritance-depth]
level = "warn"
max = 3
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry with key `depth`, prefixed with the inner class and a `.` for an inner class, as in `Boss.depth`. It stores the measured depth, and the class passes while its depth stays at or below it.

## Sources

- Verified: [Shyam Chidamber and Chris F. Kemerer, Towards a Metrics Suite for Object Oriented Design](https://archive.org/stream/towardsmetricssu00chid/towardsmetricssu00chid_djvu.txt). The 1991 MIT working paper before the 1994 IEEE paper. It defines the depth and gives no number. Its depth counts ancestors, so it is one less than gdarch's.

  > DIT is a measure of how many ancestor classes can potentially affect this class.

- Loose: [Bill Venners, Design Principles from Design Patterns: A Conversation with Erich Gamma](https://www.artima.com/articles/design-principles-from-design-patterns). The Gang of Four principle, as Gamma discusses it ten years on. No number.

  > Favor object composition over class inheritance.

- Loose: [GDQuest, Composition](https://www.gdquest.com/library/glossary/composition/). Backs composition, not a depth. No number.

  > Godot is built on composition and promotes it.

- Loose: [Microsoft, CA1501: Avoid excessive inheritance](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1501). A .NET rule. It flags a type five or more levels deep.

  > Deeply nested type hierarchies can be difficult to follow, understand, and maintain.
