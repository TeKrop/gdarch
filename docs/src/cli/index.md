---
icon: lucide/terminal
tags:
  - Reference
---

# :lucide-terminal: Command line

gdarch has five commands. Each has a page with its `--help`, its arguments and options, and examples.

<div class="termy" markdown>

```console
$ gdarch --help
Usage: gdarch [OPTIONS]
       gdarch <COMMAND>

Commands:
  check        Check a project's architecture
  baseline     Record the project's violations in `gdarch-baseline.json`
  init         Write a starter `gdarch.toml` next to `project.godot`
  rule         List the built-in rules, or print one rule's page
  completions  Print the shell completion script for SHELL
  help         Print this message or the help of the given subcommand(s)

Options:
      --schema-version  Print the schema version of `--format json`
  -h, --help            Print help
  -V, --version         Print version
```

</div>

| Command | What it does |
|---|---|
| [`gdarch check`](check.md) | Checks a project's architecture and reports the violations. |
| [`gdarch baseline`](baseline.md) | Records the project's violations in `gdarch-baseline.json`. |
| [`gdarch init`](init.md) | Writes a starter `gdarch.toml` next to `project.godot`. |
| [`gdarch rule`](rule.md) | Lists the built-in rules, or prints one rule's page. |
| [`gdarch completions`](completions.md) | Prints the completion script for bash, zsh, fish, PowerShell or elvish. |

## Options

### `--schema-version`

Prints the version of the `--format json` document's schema, then exits. See [Output formats and exit codes](../output.md#json).

### `-h`, `--help`

Prints the help. `-h` prints a summary, and `--help` prints the long form shown on each page.

### `-V`, `--version`

Prints gdarch's version.

## Running without a command

`gdarch` with no command prints this help and exits with code 2. `gdarch help <command>` prints the same text as `gdarch <command> --help`.
