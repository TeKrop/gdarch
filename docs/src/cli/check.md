---
icon: lucide/search-check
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

          [default: regular]

  -o, --output-file <FILE>
          Write the violations to this file, and only the summary to stdout

  -q, --quiet
          Print the violations without the summary

  -h, --help
          Print help (see a summary with '-h')

Analyzes the whole project, then reports the violations that touch the given
paths, or every violation with no path. Exits 1 when a violation is an error,
and 2 when the check can't run.

Examples:
  gdarch check                   Check the project in the current folder
  gdarch check scenes/player.gd  Report only what touches one file
  gdarch check --format github   Write GitHub Actions annotations
  gdarch check -o report.txt     Write the violations to a file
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

Prints the violations without the summary lines, the line naming the rules and the line on stale entries. Every violation still prints, warnings included. Warnings about the config or a script gdarch couldn't parse still go to stderr. `json` keeps its whole document. With `-o`, the terminal gets nothing and the file still ends with the summary. The exit code doesn't change.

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

Write the violations to a file, and only the summary to the terminal:

```console
$ gdarch check -o report.txt
```

## Exit codes

`0` when no error is left outside the baseline, `1` when one is, and `2` when the check can't run. [Exit codes](../output.md#exit-codes) lists the cases.
