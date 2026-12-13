---
icon: lucide/settings
tags:
  - Reference
---

# :lucide-settings: Configuration

gdarch reads `gdarch.toml` next to `project.godot`, and `--config` names another file. `gdarch init` writes a starter file whose first line links to this page. `schema/config-v2.json` describes the same keys for editors.

This file holds every default, so gdarch runs the same with it as with no file:

```toml
exclude = []
extension-classes = []
preset = "recommended"
wiring-scripts = []

[presets]

[rules]
```

## `exclude`

Gitignore patterns, relative to the project root, for files gdarch leaves out.

Default: `[]`.

```toml
exclude = ["addons/**", "tests/**/*_test.gd"]
```

## `extension-classes`

Class names a `GDExtension` library registers, which gdarch resolves as
engine classes it knows no members of.

Default: `[]`.

```toml
extension-classes = ["Steam", "FMODStudio"]
```

## `forbid`

Project rules: calls the scripts they cover must not make, listed in
`call`, class names they must not write, listed in `class`, signals
they must not emit, listed in `emit`, scene properties they must not
set, listed in `scene_property`, or a regex each line of the files
they cover must not match, in `pattern`.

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
pattern = '\bprint(_rich)?\('
match = ['print_rich("[b]hi[/b]")']
no_match = ['blueprint()', 'Log.info("hi")  # print(x)']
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

Project rules: a companion file or folder each source file needs.

```toml
[[require]]
id = "suite-per-game-script"
message = "One suite per script in app/game/."
glob = "app/game/*.gd"
exclude = ["app/game/rule.gd"]
companion = "tests/game/test_{1}.gd"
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

Built-in rule IDs: [`allowed-autoloads`](rules/allowed-autoloads.md), [`class-ref-cycle`](rules/class-ref-cycle.md), [`dependency-cycle`](rules/dependency-cycle.md), [`dropped-scene-child`](rules/dropped-scene-child.md), [`editable-children`](rules/editable-children.md), [`fan-in`](rules/fan-in.md), [`fan-out`](rules/fan-out.md), [`folder-cycle`](rules/folder-cycle.md), [`forbidden-use`](rules/forbidden-use.md), [`foreign-node-access`](rules/foreign-node-access.md), [`layer-dependency`](rules/layer-dependency.md), [`local-bus-signal`](rules/local-bus-signal.md), [`long-node-path`](rules/long-node-path.md), [`member-by-name`](rules/member-by-name.md), [`missing-resource-path`](rules/missing-resource-path.md), [`node-path-leaves-scene`](rules/node-path-leaves-scene.md), [`node-search`](rules/node-search.md), [`port-only-use`](rules/port-only-use.md), [`private-member-access`](rules/private-member-access.md), [`protected-use`](rules/protected-use.md), [`public-interface`](rules/public-interface.md), [`root-attach`](rules/root-attach.md), [`root-node-access`](rules/root-node-access.md), [`scene-inheritance-depth`](rules/scene-inheritance-depth.md), [`script-inheritance-depth`](rules/script-inheritance-depth.md), [`signal-bubbling`](rules/signal-bubbling.md), [`signal-by-name`](rules/signal-by-name.md), [`static-var`](rules/static-var.md), [`unused-file`](rules/unused-file.md), [`upward-node-access`](rules/upward-node-access.md).

A later entry wins: the built-in default, then each preset from the root of the `extends` chain to the chosen one, then `[rules]`. For one run, [`gdarch check`](cli/check.md) `--error`, `--warn` and `--ignore` set a rule's level after all of them.

## `vars`

Variables a `[[forbid]]` pattern names as `<<name>>`.

```toml
[vars.spell_ids]
glob = "app/magik/spells/*.tres"
regex = '^id = &"(\w+)"'
```

## `wiring-scripts`

Project-relative globs of the scripts that create the project's objects and
pass them to the code that uses them. `port-only-use` lets them name
adapters, and `fan-out` doesn't flag them.

Default: `[]`.

```toml
wiring-scripts = ["main.gd", "boot/*.gd"]
```

## Types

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

One `[[require]]` table: a project rule that gives each source file a
companion file or folder.

### `RuleEntry`

A level string, or a table of `level` and the rule's settings.

### `RuleLevel`

A rule's level as `[rules]` or a custom preset sets it.

Values: `off`, `warn`, `error`.

### `Scan`

What a project rule reads of each line: `raw`, `code` or `identifiers`.

### `Var`

One `[vars.<name>]` table: what `<<name>>` stands for in a pattern.
