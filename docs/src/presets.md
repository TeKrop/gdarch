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

## `strict`

| Rule | Level |
|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | error |
| [`fan-in`](rules/fan-in.md) | warn |
| [`fan-out`](rules/fan-out.md) | warn |
| [`folder-cycle`](rules/folder-cycle.md) | error |
| [`layer-dependency`](rules/layer-dependency.md) | error |
| [`port-only-use`](rules/port-only-use.md) | error |
| [`protected-use`](rules/protected-use.md) | error |
