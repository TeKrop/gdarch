# `port-only-use`

Flags code that names an adapter of a declared port outside the
adapter's own file. A port is a script that says what the game needs,
such as saving and loading a score. An adapter is a script that
`extends` the port, directly or through another adapter, and does the
work with one technology. Code that names the port keeps working when
the adapter changes, and code that names the adapter doesn't.

A script names an adapter through its `class_name` in a type hint or
a value, or through its path in `preload()` or `load()`. `X.new()` is
allowed anywhere, because some file has to create the adapter, but
`preload("adapter.gd").new()` names the path and is flagged. Using the
adapter through an autoload name isn't flagged. An
adapter that `extends` another adapter is an adapter itself, so
`extends` is allowed too. Scenes and resources are no code, so a scene
may attach an adapter.

For example, with `ports = ["storage/storage.gd"]`, `game.gd` writing
`var storage: FileStorage = FileStorage.new()` is flagged once, for the
type hint. `var storage: Storage = FileStorage.new()` passes.

The rule passes when `ports` is empty.

## How to fix

Type the variable, parameter or return value with the port's `class_name`, and keep the adapter's name in the `.new()` call that creates it. The [GDScript reference](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) shows how a script extends another, and how a value of the child class fits a variable typed with the parent.

Below, `game.gd` types its `storage` variable with the adapter `FileStorage`. After the fix, it types it with the port `Storage`.

### ❌ Before

`game.gd`:

```gdscript
extends Node

var storage: FileStorage = FileStorage.new()


func end(score: int) -> void:
	storage.save(score)
```

### ✅ After

`game.gd`:

```gdscript
extends Node

var storage: Storage = FileStorage.new()


func end(score: int) -> void:
	storage.save(score)
```

## Why

Godot lets any script name any `class_name`, so nothing stops game code from reaching past a port to the adapter behind it. Cockburn's hexagonal architecture keeps the application ignorant of what sits behind each port, so an adapter can change without the application changing. In GDScript a port is a base script and an adapter extends it, so gdarch finds adapters through `extends`. Allowing `X.new()` anywhere is gdarch's choice: the file that builds the adapter is the one place that has to know it.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `ports` | `[]` | Project-relative paths of the port scripts, such as `"app/storage/storage.gd"`. A path that matches no project file, or matches a file that isn't a `.gd` script, is a config error. A port that no script extends gives a config warning. |

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | error |
| [`strict`](../presets.md#strict) | error |

With no config, the rule's level is `error`.

## Baseline

One entry keyed by the adapter's path, at the file that names it.

## Sources

- Verified: [Alistair Cockburn, Hexagonal architecture](https://alistair.cockburn.us/hexagonal-architecture/). Verified for ports and adapters. Allowing `.new()` anywhere is gdarch's choice.

  > The application is blissfully ignorant of the nature of the input device.
