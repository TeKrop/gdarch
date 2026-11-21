# Configuration

gdarch reads `gdarch.toml` next to `project.godot`, and `--config` names another file. `gdarch init` writes a starter file whose first line links to this page. `schema/config-v1.json` describes the same keys for editors.

## `exclude`

Gitignore patterns, relative to the project root, for files gdarch leaves out.

Default: `[]`.

## `extension_classes`

Class names a `GDExtension` library registers, which gdarch resolves as
engine classes it knows no members of.

Default: `[]`.

## `preset`

The preset to start from: `recommended`, `strict` or a `[presets]` name.

Default: `"recommended"`.

## `presets`

Custom presets: an optional `extends` and rule entries like `[rules]`.

Default: `{}`.

## `rules`

Rule entries keyed by rule ID.

Default: `{}`.

Built-in rule IDs: [`dependency-cycle`](rules/dependency-cycle.md).

## Types

### `CustomPreset`

A custom preset: the preset it extends, and rule entries keyed by rule ID.

### `Preset`

A built-in preset. gdarch runs `recommended` with no `preset` key.

Values: `recommended`, `strict`.

### `PresetName`

A built-in preset, or the name of a custom one.

### `RuleEntry`

A level string, or a table of `level` and the rule's settings.

### `RuleLevel`

A rule's level as `[rules]` or a custom preset sets it.

Values: `off`, `warn`, `error`.
