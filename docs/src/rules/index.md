# 📏 Rules

Every built-in rule by family, with what it flags, the presets it's in and its level with no config. `gdarch rule` lists the same rules in a terminal, and `gdarch rule <id>` prints a rule's page.

## [Coupling](coupling.md)

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload that isn't in `allow` | none | off |
| [`dependency-cycle`](dependency-cycle.md) | A dependency cycle between files | `recommended` (error), `strict` (error) | error |
| [`fan-in`](fan-in.md) | A file that more than `max` files depend on | `strict` (warn) | off |
| [`fan-out`](fan-out.md) | A file that depends on more than `max` files | `strict` (warn) | off |
| [`folder-cycle`](folder-cycle.md) | A dependency cycle between folder groups | `recommended` (error), `strict` (error) | error |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` (warn) | off |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` (warn) | off |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` (warn) | off |
| [`static-var`](static-var.md) | A `static var`, which is global state | `strict` (warn) | off |

## [Boundaries](boundaries.md)

Which files may use which: layers, ports and their adapters, protected files and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`layer-dependency`](layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` (error), `strict` (error) | error |
| [`port-only-use`](port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` (error), `strict` (error) | error |
| [`private-member-access`](private-member-access.md) | A `_member` used on anything but `self` | `strict` (warn) | off |
| [`protected-use`](protected-use.md) | A use of protected files from a file outside `allow` | `recommended` (error), `strict` (error) | error |

## [Node access](node-access.md)

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`foreign-node-access`](foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` (warn) | off |
| [`long-node-path`](long-node-path.md) | A node path with more than `max` segments | `strict` (warn) | off |
| [`node-search`](node-search.md) | A `find_child()` or `find_children()` call | `strict` (warn) | off |
| [`root-node-access`](root-node-access.md) | A node lookup from the scene tree's root | `recommended` (error), `strict` (error) | error |
| [`upward-node-access`](upward-node-access.md) | A script that reaches up the scene tree | `recommended` (error), `strict` (error) | error |

## [Signals](signals.md)

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`signal-by-name`](signal-by-name.md) | A signal connected or emitted by its name as a string | `recommended` (error), `strict` (error) | error |
