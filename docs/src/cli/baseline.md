---
icon: lucide/archive
tags:
  - Reference
---

# :lucide-archive: `gdarch baseline`

Records the project's violations in `gdarch-baseline.json`.

<div class="termy" markdown>

```console
$ gdarch baseline --help
Record the project's violations in `gdarch-baseline.json`

Usage: gdarch baseline [OPTIONS] [PATH]

Arguments:
  [PATH]
          A path inside the project

          [default: .]

Options:
      --config <CONFIG>
          The config file to use instead of `gdarch.toml`

      --add
          Also record the violations the baseline doesn't hold yet

  -h, --help
          Print help (see a summary with '-h')

Writes `gdarch-baseline.json` next to the config file, or next to
`project.godot`. With no file yet, it records every violation. With a file, it
drops stale entries and lowers counts and values, and only `--add` records new
violations.

Examples:
  gdarch baseline        Record today's violations, or shrink the baseline
  gdarch baseline --add  Also record the new violations
```

</div>

## Arguments

### `[PATH]`

A path inside the project. The default is the current folder.

## Options

### `--config <CONFIG>`

Reads this config file instead of `gdarch.toml`. The baseline file sits next to it.

### `--add`

Also records the violations the baseline doesn't hold yet. Without it, a baseline that exists only shrinks.

## Examples

Record today's violations, or shrink the baseline:

```console
$ gdarch baseline
```

Also record the new violations:

```console
$ gdarch baseline --add
```

[Suppressions and baseline](../suppressions.md#the-baseline) explains the file, stale entries and when to update it.
