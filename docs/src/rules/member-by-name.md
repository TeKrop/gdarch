---
tags:
  - Reference
  - Coupling
  - strict
---

# `member-by-name`

Godot checks this name only when the line runs. If you rename or mistype the method or property, the script still loads, and the line errors or does nothing.

Flags `call()`, `callv()`, `call_deferred()`, `set()` and `get()`
called with a string or `StringName` literal as the member name, on
an object the script can tell. On a variable declared with no type,
it flags only `call()`, `callv()` and `call_deferred()`. Godot only
looks the name up when the line runs, so a renamed method is an
error at that point, and a renamed property does nothing in `set()`
and gives `null` in `get()`.

```gdscript
call_deferred("spawn")            # flagged
$Child.set("visible", false)      # flagged
spawn.call_deferred()             # passes
$Child.visible = false            # passes
stats.get("hp")                   # passes, stats is a Dictionary
set_deferred("visible", true)     # passes, no typed form
$Tree.get("parameters/playback")  # passes, a property path
```

gdarch follows a member chain through what each declaration says it
holds. `game.hud.call("refresh")` is flagged when `game` is a `Game`
and the script of `Game` declares `var hud: Hud`. A `call()` on an
autoload, or on a member that a parent script declares, is flagged
too. An element of a typed array or dictionary counts as its element
type, on its own or inside a chain such as `game.huds[0].title`, so the
`call()` below is flagged.

```gdscript
# flagged
var nodes: Array[Node]
func wake() -> void:
    nodes[0].call("spawn")
```

Below, `target` is a parameter declared with no type, so its `call()`
is flagged.

```gdscript
# flagged
func hit(target) -> void:
    target.call("take_damage")
```

Its `get()` passes, since such a variable most often holds a
`Dictionary`.

```gdscript
# passes, likely a Dictionary key
func heal(target) -> void:
    target.get("hp")
```

In a script that the top-level `test-files` lists, a name that starts
with `_` passes, since a test sometimes has to use private members.
`$Game.get("_parts")` passes there, and `$Page.set("compact", true)` is
still flagged.

With `flag-unknown-receivers = true`, the rule also flags `call()`,
`callv()` and `call_deferred()` on a receiver gdarch can't tell.

```gdscript
# passes, unless flag-unknown-receivers is on
var nodes: Array = []
func wake() -> void:
    nodes[0].call("spawn")
    $Hud.get_child(0).call("refresh")
```

Every receiver gdarch knows is a `Callable`, a `Dictionary` or a
`Variant` still passes. So does a project method that gdarch finds in
the script's own class, in a class it extends, on an object whose type
it can tell or on a `class_name`, as in `spawn.call_deferred("goblin")`
or `Util.log_it.call("x")`. Any other method is flagged, even when its
first argument is a real string. The usual case is an engine method, as
in `emit_signal.call_deferred("died")`.

## How to fix

Call the method or use the property directly. For a deferred call, use the method's [Callable](https://docs.godotengine.org/en/4.8/classes/class_callable.html): `spawn.call_deferred()` instead of `call_deferred("spawn")`.

Below, `spawner.gd` names a method and a property by strings. After the fix, it uses the method's `Callable` and the property.

### :lucide-circle-x:{ .fix-before } Before

`spawner.gd`:

```gdscript
extends Node2D


func _ready() -> void:
	call_deferred("spawn")


func spawn() -> void:
	$Enemy.set("visible", true)
```

### :lucide-circle-check:{ .fix-after } After

`spawner.gd`:

```gdscript
extends Node2D


func _ready() -> void:
	spawn.call_deferred()


func spawn() -> void:
	$Enemy.visible = true
```

## Why

A call such as `call("spawn")` hides the use of `spawn` from Godot and from gdarch. Godot looks the name up only when the line runs, so the script still loads after a rename. A missing method is then an error, but `set()` does nothing and `get()` gives `null`. The editor can't complete the name either. Every method has a typed form: `spawn()`, `spawn.call_deferred()` or `spawn.callv(args)`, and every property can be read and written directly. A receiver typed as a `Dictionary` or a `Callable` passes, since its `get()` takes a key and its `call()` an argument. A `Variant` and the `Callable` of a project method pass too. A receiver that gdarch can't tell passes unless `flag-unknown-receivers` is `true`, since it may hold a `Callable`. That is an element of an untyped array, the result of a method such as `get_child(0)`, or an engine method's `Callable` such as `emit_signal.call_deferred("died")`. It is also a member chain with a step whose declaration doesn't say what it holds, or with an engine object before the last step, as in `label.owner`. A property path such as `parameters/playback` has no typed form, so it passes. On a parameter, local, loop variable or member variable declared with no type, the rule flags `call()`, `callv()` and `call_deferred()` only, since its `get()` and `set()` most often take a `Dictionary` key. When such a variable holds a `Callable`, type it `Callable` and its `call()` passes.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `flag-unknown-receivers` | `false` | `true` also flags `call()`, `callv()` and `call_deferred()` with a string or `StringName` literal first on a receiver gdarch can't tell. `get()` and `set()` there still pass, since such a receiver most often holds a `Dictionary`. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.member-by-name]
level = "warn"
flag-unknown-receivers = false
```

## Presets

Family: coupling. Added in gdarch 0.2.1.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

One entry per call, keyed by the member name.

## Sources

- Loose: [Godot, Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html). It ranks a `Callable` above a method call and says nothing of names in strings.

  > Initialize a Callable property. Safer than a method as ownership of the method is unnecessary.

- Loose: [Godot, Godot interfaces](https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html). Its example labels `child.call("set_visible", false)` a dynamic lookup, next to `child.set_visible(false)`, and judges neither.

  > In the case of CanvasItem.visible, one can access the methods, set_visible and is_visible like any other method.
