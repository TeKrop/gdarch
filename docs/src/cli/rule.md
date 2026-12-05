---
icon: lucide/book-open
tags:
  - Reference
---

# :lucide-book-open: `gdarch rule`

Lists the built-in rules, or prints one rule's page.

<div class="termy" markdown>

```console
$ gdarch rule --help
List the built-in rules, or print one rule's page

Usage: gdarch rule [OPTIONS] [ID]

Arguments:
  [ID]
          The rule to print, such as `dependency-cycle`

Options:
      --color <WHEN>
          When to color the output. `always` and `never` ignore the environment

          Possible values:
          - auto:   Color a terminal, but not under `NO_COLOR` or `TERM=dumb`
          - always: Always color, even when piped
          - never:  Never color

          [default: auto]

  -h, --help
          Print help (see a summary with '-h')

Reads no project and no config, so the list holds only the built-in rules.

Examples:
  gdarch rule                   List the built-in rules and what each flags
  gdarch rule dependency-cycle  Print the page of one rule
```

</div>

## Arguments

### `[ID]`

The rule to print, such as `dependency-cycle`. With no ID, `gdarch rule` lists every built-in rule with its family, its presets, its default level and what it flags.

## Options

### `--color <WHEN>`

When to color the page, errors on stderr included. `auto`, the default, colors a terminal that supports it and follows `NO_COLOR`, `CLICOLOR_FORCE` and `TERM=dumb`, where `NO_COLOR` wins over `CLICOLOR_FORCE`. `always` colors the page even when it is piped, and `never` turns color off. Both ignore the environment.

## Examples

List the built-in rules:

```console
$ gdarch rule
```

Print the page of one rule:

```console
$ gdarch rule dependency-cycle
```

The command reads no project and no config, so the list holds only the built-in rules. [Rules](../rules/index.md) has a page for each rule.
