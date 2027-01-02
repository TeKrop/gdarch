---
icon: lucide/settings
tags:
  - Reference
---

# :lucide-settings: Configuration

gdarch reads `gdarch.toml` next to `project.godot`, and `--config` names another file. `gdarch init` writes a starter file whose first line links to this page. `schema/config-v4.json` describes the same keys for editors.

This file sets each top-level key that has a default to that default, so gdarch runs the same with it as with no file:

```toml
exclude = []
extension-classes = []
preset = "recommended"
test-files = []
wiring-scripts = []

[presets]

[rules]
```

It leaves out the settings of each rule. The [rule pages](rules/index.md) list their defaults.

## `companion`

Project rules: a companion file or folder each source file needs.

```toml
[[companion]]
id = "suite-per-game-script"
message = "One suite per script in app/game/."
glob = "app/game/*.gd"
exclude = ["app/game/rule.gd"]
companion = "tests/game/test_{1}.gd"
```

[Project rules](project-rules.md) explains how to write one and lists its fields.

## `exclude`

Gitignore patterns, relative to the project root, for files gdarch leaves out.

Default: `[]`.

```toml
exclude = ["prototypes", "tools/**/*_old.gd"]
```

## `extension-classes`

Class names a `GDExtension` library registers, which gdarch resolves as
engine classes it knows no members of. The `class` entries of `[[forbid]]`
match a listed class in scripts and scenes, and any other extension class
in scenes only.

Default: `[]`.

```toml
extension-classes = ["Steam", "FMODStudio"]
```

## `forbid`

Project rules: calls the scripts they cover must not make, listed in
`call`, class names they must not write and node types their scenes
must not hold, listed in `class`, signals they must not emit, listed
in `emit`, scene properties they must not set, listed in
`scene_property`, fields they must not write, listed in `write`,
methods they must not declare, listed in `func`, member variables
they must not declare without `@export`, listed in `var`, and files
they must not load, listed in `load`.

```toml
[[forbid]]
id = "timers-through-clock"
message = "Timers in app/ come from Clock."
paths = ["app/"]
call = ["*.create_timer"]
```

```toml
[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
paths = ["app/"]
exclude = ["log.gd"]
call = ["print", "print_rich"]
```

[Project rules](project-rules.md) explains how to write one and lists its fields.

## `preset`

The preset to start from: `recommended`, `strict` or a `[presets]` name.

Default: `"recommended"`.

```toml
preset = "strict"
```

## `presets`

Custom presets: an optional `extends` and rule entries like `[rules]`.

Default: `{}`.

```toml
preset = "mine"

[presets.mine]
extends = "strict"
dependency-cycle = "warn"
```

## `require`

Project rules: a call that each script which declares a method or makes
another call must also make.

```toml
[[require]]
id = "process-has-off-switch"
message = "A script with _process() also calls set_process()."
paths = ["app/"]
when = { func = ["_process"] }
call = ["set_process"]
```

[Project rules](project-rules.md) explains how to write one and lists its fields.

## `rules`

Rule entries keyed by rule ID.

Default: `{}`.

```toml
[rules]
dependency-cycle = "warn"
```

```toml
[rules.dependency-cycle]
level = "warn"
```

```toml
[rules]
dependency-cycle = { exclude = ["app/magik"] }
```

Built-in rule IDs: [`allowed-autoloads`](rules/allowed-autoloads.md), [`class-ref-cycle`](rules/class-ref-cycle.md), [`dependency-cycle`](rules/dependency-cycle.md), [`dropped-scene-child`](rules/dropped-scene-child.md), [`editable-children`](rules/editable-children.md), [`folder-cycle`](rules/folder-cycle.md), [`forbidden-use`](rules/forbidden-use.md), [`foreign-node-access`](rules/foreign-node-access.md), [`layer-dependency`](rules/layer-dependency.md), [`local-bus-signal`](rules/local-bus-signal.md), [`long-node-path`](rules/long-node-path.md), [`member-by-name`](rules/member-by-name.md), [`missing-resource-path`](rules/missing-resource-path.md), [`node-path-leaves-scene`](rules/node-path-leaves-scene.md), [`node-search`](rules/node-search.md), [`overloaded-script`](rules/overloaded-script.md), [`port-only-use`](rules/port-only-use.md), [`private-member-access`](rules/private-member-access.md), [`protected-use`](rules/protected-use.md), [`public-interface`](rules/public-interface.md), [`root-attach`](rules/root-attach.md), [`root-node-access`](rules/root-node-access.md), [`scene-inheritance-depth`](rules/scene-inheritance-depth.md), [`script-inheritance-depth`](rules/script-inheritance-depth.md), [`signal-bubbling`](rules/signal-bubbling.md), [`signal-by-name`](rules/signal-by-name.md), [`static-var`](rules/static-var.md), [`unused-file`](rules/unused-file.md), [`upward-node-access`](rules/upward-node-access.md).

A later entry wins: the built-in default, then each preset from the root of the `extends` chain to the chosen one, then `[rules]`. For one run, [`gdarch check`](cli/check.md) `--error`, `--warn` and `--ignore` set a rule's level after all of them.

## `test-files`

Project-relative globs of the test files, such as test suites and their
helpers. They stay in the project. `unused-file` doesn't count them as
users. `foreign-node-access`, `long-node-path`, `node-search`,
`overloaded-script`, `port-only-use`, `private-member-access`,
`public-interface` and `unused-file` don't flag them. `member-by-name`
doesn't flag a name that starts with `_` in them. Every other rule
treats them like any project file.

Default: `[]`.

```toml
test-files = ["tests"]
```

## `wiring-scripts`

Project-relative globs of the scripts that create the project's objects and
pass them to the code that uses them. `port-only-use` lets them name
adapters, except as the type of a member variable, a parameter, a return
value or an existing value, and `overloaded-script` doesn't flag them.

Default: `[]`.

```toml
wiring-scripts = ["main.gd", "boot/*.gd"]
```

## Types

### `Companion`

One `[[companion]]` table: a project rule that gives each source file a
companion file or folder.

### `CustomPreset`

A custom preset: the preset it extends, and rule entries keyed by rule ID.

### `Forbid`

One `[[forbid]]` table: a project rule.

### `Forbidden`

One `[[rules.forbidden-use.forbidden]]` table.

### `Layer`

One `[[rules.layer-dependency.layers]]` table.

### `Preset`

A built-in preset. gdarch runs `recommended` with no `preset` key.

Values: `recommended`, `strict`.

### `PresetName`

A built-in preset, or the name of a custom one.

### `Protected`

One `[[rules.protected-use.protected]]` table.

### `Require`

One `[[require]]` table: a project rule that asks each script which
declares or calls one thing to call another.

### `RuleEntry`

A level string, or a table of `level` and the rule's settings.

### `RuleLevel`

A rule's level as `[rules]` or a custom preset sets it.

Values: `off`, `warn`, `error`.

### `When`

What a script holds for a `[[require]]` rule to apply to it: a method it
declares, listed in `func`, or a call it makes, listed in `call`. A table
names one of the two.
