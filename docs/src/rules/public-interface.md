---
tags:
  - Reference
  - Coupling
  - strict
---

# `public-interface`

Other files can use every public method, property and signal of this class. The more it has, the harder it is to change without breaking them.

Flags a class whose public members exceed a max: `func` and `static
func` against `max-methods`, `var` against `max-properties`, with
`@export` and `static` ones included, and `signal` against
`max-signals`. Every public member is something other files can
depend on, so a wide class is hard to change.

A member is public when its name has no leading `_`. Each inner class
counts its own members, and the file's class doesn't count them.
`const`, `enum`, inner classes and inherited members don't count.
A method that overrides one of a project base class doesn't count
either, since the base already declares it. The base can be any number
of levels up, or under `addons/`, and its method can be an `@abstract
func`.

Engine virtual methods such as `_ready` start with `_`, so they never
count, and Godot reports an error by default when a script method
overrides any other engine method. The violation is file-level and
reports the measured count, and how many overrides it leaves out.

The rule never flags a script that the top-level `test-files` lists,
since a test suite has one public method per test.

```gdscript
# flagged, 11 public signals
signal started
signal paused
signal resumed
signal stopped
signal won
signal lost
signal scored
signal died
signal respawned
signal leveled_up
signal quit
```

```gdscript
# passes, 10 public signals
signal started
signal paused
signal resumed
signal stopped
signal won
signal lost
signal scored
signal died
signal respawned
signal quit
signal _debug_toggled
const MAX_LIVES := 3
enum Phase { PLAY, PAUSE }

class Hud:
    signal shown
```

## How to fix

Split the class by what its callers use. Move a group of members that one kind of caller needs to its own script, and give it a [`class_name`](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#registering-named-classes) or keep it as a node of its own. Make members that only the class uses private with a leading `_`.

Below, with `max-methods = 3`, `inventory.gd` both holds the items and writes them to disk. After the fix, `inventory_file.gd` saves and loads an inventory, and `inventory.gd` keeps two methods.

### :lucide-circle-x:{ .fix-before } Before

`inventory.gd`:

```gdscript
class_name Inventory
extends Node

var items: Array[String] = []


func add(item: String) -> void:
	items.append(item)


func remove(item: String) -> void:
	items.erase(item)


func save(path: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_var(items)


func load_from(path: String) -> void:
	var file := FileAccess.open(path, FileAccess.READ)
	items.assign(file.get_var())
```

### :lucide-circle-check:{ .fix-after } After

`inventory.gd`:

```gdscript
class_name Inventory
extends Node

var items: Array[String] = []


func add(item: String) -> void:
	items.append(item)


func remove(item: String) -> void:
	items.erase(item)
```

`inventory_file.gd`:

```gdscript
class_name InventoryFile
extends RefCounted


static func save(inventory: Inventory, path: String) -> void:
	var file := FileAccess.open(path, FileAccess.WRITE)
	file.store_var(inventory.items)


static func load_into(inventory: Inventory, path: String) -> void:
	var file := FileAccess.open(path, FileAccess.READ)
	inventory.items.assign(file.get_var())
```

## Why

GDScript has no access control: every member without a leading `_` is part of what other scripts may call, read or connect to. A class with dozens of them is usually several classes in one file, and each caller makes it harder to change. pylint and gdlint cap public methods per class, at 20 in pylint. Nobody publishes a number for signals, so the 10 is gdarch's choice.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `max-methods` | `20` | The most public `func` and `static func` a class may declare, without the overrides of a project base class's methods. |
| `max-properties` | `20` | The most public `var` a class may declare. |
| `max-signals` | `10` | The most public `signal` a class may declare. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.public-interface]
level = "warn"
max-methods = 20
max-properties = 20
max-signals = 10
```

## Presets

Family: coupling. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`strict`](../presets.md#strict) | :lucide-triangle-alert:{ .level-warn } warn |

With no config, the rule's level is `off`.

## Baseline

A threshold entry per class and kind of member, with key `methods`, `properties` or `signals`, prefixed with the inner class and a `.` for an inner class, as in `Hud.signals`. It stores the measured count, and the class passes while its count stays at or below it.

## Sources

- Loose: [pylint, too-many-public-methods (R0904)](https://pylint.readthedocs.io/en/stable/user_guide/messages/refactor/too-many-public-methods.html). A Python linter. Its `max-public-methods` defaults to 20. It counts overrides, and gdarch doesn't.

  > Used when class has too many public methods, try to reduce this to get a simpler (and so easier to use) class.

- Loose: [gdtoolkit, Linter](https://github.com/Scony/godot-gdscript-toolkit/wiki/3.-Linter). No number on the page. No source gives one for properties or signals.

  > `max-public-methods` - validates maximum number of public methods (class-level functions).
