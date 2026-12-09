---
icon: lucide/pencil-ruler
tags:
  - Reference
---

# :lucide-pencil-ruler: Project rules

The built-in rules check the architecture that most Godot projects share. Your project also has conventions of its own: every `print()` goes through a logger, only the input folder reads `Input`, no script outside the save system opens a file. A project rule checks one of these conventions. You write it as a table in `gdarch.toml`, and gdarch runs it next to the built-ins on every `gdarch check`. There are two kinds:

- A `[[forbid]]` table is a regex. gdarch matches it against each line of the files it covers, and a line that matches is a violation.
- A `[[require]]` table gives each source file a companion file or folder, such as a test suite. A source whose companion is missing is a violation. See [Companion files](#companion-files).

> [!TIP]
> Project rules are for needs that the built-in rules don't cover. If yours looks like one that many Godot projects share, [open an issue](https://github.com/TeKrop/gdarch/issues/new) to ask for a built-in rule. A built-in rule reads the parse tree and the dependency graph, not single lines, and it comes with a docs page and sources.

## A first rule

```toml
[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
paths = ["app/"]
exclude = ["log.gd"]
pattern = '\bprint(_rich)?\('
```

This rule reads every file under `app/` except `log.gd`, and flags each line that calls `print()` or `print_rich()`. The violation shows `message` and the ID `print-through-log`.

A rule needs only `id`, `message` and `pattern`. Add [examples](#examples) when the pattern gets a line wrong.

## What the pattern sees

`scan` sets what gdarch matches the pattern against in each line of a `.gd` file:

| `scan` | What the pattern sees |
|---|---|
| `raw` | The line as written. |
| `code` (default) | The line with its `#` and `##` comments removed. Strings stay. |
| `identifiers` | The line with comments removed and the contents of string, `&"StringName"` and `^"NodePath"` literals blanked. The quotes stay, and so do `$Path` and `%Name`. |

gdarch masks comments and strings with the parse tree, so a `#` inside a string doesn't start a comment.

> [!NOTE]
> `.tscn` and `.tres` lines are always read raw, whatever `scan` says.

With `identifiers`, a rule about code doesn't flag a string that holds the same text:

```toml
[[forbid]]
id = "input-in-input-folder"
message = "Only app/input/ reads Input. Other scripts listen to its signals."
paths = ["app/"]
exclude = ["app/input/"]
scan = "identifiers"
pattern = '\bInput\.'
match = ['if Input.is_action_pressed("jump"):']
no_match = ['var hint := "Press Input.jump"', 'InputMap.add_action("jump")']
```

The regex engine is [`fancy-regex`](https://docs.rs/fancy-regex), so a pattern can use lookaround, as in `Game(?!\.Rules)`. Set flags inline, as in `(?i)`. A line gives one violation, at the column of the first match.

## Examples

`match` and `no_match` are optional lists of GDScript examples that test your pattern. Most rules don't need them. Add one when the pattern gets a line wrong, so a later edit of the pattern can't break that line again:

- The pattern misses a line it should flag. Fix the pattern, then add the line to `match`.
- The pattern flags a line it shouldn't. Fix the pattern, then add the line to `no_match`.

The first rule, with the examples that pin down the bugs it once had:

```toml
[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
paths = ["app/"]
exclude = ["log.gd"]
pattern = '\bprint(_rich)?\('
match = ['print_rich("[b]hi[/b]")']
no_match = ['blueprint()', 'Log.info("hi")  # print(x)']
```

Without `(_rich)?`, the `print_rich()` example fails. Without `\b`, the `blueprint()` example fails. With `scan = "raw"`, the comment example fails.

gdarch runs the examples before any rule, on every run:

- gdarch masks each example with the rule's `scan` mode, so it tests the mask as well as the pattern.
- gdarch judges an example as a small file, so it may span several lines. A `match` example passes when gdarch flags at least one of its lines, and a `no_match` example passes when gdarch flags none.
- A failing example is a config error, and gdarch exits with code 2. The message prints the masked text, so you see what the pattern saw.

> [!TIP]
> A `no_match` example tests the pattern. It doesn't stop gdarch from flagging that line in your project. Use `exclude` to leave files out, or an inline suppression for one line.

## Variables

A pattern can name a list that the project already holds, such as every spell ID, so nobody keeps a copy of it in the rule. A `[vars.<name>]` table builds the list, and `<<name>>` in a pattern stands for it:

```toml
[vars.spell_ids]
glob = "app/magik/spells/*.tres"
regex = '^id = &"(\w+)"'

[[forbid]]
id = "no-spell-id-compare"
message = "Ask the spell, don't compare its ID."
paths = ["app/"]
scan = "raw"
pattern = '&"<<spell_ids>>"'
```

gdarch runs `regex` on each raw line of the project files that `glob` matches, and keeps the first group of each match. A regex with no group is a config error, and an empty group adds nothing. Variables never read external files, such as those under `addons/`. `<<spell_ids>>` becomes those captures, escaped, sorted and joined as `(?:fire|ice)`. A new spell file adds its ID to the rule on the next run.

A variable that captures nothing is a config error, whether a pattern names it or not, and so is a pattern that names an unknown variable. `glob` follows the path rules of `paths`.

## Fields

gdarch rejects unknown keys.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | not kebab-case, the ID of another project rule, a built-in ID, `all` or `stale-baseline-entry` |
| `message` | yes | | empty or several lines. It has no placeholders. |
| `paths` | no | every project file | empty, absolute, `res://`, `..`, or an entry that matches no project file. When the entry matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files of other types, the error says it matches no `.gd`, `.tscn` or `.tres` file. |
| `exclude` | no | `[]` | the same path errors as `paths`. An entry that removes nothing gives a config warning. |
| `scan` | no | `"code"` | not `raw`, `code` or `identifiers` |
| `pattern` | yes | | doesn't compile, names an unknown variable, or hits the backtrack limit on an example or a line. The error names the file and line. |
| `match` | no | `[]` | an example gdarch doesn't flag |
| `no_match` | no | `[]` | an example gdarch flags |

Paths are globs relative to the project root, and a directory stands for every file below it. `exclude` follows gitignore rules, so a bare `log.gd` matches that name in any folder. A project rule reads only project files and never flags an external file, such as one under `addons/`.

A `[[forbid]]` rule reads the same files as the built-in rules: the `.gd`, `.tscn` and `.tres` files of the project. It doesn't read a file that the top-level `exclude` removes, or another text type such as `.po` or `project.godot`. The top-level `exclude` means that gdarch leaves those files out, for every rule. When you want a forbid rule on your tests, keep `tests/` in the project and add it to the `exclude` of each built-in rule that flags it. When you leave `tests/` out of the project, check its files with another tool.

## Companion files

A `[[require]]` rule says that each source file has a companion file or folder. It doesn't read what a file holds. This rule asks for a test folder per folder of `app/`, and a suite per game script:

```toml
[[require]]
id = "tests-mirror-app"
message = "tests/ mirrors app/."
glob = "app/*/*.gd"
companion = "tests/{1}/"

[[require]]
id = "suite-per-game-script"
message = "One suite per script in app/game/."
glob = "app/game/*.gd"
exclude = ["app/game/rule.gd"]
companion = "tests/game/test_{1}.gd"
```

`glob` picks the source files. In it, `*` matches within one folder or file name, and `**` matches any number of folders. `{n}` in `companion` stands for the text that the n-th wildcard of `glob` matched, counted from 1. When `companion` ends with `/`, it names a folder, which needs at least one file below it.

When a `**` matches no folder, its slash goes too. With `glob = "app/**/*.gd"` and `companion = "tests/{1}/test_{2}.gd"`, `app/x.gd` needs `tests/test_x.gd`.

A companion is any file at that path in the project folder, of any type. The top-level `exclude` and `.gdignore` don't hide a companion, so a `tests/` folder that gdarch leaves out still holds the suites. A file inside a nested project, a subfolder with its own `project.godot`, doesn't count, and neither does a dot-named one.

gdarch reports one violation per missing companion, at the first source in path order that needs it. Ten scripts in `app/card/` with no `tests/card/` give one violation:

```text
app/card/ace.gd: error[tests-mirror-app] tests/ mirrors app/. Missing `tests/card/`.
```

The fields of a `[[require]]` table follow. gdarch rejects unknown keys.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | the same errors as in `[[forbid]]`. IDs are unique across both kinds. |
| `message` | yes | | empty or several lines |
| `glob` | yes | | absolute, `res://`, `..`, uses `?`, `[...]` or `{...}`, has a `**` that isn't a whole folder name, or matches no project file. When `glob` matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files of other types, the error says it matches no `.gd`, `.tscn` or `.tres` file. When it matches only external files, the error says gdarch never flags them, and when it also matches removed files, the error names those instead. |
| `exclude` | no | `[]` | the same errors as in `[[forbid]]` |
| `companion` | yes | | absolute, `res://`, `..`, or names `{0}` or a wildcard past the last one of `glob` |

The sources are project files, so `glob` never matches a file that the top-level `exclude` removes or an external file.

## Levels and the baseline

A project rule starts at `error` whatever the preset, and its table has no `level` field. Its ID works in `[rules]` and in custom presets like a built-in ID:

```toml
preset = "recommended"

[rules]
print-through-log = "warn"

[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
pattern = '\bprint\('
```

The baseline records a project rule's violations like a built-in's. A `[[forbid]]` violation is keyed by the matched text, and a `[[require]]` violation by the missing companion. A `gdarch:allow` in a file's header covers a `[[require]]` violation of that file. A project rule has no docs page, so `gdarch rule` doesn't list it and its violations have no `docs_url`.

> [!WARNING]
> A project rule can't share its ID with a built-in rule. If a later release adds a built-in rule with your rule's ID, the config fails to load until you rename yours.
