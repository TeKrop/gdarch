# Presets

`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. `recommended` holds the rules with a verified source and few false positives. `strict` adds the rules with loose sources or thresholds nobody published, at `warn`.

## `recommended`

| Rule | Level |
|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | error |

## `strict`

| Rule | Level |
|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | error |
