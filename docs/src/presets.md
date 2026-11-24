# 📦 Presets

`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. A rule no preset holds is off until `[rules]` turns it on.

## `recommended`

The rules with a verified source and few false positives.

## `strict`

The rules of `recommended`, plus the rules with loose sources or thresholds nobody published, at `warn`.

## Rules by preset

| Rule | What it flags | `recommended` | `strict` |
|---|---|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | A dependency cycle between files | error | error |
| [`fan-in`](rules/fan-in.md) | A file that more than `max` files depend on | off | warn |
| [`fan-out`](rules/fan-out.md) | A file that depends on more than `max` files | off | warn |
| [`folder-cycle`](rules/folder-cycle.md) | A dependency cycle between folder groups | error | error |
| [`foreign-node-access`](rules/foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | off | warn |
| [`layer-dependency`](rules/layer-dependency.md) | A dependency that goes against the order of `layers` | error | error |
| [`long-node-path`](rules/long-node-path.md) | A node path with more than `max` segments | off | warn |
| [`node-search`](rules/node-search.md) | A `find_child()` or `find_children()` call | off | warn |
| [`port-only-use`](rules/port-only-use.md) | Code that names a port's adapter outside the wiring | error | error |
| [`private-member-access`](rules/private-member-access.md) | A `_member` used on anything but `self` | off | warn |
| [`protected-use`](rules/protected-use.md) | A use of protected files from a file outside `allow` | error | error |
| [`public-interface`](rules/public-interface.md) | A class with too many public members | off | warn |
| [`root-node-access`](rules/root-node-access.md) | A node lookup from the scene tree's root | error | error |
| [`scene-inheritance-depth`](rules/scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | off | warn |
| [`script-inheritance-depth`](rules/script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | off | warn |
| [`signal-by-name`](rules/signal-by-name.md) | A signal connected or emitted by its name as a string | error | error |
| [`static-var`](rules/static-var.md) | A `static var`, which is global state | off | warn |
| [`upward-node-access`](rules/upward-node-access.md) | A script that reaches up the scene tree | error | error |
