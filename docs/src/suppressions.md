---
icon: lucide/eye-off
tags:
  - Reference
---

# :lucide-eye-off: Suppressions and baseline

gdarch has three ways to accept a violation instead of fixing it:

| Tool | Where it lives | Use it for |
|---|---|---|
| [Inline allow](#inline-allows) | A `# gdarch:allow` comment in a `.gd` file | One place in a script that breaks a rule on purpose, with the reason next to it |
| [Per-rule `exclude`](#per-rule-exclude) | A rule's entry in `gdarch.toml` | Files or folders where a rule never applies |
| [Baseline](#the-baseline) | `gdarch-baseline.json` | Violations the project has today and should fix over time |

An allow and an `exclude` accept a violation for good. The baseline accepts it until the code changes, and it only shrinks.

## Inline allows

An allow is a `#` comment that names one or more rule IDs, then `--` and a reason:

```gdscript
# gdarch:allow foreign-node-access, private-member-access -- the HUD owns this panel until the split
var label := hud._title_label

var p := get_parent()  # gdarch:allow upward-node-access -- tool script, runs in the editor only
```

- On its own line, an allow covers the next line that holds code. gdarch skips blank lines and other comments to find it.
- At the end of a line, an allow covers that line.
- Several IDs share one reason. Built-in rule IDs and [project rule](project-rules.md) IDs both work.
- A `##` doc comment is never an allow.

### File-level violations

`overloaded-script`, `public-interface` and `script-inheritance-depth` report on a whole file, with no line. To allow one, put the comment in the file's header, the comment lines before the first line of code:

```gdscript
# gdarch:allow public-interface -- one method per kind of log line
extends Node
```

An allow on a line of code never covers a file-level violation.

### Mistakes

A comment whose text starts with `gdarch:allow` must follow the syntax. A missing or empty reason, an unknown rule ID or any other malformed allow gives a warning, and the check goes on:

```text
warning: bad.gd:3:47: unknown rule `no-such-rule` in `gdarch:allow`
```

A malformed allow covers nothing. An unknown ID covers nothing either, and the other IDs of the same comment still apply. The violation a typo meant to hide still shows, so the typo can't go unseen.

### What has no inline allow

- `.tscn` and `.tres` files, and `project.godot`. Godot drops comments when it saves a text resource, so an allow there wouldn't last. gdarch ignores a `;` comment that looks like one. Use [`exclude`](#per-rule-exclude) instead.
- `dependency-cycle` and `folder-cycle` violations. A cycle spans several files and has no line. Use `exclude` or the baseline.

## Per-rule `exclude`

Every rule, built-in or project, takes an `exclude` list in `gdarch.toml`. Each entry is a glob relative to the project root, and a folder stands for every file below it:

```toml
[rules]
# The logger has one method per kind of log line.
public-interface = { exclude = ["app/log"] }
# magik is a third-party folder we don't refactor.
folder-cycle = { exclude = ["app/magik"] }
dependency-cycle = { exclude = ["app/magik"] }
```

The rule still reads excluded files, so their dependencies still count for other files. It reports no violation on them.

`exclude` drops a violation only when every path it names matches. A `dependency-cycle` violation names each file in the cycle, so `dependency-cycle = { exclude = ["app/magik"] }` accepts a cycle that stays inside `magik`, and a cycle that reaches outside it still fails.

`exclude` has no reason field. Write the reason in a TOML comment above the entry.

> [!NOTE]
> A per-rule `exclude` is not the top-level `exclude`. The top-level key removes files from the project, so no rule reads them. For your tests, the top-level `test-files` keeps them in the project and turns off the rules that don't suit a test. [Configuration](config.md) lists both.

## Unused allows and entries

An allow that covers no violation, and an `exclude` entry that excludes none, give a warning on stderr:

```text
warning: loud.gd:3:55: `gdarch:allow overloaded-script` covers no violation
warning: gdarch.toml:7:20: dependency-cycle: exclude entry `nothing` excludes no violation
```

Each ID of an allow counts on its own, and the warning names the ID that covered nothing. Remove it once the code it allowed is gone. A warning never changes the exit code.

gdarch doesn't warn about the allows of a rule that is `off`, so switching to a smaller preset doesn't print a warning for each of them. An `exclude` entry of a rule that is `off` gives one warning instead: `` `overloaded-script` is off, so its settings do nothing ``.

When you name files or folders on `gdarch check`, an unused allow warns only when its script is among them, and an unused `exclude` entry only when it matches a file among them.

## The baseline

A project that has run without gdarch often has many violations on its first run, and fixing them all before CI can pass isn't realistic. The baseline records the violations the project has today, so the check reports only new ones.

A new violation fails the run only when its rule is at `error`. To fail on new warnings too, run `gdarch check --error all`. That flag also runs the rules at `off`, whose violations `gdarch baseline` didn't record. To leave those rules off, set the rules you want to `error` in `gdarch.toml` instead.

### The file

`gdarch baseline` writes `gdarch-baseline.json` next to the config file the run uses, or next to `project.godot` when there's no config file. Commit it. Each entry is a rule, a path, a key and how many violations it allows:

```json
{
  "tool": "gdarch",
  "baseline_version": 1,
  "entries": [
    {
      "rule": "overloaded-script",
      "path": "hub.gd",
      "key": "overloaded-script",
      "value": 2
    },
    {
      "rule": "node-search",
      "path": "grown.gd",
      "key": "find_child(\"Player\")",
      "count": 2
    }
  ]
}
```

The key is readable text, never a line number, so an entry survives edits above the violation. Each rule's page has a Baseline section that says what its key is, for example [`node-search`](rules/node-search.md#baseline). A `dependency-cycle` or `folder-cycle` violation has one entry per pair of files in it, and the baseline accepts it only when every pair has one.

`count` says how many violations of that key the file may have. If the check finds more, it reports every one of them, and the message says by how much:

```text
grown.gd:5:2: error[node-search] `find_child("Player")` searches the tree for a node (baseline allows 1, found 2)
grown.gd:6:2: error[node-search] `find_child("Player")` searches the tree for a node (baseline allows 1, found 2)
```

The rules with a threshold, `overloaded-script`, `public-interface`, `script-inheritance-depth` and `scene-inheritance-depth`, store the measured `value` instead. When the file measures above it, the check reports the violation again. That fails the run only when the rule is at `error`. The [`strict` preset](presets.md) sets all four rules to `warn`, so there it doesn't fail the run. The check accepts a file at or below its value, even when it is still over the rule's threshold. For `overloaded-script`, the value is the number of dependencies, and a script that drops below `min-lines` has no violation left, so its entry goes [stale](#stale-entries). `gdarch baseline` lowers the value when the file improves and never raises it without `--add`.

The baseline records `warn` violations too, and matching ignores the level. Raising a rule from `warn` to `error` doesn't break a baselined project.

### Stale entries

An entry is stale when it matches nothing or allows more than the check finds. An entry whose rule is now `off` or no longer exists, or whose violation is now excluded or allowed, is stale too. An entry whose rule only `gdarch check --ignore` turns off isn't stale. A stale entry fails the check with exit code 1:

```text
lowered.gd: error[stale-baseline-entry] `node-search` `find_child("Enemy")`: baseline allows 2, found 1
swap.gd: error[stale-baseline-entry] `node-search` `find_child("Old")`: matches no violation
```

Each line names the entry's rule and key, and leaves the key out when it is the rule ID, as for `overloaded-script`. The summary ends with `Run gdarch baseline to drop or lower the stale entries`.

This is how the baseline shrinks. A fix leaves a stale entry, and `gdarch baseline` lowers or removes it. Turning a rule off for a while drops its entries.

### Adopt a baseline

To adopt a baseline:

1. Run `gdarch baseline`. It writes every current violation to `gdarch-baseline.json`.
2. Commit `gdarch-baseline.json`.
3. Run `gdarch check` in CI. It hides the recorded violations and counts them on the summary line, as in `All checks passed, and the baseline accepted 40 violations`.

The baseline only shrinks. When you fix a recorded violation, its entry becomes [stale](#stale-entries) and fails the run until you run `gdarch baseline` again.

### Updating the baseline

| Command | What it does |
|---|---|
| `gdarch baseline` with no file | Records every current violation. |
| `gdarch baseline` with a file | Removes stale entries and lowers counts and values. Never adds a violation. |
| `gdarch baseline --add` | Also records new violations and raises counts and values that grew. |

Without `--add`, new violations stay out of the file and the check keeps reporting them. The command says so:

```text
2 entries removed, 1 lowered, 3 new violations not added. Run `gdarch baseline --add` to add them.
Wrote gdarch-baseline.json: +0 added, -2 removed
```

Moving or renaming a file changes its path, so its entries go stale and its violations come back as new. Run `gdarch baseline --add` after the move.

## Order

After the rules run, gdarch:

1. Drops violations in files under `addons/`.
2. Applies per-rule `exclude`.
3. Applies inline allows. An allow in a file that `exclude` already covers is unused, and warns.
4. Applies the baseline.

Excluded and allowed violations appear in no output, and `gdarch baseline` never records them. The text formats hide baselined violations and count them on the summary line, as in `Found 3 errors, and the baseline accepted 40 violations`. The [JSON format](output.md#json) keeps them, marked `"baselined": true`.
