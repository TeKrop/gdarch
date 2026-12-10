---
icon: lucide/package
tags:
  - Reference
---

# :lucide-package: Presets

`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. A rule no preset holds is off until `[rules]` turns it on.

## `recommended`

The rules with a verified source and few false positives.

## `strict`

The rules of `recommended`, plus the rules with loose sources, thresholds nobody published, or too many false positives on real projects for an `error`, at `warn`.

## Rules by preset

| Rule | What it flags | `recommended` | `strict` |
|---|---|---|---|
| [`allowed-autoloads`](rules/allowed-autoloads.md) | An autoload that isn't in `allow` | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`class-ref-cycle`](rules/class-ref-cycle.md) | A dependency cycle between files that needs a class-ref | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`dependency-cycle`](rules/dependency-cycle.md) | A dependency cycle between files | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`dropped-scene-child`](rules/dropped-scene-child.md) | A node added inside a subscene that Godot drops on save | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`editable-children`](rules/editable-children.md) | A scene that reaches inside a subscene it instances | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`fan-in`](rules/fan-in.md) | A file that more than `max` files depend on | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`fan-out`](rules/fan-out.md) | A file that depends on more than `max` files | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`folder-cycle`](rules/folder-cycle.md) | A dependency cycle between folder groups | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](rules/forbidden-use.md) | A dependency that a `forbidden` entry rules out | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`foreign-node-access`](rules/foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`layer-dependency`](rules/layer-dependency.md) | A dependency that goes against the order of `layers` | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`local-bus-signal`](rules/local-bus-signal.md) | An event bus signal that only one scene and its child use | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`long-node-path`](rules/long-node-path.md) | A node path with more than `max` segments | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`member-by-name`](rules/member-by-name.md) | A method or property named by a string in a call | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`missing-resource-path`](rules/missing-resource-path.md) | A `res://` or `uid://` path that names nothing | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-path-leaves-scene`](rules/node-path-leaves-scene.md) | An exported `NodePath` in a scene that points outside it | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](rules/node-search.md) | A `find_child()` or `find_children()` call | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`port-only-use`](rules/port-only-use.md) | Code that names a port's adapter outside the wiring | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](rules/private-member-access.md) | A `_member` used on anything but `self` | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`protected-use`](rules/protected-use.md) | A use of protected files from a file outside `allow` | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`public-interface`](rules/public-interface.md) | A class with too many public members | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`root-attach`](rules/root-attach.md) | A node added as a child of the scene tree's root | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`root-node-access`](rules/root-node-access.md) | A node lookup from the scene tree's root | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`scene-inheritance-depth`](rules/scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`script-inheritance-depth`](rules/script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`signal-bubbling`](rules/signal-bubbling.md) | A signal re-emitted through two or more parents in a row | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](rules/signal-by-name.md) | A signal connected or emitted by its name as a string | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`static-var`](rules/static-var.md) | A `static var`, which is global state | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`unused-file`](rules/unused-file.md) | A file that no root reaches | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`upward-node-access`](rules/upward-node-access.md) | A script that reaches up the scene tree | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
