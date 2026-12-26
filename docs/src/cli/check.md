---
icon: lucide/search-check
tags:
  - Reference
---

# :lucide-search-check: `gdarch check`

Checks a project's architecture and reports its violations.

<div class="termy" markdown>

```console
$ gdarch check --help
Check a project's architecture

Usage: gdarch check [OPTIONS] [PATHS]...

Arguments:
  [PATHS]...
          Files and folders to report on. The whole project is still analyzed

Options:
      --config <CONFIG>
          The config file to use instead of `gdarch.toml`

      --format <FORMAT>
          How to write the violations

          Possible values:
          - concise: One line per violation
          - regular: Each violation, then its related lines indented below
          - full:    Snippets with carets, and every dependency inside a tangle
          - github:  GitHub Actions annotations
          - json:    One versioned document, with baselined violations kept
          - sarif:   A SARIF 2.1.0 log for GitHub code scanning

          [default: regular]

  -o, --output-file <FILE>
          Write the violations to this file, and only the summary to stdout

  -q, --quiet
          Leave the summary lines out of stdout

      --error <ID>
          Run a rule, or `all` rules, at `error`. The last flag for a rule wins

      --warn <ID>
          Run a rule, or `all` rules, at `warn`. The last flag for a rule wins

      --ignore <ID>
          Turn a rule, or `all` rules, off. The last flag for a rule wins

      --min-level <LEVEL>
          Leave lower-level violations out of the report. The exit code stays

          Possible values:
          - warn:  Report every violation
          - error: Report only `error` violations

          [default: warn]

      --statistics
          Count by rule, file, family and level

      --godot-version <X.Y>
          Check as this Godot version, not the one `project.godot` declares

          [possible values: 4.7, 4.8]

      --color <WHEN>
          When to color the output. `always` and `never` ignore the environment

          Possible values:
          - auto:   Color a terminal, but not under `NO_COLOR` or `TERM=dumb`
          - always: Always color, even when piped
          - never:  Never color

          [default: auto]

  -h, --help
          Print help (see a summary with '-h')

Analyzes the whole project, then reports the violations that touch the given
paths, or every violation with no path. Exits 1 when a violation is an error,
and 2 when the check can't run.

Examples:
  gdarch check                      Check the project in the current folder
  gdarch check scenes/player.gd     Report only what touches one file
  gdarch check --format github      Write GitHub Actions annotations
  gdarch check --error all          Fail on warnings too
  gdarch check --min-level error    Report only the errors
  gdarch check --statistics         Count by rule, file, family and level
  gdarch check --godot-version 4.7  Check as a given Godot version
  gdarch check -o report.txt        Write the violations to a file
```

</div>

## Arguments

### `[PATHS]...`

Files and folders to report on. gdarch still analyzes the whole project, then reports only the violations that touch these paths. With no path it reports every violation. Paths are relative to the current folder.

## Options

### `--config <CONFIG>`

Reads this config file instead of `gdarch.toml`. See [Configuration](../config.md).

### `--format <FORMAT>`

How to write the violations. The default is `regular`. [Output formats and exit codes](../output.md) shows each format and the JSON schema.

### `-o`, `--output-file <FILE>`

Writes the violations to this file in the `--format` format, without color, and replaces a file already there. The terminal then shows only the summary lines and, when they apply, the line naming the rules to read and the line on stale entries. In CI, `--format json -o report.json` keeps the document for a later step and a readable summary in the log. gdarch exits 2 if it can't write the file.

### `-q`, `--quiet`

Leaves out the summary lines, the line naming the rules and the line on stale entries. Every violation and stale entry still prints, `warn` level included. Warnings about the config or a script gdarch couldn't parse still go to stderr. `json` keeps its whole document, and `sarif` its whole log. With `-o`, the terminal gets nothing and the file still ends with the summary. The exit code doesn't change.

### `--error <ID>`, `--warn <ID>`, `--ignore <ID>`

Run a rule at `error` or `warn`, or turn it off, for this run only. The ID is a built-in or project rule, or `all` for every rule, the ones at `off` included. Each flag can repeat, and the last flag for a rule wins, so `--ignore all --error overloaded-script` runs only `overloaded-script`. They apply after the config (see [merge order](../config.md)) and change a rule's level, never its settings. `--error all` fails the run on every warning the baseline doesn't accept. A baseline entry whose rule only a flag turns off isn't stale, and the allows and `exclude` entries of such a rule don't warn. An ID that names no rule exits 2. `gdarch baseline` takes none of these flags.

### `--min-level <LEVEL>`

Leaves the violations below this level out of the report. `--min-level error` shows only what fails the run. Every rule still runs, the summary still counts the hidden warnings and adds `N warnings hidden`, and the exit code doesn't change. Every format hides the same violations, and `json` counts them in `summary.hidden`. The default is `warn`, which hides nothing.

### `--statistics`

Prints the counts of the violations instead of the violations, in four tables: by rule, by file, by family and by level. Each table lists the most frequent first, then by name. A `Total` line with the number of counted items follows the tables. It counts what the report would list. Stale baseline entries count under the `stale-baseline-entry` rule and the `baseline` family. A `[[forbid]]` rule's violations count under the `project rules` family. Baselined violations and the ones `--min-level` hides don't count. The summary lines still follow, and `-q` and `-o` work as they do with the violations. `--format concise`, `regular`, `full` and `github` print the same tables. `github` escapes each path as its annotations do and still writes the parse warning annotations. `--format json` or `sarif` with `--statistics` exits 2. The exit code doesn't change.

### `--godot-version <X.Y>`

Use this flag to check the project as another Godot version than the one `project.godot` declares in `config/features`. You can pass any Godot version gdarch supports, and any other value exits 2. When you pass the flag, gdarch prints no warning about the declared version. A Godot 3 project still exits 2. `gdarch baseline` doesn't take this flag, so a run against another version never rewrites your baseline.

### `--color <WHEN>`

When to color the output, warnings on stderr included. `auto`, the default, colors a terminal that supports it and follows `NO_COLOR`, `CLICOLOR_FORCE` and `TERM=dumb`, where `NO_COLOR` wins over `CLICOLOR_FORCE`. `always` colors the output even when it is piped, and `never` turns color off. Both ignore the environment. `json`, `github` and `sarif` never use color, and neither does the file `-o` writes.

## Examples

Check the project in the current folder:

```console
$ gdarch check
```

Report only what touches one file:

```console
$ gdarch check scenes/player.gd
```

Write GitHub Actions annotations:

```console
$ gdarch check --format github
```

Fail on warnings too:

```console
$ gdarch check --error all
```

Report only the errors:

```console
$ gdarch check --min-level error
```

See which rules and files have the most violations:

```console
$ gdarch check --statistics
Rules
  12  node-search
   3  overloaded-script

Files
   9  scenes/player.gd
   6  scenes/enemy.gd

Families
  12  node access
   3  coupling

Levels
  12  warning
   3  error

Total  15

Checked 41 files (30 gd, 8 tscn, 3 tres) in 0.12s
Found 3 errors and 12 warnings
Read a rule with gdarch rule <id>: node-search, overloaded-script
```

Check as Godot 4.7, whatever version the project declares:

```console
$ gdarch check --godot-version 4.7
```

Write the violations to a file, and only the summary to the terminal:

```console
$ gdarch check -o report.txt
```

## Exit codes

`0` when no error is left outside the baseline, `1` when one is, and `2` when the check can't run. [Exit codes](../output.md#exit-codes) lists the cases.
