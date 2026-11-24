# 📦 Presets

`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. `recommended` holds the rules with a verified source and few false positives. `strict` adds the rules with loose sources or thresholds nobody published, at `warn`.

## `recommended`

| Rule | Level |
|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | error |
| [`folder-cycle`](rules/folder-cycle.md) | error |
| [`layer-dependency`](rules/layer-dependency.md) | error |
| [`port-only-use`](rules/port-only-use.md) | error |
| [`protected-use`](rules/protected-use.md) | error |
| [`root-node-access`](rules/root-node-access.md) | error |
| [`signal-by-name`](rules/signal-by-name.md) | error |
| [`upward-node-access`](rules/upward-node-access.md) | error |

## `strict`

| Rule | Level |
|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | error |
| [`fan-in`](rules/fan-in.md) | warn |
| [`fan-out`](rules/fan-out.md) | warn |
| [`folder-cycle`](rules/folder-cycle.md) | error |
| [`foreign-node-access`](rules/foreign-node-access.md) | warn |
| [`layer-dependency`](rules/layer-dependency.md) | error |
| [`long-node-path`](rules/long-node-path.md) | warn |
| [`node-search`](rules/node-search.md) | warn |
| [`port-only-use`](rules/port-only-use.md) | error |
| [`private-member-access`](rules/private-member-access.md) | warn |
| [`protected-use`](rules/protected-use.md) | error |
| [`public-interface`](rules/public-interface.md) | warn |
| [`root-node-access`](rules/root-node-access.md) | error |
| [`scene-inheritance-depth`](rules/scene-inheritance-depth.md) | warn |
| [`script-inheritance-depth`](rules/script-inheritance-depth.md) | warn |
| [`signal-by-name`](rules/signal-by-name.md) | error |
| [`static-var`](rules/static-var.md) | warn |
| [`upward-node-access`](rules/upward-node-access.md) | error |
