---
icon: lucide/pencil-ruler
tags:
  - Reference
---

# :lucide-pencil-ruler: Project rules

The built-in rules check the architecture that most Godot projects share. Your project also has conventions of its own: every `print()` goes through a logger, only the input folder reads `Input`, no script outside the save system opens a file. A project rule checks one of these conventions. You write it as a table in `gdarch.toml`, and gdarch runs it next to the built-ins on every `gdarch check`. There are three kinds:

- A `[[forbid]]` table names code that the files it covers must not hold: calls, class names, node types, signal emits, scene properties, field writes, methods, member variables and loads of a file. Each place that matches is a violation.
- A `[[require]]` table names a call that must go with another piece of code: a script with a `_process()` also calls `set_process()`. A script without the call is a violation. See [Required calls](#required-calls).
- A `[[companion]]` table gives each source file a companion file or folder, such as a test suite. A source whose companion is missing is a violation. See [Companion files](#companion-files).

> [!TIP]
> Project rules are for needs that the built-in rules don't cover. If yours looks like one that many Godot projects share, [open an issue](https://github.com/TeKrop/gdarch/issues/new) to ask for a built-in rule. A built-in rule reads the dependency graph as well as the parse tree, and it comes with a docs page and sources.

## A first rule

This rule reads every file under `app/` except `log.gd`, and flags each call to `print()` or `print_rich()`:

```toml
[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
paths = ["app/"]
exclude = ["log.gd"]
call = ["print", "print_rich"]
```

The violation shows `message`, then the entry that matched:

```text
app/main.gd:12:2: error[print-through-log] Every print() in app/ goes through Log. Matches `print`.
```

A `[[forbid]]` rule needs `id`, `message` and at least one matcher.

## Matchers

A `[[forbid]]` rule matches what gdarch reads from the parse tree, never lines of text. It compares names as the code writes them, and never reads the contents of a string or a comment, except the signal or field name given to `emit_signal()`, `set()` or `set_deferred()` and the path given to a load. A call split over two lines matches like one on a single line. There are eight matchers:

| Matcher | Reads | Matches |
|---|---|---|
| `call` | `.gd` | A call, by its callee and the receiver chain as written: `print(x)`, `Time.get_ticks_msec()`, `get_tree().change_scene_to_file(p)`. Any callee, engine or project. A function named without a call, as in `timeout.connect(print)`, doesn't match. |
| `class` | `.gd`, `.tscn` | In a script, a class name written in code, engine or project (`class_name`, inner class, enum), in any position: a type, `is`, `as`, `extends`, `Foo.new()`, the receiver of a static call. A declaration such as `class_name GameLog` never matches. In a scene, the `type` of a `[node]`: `[node name="Zone" type="Area2D"]`. |
| `emit` | `.gd` | An emit of a named signal, with its receiver as written: `tween.finished.emit()`, and `tween.emit_signal("finished")` with a literal name. |
| `scene_property` | `.tscn`, `.tres` | A `key = value` property line in a `[node]`, `[sub_resource]` or `[resource]` section, by its key. |
| `write` | `.gd` | A write of a field, by the chain as written: `board.piles = []`, `board.piles[1][0] = c`, `board.piles.append(c)`, `board.set("piles", c)`. |
| `func` | `.gd` | A `func` or `static func` declaration, by its name, in an inner class too. |
| `var` | `.gd` | A member variable declared without an `@export` annotation, by its name, in an inner class too. `@onready var`, `static var` and a property with `get` or `set` count. A local variable doesn't. |
| `load` | `.gd`, `.tscn`, `.tres` | A file the code or the scene loads, by its path in the project: `preload("res://app/ui/card.png")`, `load("uid://...")`, an `[ext_resource]` entry. |

A table with several matchers flags what any of them finds:

```toml
[[forbid]]
id = "magik-reads-no-clock"
message = "Magik reads time from the game clock."
paths = ["app/magik/"]
call = ["Time.get_ticks_msec", "OS.get_ticks_usec"]
class = ["Timer"]
```

The `class` matcher reads the whole written name. `GameLog.Entry` names the inner class `Entry`, and `GameLog.Kind.MOVE` names the enum `GameLog.Kind`. Autoload names aren't classes, so forbid an autoload with [`forbidden-use`](rules/forbidden-use.md).

Project rules don't match a member read by name, a literal argument such as `has_feature("editor")`, part of an identifier or the contents of a string, except the names and load paths that [Matchers](#matchers) lists. When you need a check like these, write it in a separate script.

## Entries

Each matcher takes a list of entries. Case counts in every entry, as in GDScript, and `*` matches zero or more characters. A `load` entry is a path glob with the syntax of `paths`, where `*` doesn't match a `/` and `**` does. These entries show each matcher:

```toml
[[forbid]]
id = "entries-of-each-matcher"
message = "Each matcher with its entries."
call = ["print", "Time.get_*", "Log.*", "get_tree().create_timer", "*.change_scene_to_file"]
emit = ["*.finished"]
class = ["Timer", "GameLog.Entry", "GameLog.*", "*Server2D"]
scene_property = ["pivot_offset", "theme_override_constants/separation", "shader_parameter/*"]
write = ["board.piles", "Global.*", "*.face_up"]
func = ["_input", "_*process"]
var = ["*"]
load = ["app/**/*.png", "art/"]
```

### `call` and `emit`

An entry is a dotted chain written the way the code is. Its last segment is the callee for `call`, or the signal for `emit`. The segments before it are the receiver chain.

- When the code calls a receiver segment, the entry writes `()` after it, with no arguments. `get_tree().create_timer` matches `get_tree().create_timer(1.0)` whatever the arguments.
- An entry with no dot, such as `print`, matches only a call with no written receiver.
- A leading `self.` in the code doesn't count, so `self.print("x")` matches `print`.
- The entry covers the whole receiver chain. `get_tree().create_timer` doesn't match `node.get_tree().create_timer()`.
- A leading `*.` matches any receiver of one or more segments, including `$Path`, `%Name`, `a[0]` and `super`, and never a call with no receiver. When you want both, list both: `call = ["play", "*.play"]`.
- An `emit` entry names the signal, not the `emit` method. `*.finished` flags `tween.finished.emit()` and `tween.emit_signal("finished")`, but not the script's own `finished.emit()`.

| Entry | Code | Matches |
|---|---|---|
| `print` | `self.print("x")` | :lucide-circle-check:{ .fix-after } yes |
| `print` | `logger.print("x")` | :lucide-circle-x:{ .fix-before } no |
| `*.create_timer` | `node.get_tree().create_timer(1)` | :lucide-circle-check:{ .fix-after } yes |
| `get_tree().create_timer` | `node.get_tree().create_timer(1)` | :lucide-circle-x:{ .fix-before } no |
| `*.finished` (`emit`) | `tween.emit_signal("finished")` | :lucide-circle-check:{ .fix-after } yes |
| `*.finished` (`emit`) | `finished.emit()` | :lucide-circle-x:{ .fix-before } no |
| `*.play` | `$Anim.play()` | :lucide-circle-check:{ .fix-after } yes |

### `class`

An entry is a dotted class name as the code writes it: `Timer`, `GameLog.Entry` for an inner class, `GameLog.Kind` for an enum. `*` inside a segment is a glob, as in `*Spell` or `GameLog.*`.

gdarch never resolves a name. Inside `game_log.gd` or a subclass of `GameLog`, the code can write `Entry` alone, which doesn't match `GameLog.Entry`. When your rule should flag it there too, add `Entry`.

A class that [`extension-classes`](config.md#extension-classes) lists counts as a class name, in scripts too. An extension class that isn't listed matches only in scenes.

In a scene, gdarch compares an entry with the type the `[node]` header writes. These nodes never match:

- An instanced node, which has no type in its header.
- A node that runs a script with a `class_name`, when the entry is that name. Godot writes the engine class, such as `CharacterBody2D`, so `Player` flags scripts only.
- A node whose type is a subclass of the entry. `CollisionObject2D` doesn't flag an `Area2D`, so list each class.

When a rule is about scripts only, limit it with `paths`, as in `paths = ["app/**/*.gd"]`.

### `scene_property`

An entry is the key as Godot stores it, with any quotes removed: `pivot_offset`, `theme_override_constants/separation`, `metadata/_tab_index`. `*` matches across `/`, as in `shader_parameter/*`. An entry can't hold whitespace.

### `write`

An entry takes the syntax of `call`, with the field as its last segment: `board.piles`, `get_tree().paused`, `*.face_up`. These forms write a field:

- `=` and every compound assignment, such as `+=`. `var x = 1` is a declaration, not a write.
- A call to a method that changes an `Array`, a `Dictionary` or a `Packed*Array`, such as `append()`, `erase()`, `clear()` or `sort()`. It writes the field it is called on.
- `set()` and `set_deferred()` with a literal name. `board.set("piles", c)` writes `board.piles`.
- `set()` with an integer literal as its first argument. `board.piles.set(0, c)` writes `board.piles`.

The indexes and parentheses in the code don't count, so `board.piles[1][0] = c` writes `board.piles`. The entry covers the whole chain:

| Entry | Code | Matches |
|---|---|---|
| `board.piles` | `board.piles[1][0] = c` | :lucide-circle-check:{ .fix-after } yes |
| `board.piles` | `self.board.piles.append(c)` | :lucide-circle-check:{ .fix-after } yes |
| `board.piles` | `board.set("piles", c)` | :lucide-circle-check:{ .fix-after } yes |
| `board.piles` | `game.board.piles = []` | :lucide-circle-x:{ .fix-before } no |
| `Global.canvas` | `Global.canvas.a = 1` | :lucide-circle-x:{ .fix-before } no |
| `*.stock` | `$Board.stock = []` | :lucide-circle-check:{ .fix-after } yes |

gdarch compares names and knows no types, which has these effects:

- An alias doesn't match: `var p = board.piles`, then `p.clear()`.
- A method of the same name on another object matches. `game.log.clear()` counts as a write of `game.log` even when `log` is a node.
- `set()` on an array or a dictionary counts as a write of it only with an integer literal. `board.piles.set(i, c)` writes nothing, and `board.piles.set("k", c)` writes `board.piles.k`.
- `board["stock"] = c` writes `board`, not `board.stock`.
- `Global.size.x = 3` writes `Global.size.x`. When your rule is about `size`, also list `Global.size.*`.
- `get_items().append(x)` and `set_indexed()` never match. Nor does a `set()` whose first argument is neither a literal name nor an integer literal, or a `set_deferred()` whose name isn't a literal.
- An entry with no dot, such as `face_up`, also matches a local variable of that name. Limit such a rule with `paths`.

### `func` and `var`

An entry is the declared name alone, with `*` as a glob: `_input`, `_*process`. In `var`, a lone `*` forbids every member variable without `@export`. This rule keeps runtime state out of the scripts of a resource folder:

```toml
[[forbid]]
id = "no-state-in-definitions"
message = "A definition holds no runtime state."
paths = ["app/definitions/**/*.gd"]
var = ["*"]
```

`var` also flags a property that only computes a value, though it holds no state.

### `load`

An entry is a glob relative to the project root, with the syntax of `paths`: `app/**/*.png`. A folder such as `art/` stands for every file below it. This rule keeps client art out of the server code:

```toml
[[forbid]]
id = "no-art-in-server"
message = "The server loads no art."
paths = ["server/"]
load = ["app/**/*.png", "art/"]
```

The violation names the file, since a `uid://` path or a constant doesn't show it:

```text
server/match.gd:8:20: error[no-art-in-server] The server loads no art. Loads `app/ui/card.png`. Matches `app/**/*.png`.
```

In a script, `preload()`, `load()`, `ResourceLoader.load()` and `ResourceLoader.load_threaded_request()` count, with a string literal or a constant that one string literal sets. In a scene or a resource, each `[ext_resource]` entry counts, used or not, because Godot loads them all.

gdarch compares the path of the file, not the text the code writes:

- A relative path starts at the script's folder in `preload()`, at the project root in `load()`, and at the scene's folder in an `[ext_resource]`.
- A `uid://` path stands for the file that has this uid. In a script, an unknown uid matches nothing. In an `[ext_resource]`, a known `uid` wins over `path`, and an unknown one falls back to `path`.
- The file can be of any type, and it doesn't have to exist. An asset still makes no dependency.

These never match:

- A path the code builds, as in `load("res://icons/%s.png" % id)` or `load(path)`.
- A path the code only names: a `"res://..."` string, an `@export_file` value, `ResourceLoader.exists()`. To forbid `extends "res://x.gd"`, use [`forbidden-use`](rules/forbidden-use.md). To forbid `change_scene_to_file()`, use `call`.
- A load in another file. A script that loads a scene with a PNG isn't flagged for the PNG. The scene is, when `paths` covers it.

gdarch doesn't know the uid of a `.tscn` or `.tres` that the top-level `exclude` removes, nor the uid in a binary resource such as a `.res`. In a script, a `uid://` path to such a file matches nothing. An `[ext_resource]` with such a uid falls back to its `path`.

### Config errors and warnings

In every matcher, a string instead of a list, an empty list, an empty entry and a lone `*`, except in `var`, are config errors. So is an entry that the matcher's syntax rejects, such as `print()`, `Time..get`, `self.print`, an `emit` entry that ends with `.emit`, or a `load` entry that is absolute, holds `..` or starts with `res://` or `uid://`. The error says what to change.

These entries give a config warning:

- an entry that repeats one of the same list;
- a `class` entry that names no class of the target Godot version, no class of [`extension-classes`](config.md#extension-classes), no `class_name`, inner class or enum of the project and no node type of a scene the rule reads, or one with `*` that matches none of them;
- a `class` entry that names an autoload;
- a `load` entry that matches no file on disk. The rule still works, so you can forbid `app/**/*.exr` before the first one exists.

gdarch doesn't check the names in `call`, `emit`, `scene_property`, `write`, `func` and `var` entries, so a typo such as `call = ["prnt"]` flags nothing and gives no warning.

## Violations

A `[[forbid]]` rule gives one violation per place that matches, not one per line. The violation covers the whole call for `call` and `emit`, the whole class name for `class` in a script, the `[node]` header for `class` in a scene, and the property from its key to the end of its value for `scene_property`. For `write`, it covers the target of an assignment with its indexes, without the value, or the whole call. For `func` and `var`, it covers the declared name. For `load`, it covers the string literal or the first name of the constant in a script, and the `[ext_resource]` header in a scene. When several entries of one list match the same code, the violation names the first of them in config order. Two matchers that match the same code give two violations.

The baseline keys a violation by the code rewritten as the narrowest entry that matches it, so reformatting a call, changing an argument or editing the config entry doesn't change the key:

| Matcher | Code | Key |
|---|---|---|
| `call` | `self.get_tree().create_timer(1.0)` | `get_tree().create_timer` |
| `call` | `get_node("A").play()` | `get_node().play` |
| `call` | `$Anim.play()` | `$Anim.play` |
| `emit` | `tween.finished.emit()`, `tween.emit_signal("finished")` | `tween.finished` |
| `class` | `GameLog.Kind.MOVE` | `GameLog.Kind` |
| `class` | `[node name="Tick" type="Timer"]` | `Timer` |
| `scene_property` | `pivot_offset = Vector2(8, 8)` | `pivot_offset` |
| `write` | `self.board.piles[1][0] = c`, `board.piles.append(c)`, `board.set("piles", c)` | `board.piles` |
| `func` | `func _input(event):` | `_input` |
| `var` | `@onready var label = $Label` | `label` |
| `load` | `preload("res://app/ui/card.png")`, `load("uid://...")` of the same file | `app/ui/card.png` |

## Fields

gdarch rejects unknown keys.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | not kebab-case, the ID of another project rule, a built-in ID, `all` or `stale-baseline-entry` |
| `message` | yes | | empty or several lines. It has no placeholders. |
| `paths` | no | every project file | empty, absolute, `res://`, `..`, or an entry that matches no project file. When the entry matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files that the rule's matchers don't read, the error says which file types they read. |
| `exclude` | no | `[]` | the same path errors as `paths`. An entry that removes nothing gives a config warning. |
| `call` | no | | see [Entries](#entries) |
| `class` | no | | see [Entries](#entries) |
| `emit` | no | | see [Entries](#entries) |
| `scene_property` | no | | see [Entries](#entries) |
| `write` | no | | see [Entries](#entries) |
| `func` | no | | see [Entries](#entries) |
| `var` | no | | see [Entries](#entries) |
| `load` | no | | see [Entries](#entries) |

A table with no matcher is a config error.

Paths are globs relative to the project root, and a directory stands for every file below it. `exclude` follows gitignore rules, so a bare `log.gd` matches that name in any folder. A project rule reads only project files and never flags an external file, such as one under `addons/`.

A `[[forbid]]` rule reads the same files as the built-in rules: the `.gd`, `.tscn` and `.tres` files of the project. It doesn't read a file that the top-level `exclude` removes, or another text type such as `.po` or `project.godot`. The top-level `exclude` means that gdarch leaves those files out, for every rule. When you want a forbid rule on your tests, keep `tests/` in the project. The rule reads your tests whether or not [`test-files`](config.md#test-files) lists them. List them there when you also want the built-in rules that don't suit a test to skip them.

## Required calls

A `[[require]]` rule says that a script which declares or calls one thing also calls another. The first rule below asks each script with a `_process()` for a way to stop it. The second asks each script that creates a `Thread` to join one, because a debug build of Godot warns when a started thread is destroyed without a call to `wait_to_finish()`:

```toml
[[require]]
id = "process-has-off-switch"
message = "A script with _process() also calls set_process()."
paths = ["app/"]
when = { func = ["_process"] }
call = ["set_process"]

[[require]]
id = "thread-is-joined"
message = "A script that creates a Thread also joins one."
paths = ["app/"]
when = { call = ["Thread.new"] }
call = ["*.wait_to_finish"]
```

`when` says which scripts the rule applies to. It holds one of two lists:

- `func` lists names of methods the script declares, with `*` as a glob. `_*process` matches `_process` and `_physics_process`.
- `call` lists calls the script makes, written as the [`call` entries](#call-and-emit) of a `[[forbid]]` rule.

The `call` list of the table takes the same entries. A script passes when it makes one of these calls, anywhere in the file, inner classes included.

gdarch reports one violation per script, at the first declaration or call that matches `when`:

```text
app/ui/dial.gd:8:6: error[process-has-off-switch] A script with _process() also calls set_process(). Matches `_process`, with no call to `set_process`.
```

The rule checks that the call is there, not that it is in the right place: a script whose only call is `set_process(true)` passes. Nor can it tell which object the call is on: a script that creates one `Thread` and calls `wait_to_finish()` on another passes. A call in a base class or in another file doesn't count. A script that doesn't parse gets no violation, since gdarch may not see the call.

The fields of a `[[require]]` table follow. gdarch rejects unknown keys.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | the same errors as in `[[forbid]]` |
| `message` | yes | | empty or several lines |
| `paths` | no | every project script | the same errors as in `[[forbid]]`. The rule reads only `.gd` files. |
| `exclude` | no | `[]` | the same errors as in `[[forbid]]` |
| `when` | yes | | no key, or both `func` and `call`. A `func` entry holds only letters, digits, `_` and `*`. |
| `call` | yes | | see [Entries](#entries) |

## Companion files

A `[[companion]]` rule says that each source file has a companion file or folder. It doesn't read what a file holds. This rule asks for a test folder per folder of `app/`, and a suite per game script:

```toml
[[companion]]
id = "tests-mirror-app"
message = "tests/ mirrors app/."
glob = "app/*/*.gd"
companion = "tests/{1}/"

[[companion]]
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

The fields of a `[[companion]]` table follow. gdarch rejects unknown keys.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | the same errors as in `[[forbid]]`. IDs are unique across the three kinds. |
| `message` | yes | | empty or several lines |
| `glob` | yes | | absolute, `res://`, `..`, uses `?`, `[...]` or `{...}`, has a `**` that isn't a whole folder name, or matches no project file. When `glob` matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files of other types, the error says it matches no `.gd`, `.tscn` or `.tres` file. When it matches only external files, the error says gdarch never flags them, and when it also matches removed files, the error names those instead. |
| `exclude` | no | `[]` | the same errors as in `[[forbid]]` |
| `companion` | yes | | absolute, `res://`, `..`, or names `{0}` or a wildcard past the last one of `glob` |

The sources are project files, so `glob` never matches a file that the top-level `exclude` removes or an external file.

> [!NOTE]
> Up to 0.4.1, this table was named `[[require]]`. When your config still has a `[[require]]` table with `glob` and `companion`, rename its header to `[[companion]]`. Its fields and its baseline entries don't change.

## Levels and the baseline

A project rule starts at `error` whatever the preset, and its table has no `level` field. Its ID works in `[rules]` and in custom presets like a built-in ID:

```toml
preset = "recommended"

[rules]
print-through-log = "warn"

[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
call = ["print"]
```

The baseline records a project rule's violations like a built-in's. A `[[forbid]]` violation is keyed by the code rewritten as an entry, as [Violations](#violations) shows, a `[[require]]` violation by the name of the method or by the call that matched `when`, and a `[[companion]]` violation by the missing companion. A `gdarch:allow` in a file's header covers a `[[companion]]` violation of that file. A project rule has no docs page, so `gdarch rule` doesn't list it and its violations have no `docs_url`.

> [!WARNING]
> A project rule can't share its ID with a built-in rule. If a later release adds a built-in rule with your rule's ID, the config fails to load until you rename yours.
