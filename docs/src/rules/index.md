---
icon: lucide/ruler
tags:
  - Reference
---

# :lucide-ruler: Rules

Every built-in rule by family, then project rules. Each family's table gives what a rule flags, the presets it's in and its level with no config. `gdarch rule` lists the same rules in a terminal, and `gdarch rule <id>` prints a rule's page.

## [:lucide-link: Coupling](coupling/index.md)

How files depend on each other: cycles, large scripts that use many files, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload missing from the `allow` list | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`class-ref-cycle`](class-ref-cycle.md) | Files that need each other through a `class_name` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`dependency-cycle`](dependency-cycle.md) | Files that depend on each other | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`folder-cycle`](folder-cycle.md) | Folders that depend on each other | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`member-by-name`](member-by-name.md) | A method or property named by a string in a call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`overloaded-script`](overloaded-script.md) | A large script that depends on many files | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | A scene that inherits through too many scenes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class that inherits through too many classes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`static-var`](static-var.md) | A public `static var`, which any script can change | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`unused-file`](unused-file.md) | A file that the game doesn't seem to use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |

## [:lucide-brick-wall: Boundaries](boundaries/index.md)

Which files may use which: layers, ports and their adapters, protected files, forbidden uses and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`dropped-scene-child`](dropped-scene-child.md) | An added node that Godot drops when it saves the scene | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](forbidden-use.md) | A use of a file that a `forbidden` entry rules out | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`layer-dependency`](layer-dependency.md) | A use of a file that your `layers` don't allow | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`missing-resource-path`](missing-resource-path.md) | A `res://` or `uid://` path to a missing file | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`port-only-use`](port-only-use.md) | Code that names a subclass of a script in `ports` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](private-member-access.md) | A private `_member` used on another object | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`protected-use`](protected-use.md) | A use of a protected file by a file outside `allow` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-list-tree: Node access](node-access/index.md)

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`editable-children`](editable-children.md) | A scene that turns on Editable Children for another scene | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`foreign-node-access`](foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`long-node-path`](long-node-path.md) | A node path that goes through too many nodes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`node-path-leaves-scene`](node-path-leaves-scene.md) | An exported `NodePath` that points outside its scene | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](node-search.md) | A `find_child()` or `find_children()` call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-attach`](root-attach.md) | A node added directly to the root of the scene tree | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-node-access`](root-node-access.md) | A node looked up from the root of the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`upward-node-access`](upward-node-access.md) | A script that reaches up the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-radio: Signals](signals/index.md)

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](local-bus-signal.md) | An autoload signal that only nearby nodes use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`signal-bubbling`](signal-bubbling.md) | A signal passed up through two or more parents in a row | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](signal-by-name.md) | A signal named by a string when connected or emitted | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |

## [:lucide-pencil-ruler: Project rules](../project-rules.md)

Rules you write in `gdarch.toml` for your project's own conventions, when no built-in rule checks them.
