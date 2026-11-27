# 📏 Rules

Every built-in rule by family, with what it flags, the presets it's in and its level with no config. `gdarch rule` lists the same rules in a terminal, and `gdarch rule <id>` prints a rule's page.

## [🔗 Coupling](coupling.md)

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload that isn't in `allow` | none | <span class="chip level-off">off</span> |
| [`dependency-cycle`](dependency-cycle.md) | A dependency cycle between files | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`fan-in`](fan-in.md) | A file that more than `max` files depend on | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`fan-out`](fan-out.md) | A file that depends on more than `max` files | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`folder-cycle`](folder-cycle.md) | A dependency cycle between folder groups | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`static-var`](static-var.md) | A `static var`, which is global state | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |

## [🧱 Boundaries](boundaries.md)

Which files may use which: layers, ports and their adapters, protected files and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`layer-dependency`](layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`missing-resource-path`](missing-resource-path.md) | A `res://` or `uid://` path that names nothing | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`port-only-use`](port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`private-member-access`](private-member-access.md) | A `_member` used on anything but `self` | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`protected-use`](protected-use.md) | A use of protected files from a file outside `allow` | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |

## [🌳 Node access](node-access.md)

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`editable-children`](editable-children.md) | A scene that reaches inside a subscene it instances | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`foreign-node-access`](foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`long-node-path`](long-node-path.md) | A node path with more than `max` segments | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`node-path-leaves-scene`](node-path-leaves-scene.md) | An exported `NodePath` in a scene that points outside it | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`node-search`](node-search.md) | A `find_child()` or `find_children()` call | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`root-node-access`](root-node-access.md) | A node lookup from the scene tree's root | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`upward-node-access`](upward-node-access.md) | A script that reaches up the scene tree | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |

## [📡 Signals](signals.md)

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](local-bus-signal.md) | An event bus signal that only one scene and its child use | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`signal-bubbling`](signal-bubbling.md) | A signal re-emitted through two or more parents in a row | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`signal-by-name`](signal-by-name.md) | A signal connected or emitted by its name as a string | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
