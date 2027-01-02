---
tags:
  - Reference
  - Boundaries
  - recommended
  - strict
---

# `port-only-use`

This code names one subclass instead of the base class listed in `ports`. To switch to another subclass, you have to change this code too.

Flags code that names an adapter of a declared port, outside the
adapter's own file and the `wiring-scripts`. In a wiring script, it
flags only the type of what the script keeps and of a value that
already exists. A port is a script that says what the game needs, such
as saving and loading a score. An adapter is a script that `extends`
the port, directly or through another adapter, and does the work with
one technology. Code that names the port keeps working when the adapter
changes, and code that names the adapter doesn't.

A script names an adapter through its `class_name`, in a type hint, a
value or a `.new()` call, or through its path in `preload()` or
`load()`. An adapter that `extends` another adapter is an adapter
itself, so `extends` is allowed. Scenes and resources are no code, so a
scene may attach an adapter or set it on an `@export` variable. Using
an adapter through its autoload name isn't flagged either.

The top-level `wiring-scripts` choose the adapters: they create them and
hand them to the code that uses them, so they may name adapters. With no
`wiring-scripts`, only scenes, resources and autoloads choose adapters.

A wiring script still types what it keeps with the port. An adapter in
the type of a member variable, a parameter or a return value is flagged
there, `@export` variables included. So is a type that `:=` infers from
`FileStorage.new()`, `preload("file_storage.gd").new()` or
`as FileStorage`. A local variable may have the adapter's type, so the
script can configure the adapter before it hands it over. An enum or an
inner class of the adapter, as in `FileStorage.Mode`, isn't flagged. A
type written through a constant, as in
`const Adapter = preload("file_storage.gd")`, isn't either.

A wiring script doesn't get the adapter back from the port either. The
rule flags `storage is FileStorage` and `storage as FileStorage` there,
and a node lookup such as `$Storage as FileStorage`, since the scene
chose that adapter. A cast of what the script creates or loads passes,
as in `preload("file_storage.tscn").instantiate() as FileStorage`.

The rule also flags a local `var local: FileStorage = storage`, when
`storage` is a node lookup, or a variable or parameter that the script
types with a class other than an adapter. The local passes when gdarch
can't tell the class from that declaration: a value with no written type
or typed `Variant`, a type written through a constant, an inner class or
a dotted type. A function call, an element such as `storages[0]` and a
cast such as `$Storage as Storage` pass too.

A script that the top-level `test-files` lists may name adapters too,
since the test of an adapter has to create it.

For example, with `ports = ["storage/storage.gd"]`, `game.gd` writing
`var storage: FileStorage = FileStorage.new()` is flagged twice, for the
type hint and for the `.new()` call. `var storage: Storage` passes
when a scene or a wiring script sets it.

The rule passes when `ports` is empty.

## Diagram

```mermaid
flowchart TB
    accDescr: storage/storage.gd is the port, file_storage.gd extends it and cached_storage.gd extends file_storage.gd. game.gd naming the port passes, as do main.gd in wiring-scripts naming file_storage.gd and main.tscn attaching it. main.gd typing a member variable with file_storage.gd or casting an existing value to it is flagged. game.gd naming file_storage.gd or preloading cached_storage.gd is flagged.
    game["game.gd"]:::script
    main["main.gd, in wiring-scripts"]:::script
    scene["main.tscn"]:::scene
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    cached["storage/cached_storage.gd"]:::script
    file inheritance1@-->|extends| port
    cached inheritance2@-->|extends| file
    game compile1@-->|class-ref| port
    main compile2@-->|class-ref| file
    scene wiring1@-->|attaches| file
    game compile3@-.->|"class-ref (flagged)"| file
    game compile4@-.->|"preload (flagged)"| cached
    main compile5@-.->|"member type (flagged)"| file
    main compile6@-.->|"cast (flagged)"| file
```

## Examples

### A wiring script chooses the adapter

`main.gd` creates a `FileStorage` and passes it to `Game.new(storage)`, and `game.gd` takes it in `_init(storage: Storage)`. Only `main.gd` names the adapter, so switching to another storage changes `main.gd` alone. If `main.gd` keeps the storage in a member variable, it writes `var storage: Storage`, since `var storage: FileStorage` is flagged.

```toml
wiring-scripts = ["main.gd"]

[rules.port-only-use]
ports = ["storage/storage.gd"]
```

```mermaid
flowchart TB
    accDescr: main.gd, in wiring-scripts, names storage/file_storage.gd and game.gd. game.gd names only storage/storage.gd, the port that file_storage.gd extends. Nothing is flagged.
    main["main.gd, in wiring-scripts"]:::script
    game["game.gd"]:::script
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    file inheritance1@-->|extends| port
    main compile1@-->|class-ref| file
    main compile2@-->|class-ref| game
    game compile3@-->|class-ref| port
```

### The scene chooses the adapter

`Storage` extends `Resource`, and `game.gd` declares `@export var storage: Storage`. `game.tscn` sets that variable to a resource whose script is `file_storage.gd`, so no script names the adapter and `wiring-scripts` stays empty. Use this for a node that a scene creates, since `instantiate()` calls `_init()` with no arguments.

