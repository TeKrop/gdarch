---
icon: lucide/book-open
---

# :lucide-book-open: `gdarch rule`

Lists the built-in rules, or prints one rule's page.

<div class="termy" markdown>

```console
$ gdarch rule --help
List the built-in rules, or print one rule's page

Usage: gdarch rule [ID]

Arguments:
  [ID]
          The rule to print, such as `dependency-cycle`

Options:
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
