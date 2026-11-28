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
  gdarch rule                   List the built-in rules
  gdarch rule dependency-cycle  Print the page of one rule

Built-in rules:
  rule                      family       presets              default
  allowed-autoloads         coupling     none                 off
  dependency-cycle          coupling     recommended, strict  error
  editable-children         node access  strict               off
  fan-in                    coupling     strict               off
  fan-out                   coupling     strict               off
  folder-cycle              coupling     recommended, strict  error
  foreign-node-access       node access  strict               off
  layer-dependency          boundaries   recommended, strict  error
  local-bus-signal          signals      strict               off
  long-node-path            node access  strict               off
  missing-resource-path     boundaries   recommended, strict  error
  node-path-leaves-scene    node access  recommended, strict  error
  node-search               node access  strict               off
  port-only-use             boundaries   recommended, strict  error
  private-member-access     boundaries   strict               off
  protected-use             boundaries   recommended, strict  error
  public-interface          coupling     strict               off
  root-node-access          node access  recommended, strict  error
  scene-inheritance-depth   coupling     strict               off
  script-inheritance-depth  coupling     strict               off
  signal-bubbling           signals      recommended, strict  error
  signal-by-name            signals      recommended, strict  error
  static-var                coupling     strict               off
  upward-node-access        node access  recommended, strict  error
```

</div>

## Arguments

### `[ID]`

The rule to print, such as `dependency-cycle`. With no ID, `gdarch rule` lists every built-in rule with its family, its presets and its default level.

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