```toml
[rules.port-only-use]
ports = ["storage/storage.gd"]
```

```mermaid
flowchart TB
    accDescr: game.tscn attaches game.gd and storage/file_storage.gd. game.gd names only storage/storage.gd, the port that file_storage.gd extends. Nothing is flagged.
    scene["game.tscn"]:::scene
    game["game.gd"]:::script
    port["storage/storage.gd, the port"]:::script
    file["storage/file_storage.gd"]:::script
    file inheritance1@-->|extends| port
    scene wiring1@-->|attaches| game
    scene wiring2@-->|attaches| file
    game compile1@-->|class-ref| port
```

### Every port in one folder

`ports/*.gd` makes each script in `ports` a port, so a new port needs no config change. `game.gd` naming the adapter `MixerAudio` is flagged.

```toml
wiring-scripts = ["main.gd"]

[rules.port-only-use]
ports = ["ports/*.gd"]
```

```mermaid
flowchart TB
    accDescr: game.gd names the ports ports/storage.gd and ports/audio.gd, which passes. adapters/file_storage.gd and adapters/mixer_audio.gd extend them. game.gd naming adapters/mixer_audio.gd is flagged.
    game["game.gd"]:::script
    storage["ports/storage.gd"]:::script
    audio["ports/audio.gd"]:::script
    file["adapters/file_storage.gd"]:::script
    mixer["adapters/mixer_audio.gd"]:::script
    file inheritance1@-->|extends| storage
    mixer inheritance2@-->|extends| audio
    game compile1@-->|class-ref| storage
    game compile2@-->|class-ref| audio
    game compile3@-.->|"class-ref (flagged)"| mixer
```

## How to fix

Type the variable, parameter or return value with the port's `class_name`, and create the adapter in a script listed in `wiring-scripts` or set it in a scene. The [GDScript reference](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) shows how a script extends another, and how a value of the child class fits a variable typed with the parent.

This is dependency injection, since `game.gd` gets its storage from outside instead of creating it. Constructor injection passes the adapter to `_init()`, and setter injection sets a variable after `new()`.

Below, `game.gd` creates a `FileStorage` and types its `storage` variable with it. After the fix, `game.gd` types it with the port `Storage`, and `main.gd`, listed in `wiring-scripts`, creates the adapter and sets it.

### :lucide-circle-x:{ .fix-before } Before

`game.gd`:

```gdscript
extends Node

var storage: FileStorage = FileStorage.new()


func end(score: int) -> void:
	storage.save(score)
```

### :lucide-circle-check:{ .fix-after } After

`gdarch.toml`:

```ini
preset = "only"
wiring-scripts = ["main.gd"]

[presets.only]

[rules.port-only-use]
level = "error"
ports = ["storage/storage.gd"]
```

`game.gd`:

```gdscript
extends Node

var storage: Storage


func end(score: int) -> void:
	storage.save(score)
```

`main.gd`:

```gdscript
extends Node


func _ready() -> void:
	var game := preload("res://game.gd").new()
	game.storage = FileStorage.new()
	add_child(game)
```

## Why

Godot lets any script name any `class_name`, so nothing stops game code from reaching past a port to the adapter behind it. Cockburn's hexagonal architecture keeps the application ignorant of what sits behind each port, so an adapter can change without the application changing. In GDScript a port is a base script and an adapter extends it, so gdarch finds adapters through `extends`. Handing a script the adapter it uses, instead of letting it create one, is Fowler's dependency injection. Some place has to choose the adapter, and Seemann calls it the composition root. In Godot it is a scene, an autoload or a script that creates the adapter, and gdarch's top-level `wiring-scripts` setting names those scripts.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `ports` | `[]` | Project-relative globs of the port scripts, such as `"storage/storage.gd"` or `"ports/*.gd"`, anchored at the project root. A glob that matches no project file, or matches a file that isn't a `.gd` script, is a config error. A port that no script extends gives a config warning. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.port-only-use]
level = "error"
ports = []
```

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry keyed by the adapter's path, at the file that names it.

## Sources

- Verified: [Alistair Cockburn, Hexagonal architecture](https://alistair.cockburn.us/hexagonal-architecture/). Verified for ports and adapters. The `wiring-scripts` setting is gdarch's choice.

  > The application is blissfully ignorant of the nature of the input device.

- Verified: [Martin Fowler, Inversion of Control Containers and the Dependency Injection pattern](https://martinfowler.com/articles/injection.html). About Java containers. GDScript has no interfaces, so a port is a base script.

  > The names I'm using for them are Constructor Injection, Setter Injection, and Interface Injection.

- Loose: [Mark Seemann, Composition Root](https://blog.ploeh.dk/2011/07/28/CompositionRoot/). About .NET applications, which have one root. `wiring-scripts` may list several scripts, and scenes also choose adapters.

  > A Composition Root is a (preferably) unique location in an application where modules are composed together.
