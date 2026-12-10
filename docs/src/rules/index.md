---
icon: lucide/ruler
tags:
  - Reference
---

# :lucide-ruler: Rules

Every built-in rule by family, then project rules. Each family's table gives what a rule flags, the presets it's in and its level with no config. `gdarch rule` lists the same rules in a terminal, and `gdarch rule <id>` prints a rule's page.

## [:lucide-link: Coupling](coupling/index.md)

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload that isn't in `allow` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`class-ref-cycle`](class-ref-cycle.md) | A dependency cycle between files that needs a class-ref | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`dependency-cycle`](dependency-cycle.md) | A dependency cycle between files | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`fan-in`](fan-in.md) | A file that more than `max` files depend on | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`fan-out`](fan-out.md) | A file that depends on more than `max` files | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`folder-cycle`](folder-cycle.md) | A dependency cycle between folder groups | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`member-by-name`](member-by-name.md) | A method or property named by a string in a call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`static-var`](static-var.md) | A `static var`, which is global state | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`unused-file`](unused-file.md) | A file that no root reaches | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |

## [:lucide-brick-wall: Boundaries](boundaries/index.md)

Which files may use which: layers, ports and their adapters, protected files, forbidden uses and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`dropped-scene-child`](dropped-scene-child.md) | A node added inside a subscene that Godot drops on save | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](forbidden-use.md) | A dependency that a `forbidden` entry rules out | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`layer-dependency`](layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`missing-resource-path`](missing-resource-path.md) | A `res://` or `uid://` path that names nothing | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`port-only-use`](port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](private-member-access.md) | A `_member` used on anything but `self` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`protected-use`](protected-use.md) | A use of protected files from a file outside `allow` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-list-tree: Node access](node-access/index.md)

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`editable-children`](editable-children.md) | A scene that reaches inside a subscene it instances | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`foreign-node-access`](foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`long-node-path`](long-node-path.md) | A node path with more than `max` segments | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`node-path-leaves-scene`](node-path-leaves-scene.md) | An exported `NodePath` in a scene that points outside it | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](node-search.md) | A `find_child()` or `find_children()` call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-attach`](root-attach.md) | A node added as a child of the scene tree's root | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-node-access`](root-node-access.md) | A node lookup from the scene tree's root | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`upward-node-access`](upward-node-access.md) | A script that reaches up the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-radio: Signals](signals/index.md)

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](local-bus-signal.md) | An event bus signal that only one scene and its child use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`signal-bubbling`](signal-bubbling.md) | A signal re-emitted through two or more parents in a row | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](signal-by-name.md) | A signal connected or emitted by its name as a string | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-pencil-ruler: Project rules](../project-rules.md)

Rules you write in `gdarch.toml` for your project's own conventions, when no built-in rule checks them.
