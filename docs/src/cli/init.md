---
icon: lucide/file-plus
tags:
  - Reference
---

# :lucide-file-plus: `gdarch init`

Writes a starter `gdarch.toml` next to `project.godot`.

<div class="termy" markdown>

```console
$ gdarch init --help
Write a starter `gdarch.toml` next to `project.godot`

Usage: gdarch init [PATH]

Arguments:
  [PATH]
          A path inside the project

          [default: .]

Options:
  -h, --help
          Print help (see a summary with '-h')

Writes `gdarch.toml` with `preset = "recommended"` next to the `project.godot`
that PATH is in. It never overwrites an existing file.

Examples:
  gdarch init             Write the config of the project in the current folder
  gdarch init ../my-game  Write the config of another project
```

</div>

## Arguments

### `[PATH]`

A path inside the project. The default is the current folder. gdarch writes the file next to the `project.godot` that this path is in.

## Examples

Write the config of the project in the current folder:

```console
$ gdarch init
```

Write the config of another project:

```console
$ gdarch init ../my-game
```

The file holds `preset = "recommended"`. gdarch never overwrites an existing `gdarch.toml`. [Presets](../presets.md) lists the other presets, and [Configuration](../config.md) every key.
