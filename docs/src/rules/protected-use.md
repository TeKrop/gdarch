---
tags:
  - Reference
  - Boundaries
  - recommended
  - strict
---

# `protected-use`

Your config lets only some files use the protected one, and this file isn't in `allow`. A change to the protected file can now break this one.

Flags a direct dependency into protected files from a file that may
not use them. Each entry of `protected` lists its protected files in
`paths` and the files that may use them in `allow`. The protected
files of one entry may always use each other, and `allow = []` makes
them private to that entry.

When several entries cover a file, a dependency on it must pass every
one. Every mechanism counts, `autoload` included, and each dependency
is one violation. A dependency that also goes against the layers of
`layer-dependency` is flagged by both rules.

For example, with `paths = ["addons/fmod"]` and `allow = ["app/audio"]`,
`app/game.gd` preloading `addons/fmod/fmod.gd` is flagged, and
`app/audio/music.gd` doing the same passes.

The rule passes when `protected` is empty.

To say that some files may not use others, with every other file
free to use them, write a `forbidden-use` entry instead of listing
every other folder in `allow`.

## Diagram

```mermaid
flowchart TB
    accDescr: Two protected folders, addons/fmod and app/magik/internal. app/audio/music.gd preloads addons/fmod/fmod.gd and bank.gd inside the folder uses it too, which passes. app/game.gd using fmod.gd through an autoload is flagged. Inside app/magik/internal, glyph.gd names rune.gd, which passes, and app/magik/spell.gd naming rune.gd is flagged.
    game["app/game.gd"]:::script
    music["app/audio/music.gd"]:::script
    spell["app/magik/spell.gd"]:::script
    subgraph fmod["Protected: addons/fmod"]
        api["addons/fmod/fmod.gd"]:::script
        bank["addons/fmod/bank.gd"]:::script
    end
    subgraph internal["Protected: app/magik/internal"]
        rune["app/magik/internal/rune.gd"]:::script
        glyph["app/magik/internal/glyph.gd"]:::script
    end
    music compile1@-->|preload| api
    bank compile2@-->|preload| api
    glyph compile3@-->|class-ref| rune
    game runtime1@-.->|"autoload (flagged)"| api
    spell compile4@-.->|"class-ref (flagged)"| rune
    class api,bank addon
```

## Examples

### An addon behind one folder

Only `app/audio` may use the `addons/fmod` addon, so the rest of the game goes through `app/audio`, and replacing the addon changes that folder alone.

```toml
[[rules.protected-use.protected]]
paths = ["addons/fmod"]
allow = ["app/audio"]
```

```mermaid
flowchart TB
    accDescr: app/game.gd names app/audio/music.gd, which preloads addons/fmod/fmod.gd. game.gd preloading fmod.gd directly is flagged.
    game["app/game.gd"]:::script
    music["app/audio/music.gd"]:::script
    api["addons/fmod/fmod.gd"]:::script
    game compile1@-->|class-ref| music
    music compile2@-->|preload| api
    game compile3@-.->|"preload (flagged)"| api
    class api addon
```

### A private folder

`allow = []` keeps the files of `app/magik/internal` to themselves: `glyph.gd` may use `rune.gd`, and `spell.gd`, one folder up, may not. To let `app/magik` use them too, write `allow = ["app/magik"]`.

```toml
[[rules.protected-use.protected]]
paths = ["app/magik/internal"]
allow = []
```

```mermaid
flowchart TB
    accDescr: app/magik/internal/glyph.gd names rune.gd in the same folder, which passes. app/magik/spell.gd naming rune.gd from outside the folder is flagged.
    spell["app/magik/spell.gd"]:::script
    rune["app/magik/internal/rune.gd"]:::script
    glyph["app/magik/internal/glyph.gd"]:::script
    glyph compile1@-->|class-ref| rune
    spell compile2@-.->|"class-ref (flagged)"| rune
```

## How to fix

Use what an allowed file offers instead of the protected file. When no allowed file offers it yet, add a function there that does the work, or emit a [signal](https://docs.godotengine.org/en/4.8/getting_started/step_by_step/signals.html) that an allowed file handles.

Below, `app/game.gd` calls the `fmod` addon's `FmodApi` to play a sound. After the fix, `app/audio/audio.gd`, which `allow` lists, wraps the addon, and `game.gd` calls it.

### :lucide-circle-x:{ .fix-before } Before

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules.protected-use]
level = "error"

[[rules.protected-use.protected]]
paths = ["addons/fmod"]
allow = ["app/audio"]
```

`app/game.gd`:

```gdscript
extends Node


func _ready() -> void:
	FmodApi.play("start")
```

### :lucide-circle-check:{ .fix-after } After

`app/game.gd`:

```gdscript
extends Node


func _ready() -> void:
	Audio.play("start")
```

`app/audio/audio.gd`:

```gdscript
class_name Audio
extends RefCounted


static func play(event: String) -> void:
	FmodApi.play(event)
```

## Why

Godot lets any script name any `class_name`, preload any path and call any autoload, so an addon or a folder's internals end up used all over the project. import-linter's protected contract keeps a Python module to the importers on its allow-list, and gdarch applies it to Godot files. With one folder in front of an addon, an addon update or swap touches that folder only.

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `protected` | `[]` | The protected entries, each a `[[rules.protected-use.protected]]` table with the fields below. An entry with no `paths`, a `paths` or `allow` entry that matches no project file, and an `allow` entry inside its own entry's `paths` are config errors. An `allow` entry that no dependency into the protected files uses gives a config warning. |

In `gdarch.toml`, with each setting at its default:

```toml
[rules.protected-use]
level = "error"
```

[Examples](#examples) shows `protected` tables.

### Fields of a `protected` entry

| Field | Default | Meaning |
|---|---|---|
| `paths` | required | Project-relative globs of the protected files, in gitignore syntax, anchored at the project root. These files may use each other. |
| `allow` | required | Project-relative globs of the other files that may use the protected files. `[]` makes them private. |

## Presets

Family: boundaries. Added in gdarch 0.1.0.

| Preset | Level |
|---|---|
| [`recommended`](../presets.md#recommended) | :lucide-circle-x:{ .level-error } error |
| [`strict`](../presets.md#strict) | :lucide-circle-x:{ .level-error } error |

With no config, the rule's level is `error`.

## Baseline

One entry per dependency, keyed by its target's path, at the file that depends.

## Sources

- Verified: [import-linter, Protected contract](https://import-linter.readthedocs.io/en/stable/contract_types/protected/). About Python packages. Files inside `paths` using each other is the contract's `as_packages` default.

  > Protected contracts prevent modules from being directly imported, except by modules in an allow-list.
