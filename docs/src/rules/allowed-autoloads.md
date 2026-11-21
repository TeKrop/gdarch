# `allowed-autoloads`

Flags an autoload in `project.godot` whose name isn't in `allow`.
Every autoload is global state that any file can reach, so this rule
keeps the set to the ones the team agreed on.

The rule is in no preset, because its empty default `allow` would
flag every autoload. Turn it on in `[rules]` with the list. The
violation sits on the autoload's line in `project.godot`.

In the fixture below, `allow` lists `Events`, so the `Events`
autoload passes and the `Sound` autoload is flagged.

## Why

Godot lets any project add autoloads, and every script reaches one by name from anywhere. The Godot docs show how a global sound manager makes bugs hard to trace, and point to the node tree and signals instead. They don't propose a list of allowed autoloads. The list is gdarch's way to make each new autoload a reviewed decision.

## Fixture

From the fixture project `tests/fixtures/allowed-autoloads/`.

`gdarch.toml`:

```ini
preset = "only"

[presets.only]

[rules]
allowed-autoloads = { level = "error", allow = ["Events"] }
```

`project.godot`:

```ini
; Engine configuration file.

config_version=5

[application]

config/name="allowed-autoloads"

[autoload]

Events="*res://events.gd"
Sound="*res://sound.gd"
```

## Settings

| Setting | Default | Meaning |
|---|---|---|
| `allow` | `[]` | The autoload names `project.godot` may declare. |

## Presets

Family: coupling. Added in gdarch 0.1.0.

The rule is in no preset.

With no config, the rule's level is `off`.

## Baseline

One entry keyed by the autoload name, at `project.godot`.

## Sources

- Loose: [Godot 4.7 docs, Autoloads versus regular nodes](https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html). Verified on avoiding global state. The page proposes no allow list.

  > Godot offers many ways to avoid global state thanks to the node tree and signals.
