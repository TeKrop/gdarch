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
| [`protected-use`](protected-use.md) | boundaries | `recommended` (error), `strict` (error) | error |
| [`root-node-access`](root-node-access.md) | node access | `recommended` (error), `strict` (error) | error |
| [`upward-node-access`](upward-node-access.md) | node access | `recommended` (error), `strict` (error) | error |
