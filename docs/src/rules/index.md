# 📏 Rules

Every built-in rule, with its family, the presets it's in and its level with no config. `gdarch rule` prints the same list, and `gdarch rule <id>` a rule's page.

| Rule | Family | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | coupling | none | off |
| [`dependency-cycle`](dependency-cycle.md) | coupling | `recommended` (error), `strict` (error) | error |
| [`fan-in`](fan-in.md) | coupling | `strict` (warn) | off |
| [`fan-out`](fan-out.md) | coupling | `strict` (warn) | off |
| [`folder-cycle`](folder-cycle.md) | coupling | `recommended` (error), `strict` (error) | error |
| [`foreign-node-access`](foreign-node-access.md) | node access | `strict` (warn) | off |
| [`layer-dependency`](layer-dependency.md) | boundaries | `recommended` (error), `strict` (error) | error |
| [`long-node-path`](long-node-path.md) | node access | `strict` (warn) | off |
| [`node-search`](node-search.md) | node access | `strict` (warn) | off |
| [`port-only-use`](port-only-use.md) | boundaries | `recommended` (error), `strict` (error) | error |
| [`private-member-access`](private-member-access.md) | boundaries | `strict` (warn) | off |
| [`protected-use`](protected-use.md) | boundaries | `recommended` (error), `strict` (error) | error |
| [`public-interface`](public-interface.md) | coupling | `strict` (warn) | off |
| [`root-node-access`](root-node-access.md) | node access | `recommended` (error), `strict` (error) | error |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | coupling | `strict` (warn) | off |
| [`script-inheritance-depth`](script-inheritance-depth.md) | coupling | `strict` (warn) | off |
| [`signal-by-name`](signal-by-name.md) | signals | `recommended` (error), `strict` (error) | error |
| [`static-var`](static-var.md) | coupling | `strict` (warn) | off |
| [`upward-node-access`](upward-node-access.md) | node access | `recommended` (error), `strict` (error) | error |
