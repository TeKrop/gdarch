---
tags:
  - Reference
  - Signals
  - recommended
  - strict
---

# `signal-by-name`

Godot looks this name up only when the line runs. If you rename or mistype the signal, the script still loads, then this line fails.

Flags `connect()` and `emit_signal()` called with a string or
`StringName` literal as the signal name. Godot only checks the name
when the line runs, so a typo or a renamed signal fails at that point
and not when the script loads.

```gdscript
%Resume.connect("pressed", _on_resume_pressed)  # flagged
connect(&"died", _on_died)                      # flagged
emit_signal("died")                             # flagged
%Resume.pressed.connect(_on_resume_pressed)     # passes
tree_exited.emit()                              # passes
connect(signal_name, _on_died)                  # passes, no literal
```

## How to fix

Use the [signal's property](https://docs.godotengine.org/en/4.8/classes/class_signal.html): `pressed.connect(handler)` instead of `connect("pressed", handler)`, and `closed.emit()` instead of `emit_signal("closed")`.

Below, `pause_menu.gd` connects its button and emits its own signal by name. After the fix, it uses both signal properties.

### :lucide-circle-x:{ .fix-before } Before

`pause_menu.gd`:

```gdscript
extends Control

signal closed


func _ready() -> void:
	%Resume.connect("pressed", _on_resume_pressed)


func _on_resume_pressed() -> void:
	emit_signal("closed")
```

### :lucide-circle-check:{ .fix-after } After

`pause_menu.gd`:

```gdscript
extends Control

signal closed


func _ready() -> void:
	%Resume.pressed.connect(_on_resume_pressed)


func _on_resume_pressed() -> void:
	closed.emit()
```

## Why

Godot 4 gives every signal a property, so a script can connect and emit it as `pressed.connect()` and `pressed.emit()`. Godot checks that property when it loads the script, and the editor completes it. The string form from Godot 3 still works, but Godot only looks the name up when the call runs. The `Object.connect` reference recommends the property form in GDScript.

## Settings

None besides `level`.

```toml
[rules]
signal-by-name = "error"
```

## Presets

Family: signals. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per call, keyed by the signal name.

## Sources

- Verified: [Godot, Object.connect](https://docs.godotengine.org/en/4.8/classes/class_object.html#class-object-method-connect). The `emit_signal()` reference makes no such recommendation.

  > In GDScript, it is generally recommended to connect signals with Signal.connect() instead.
