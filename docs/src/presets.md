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
| [`allowed-autoloads`](rules/allowed-autoloads.md) | An autoload missing from the `allow` list | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`class-ref-cycle`](rules/class-ref-cycle.md) | Files that need each other through a `class_name` | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`dependency-cycle`](rules/dependency-cycle.md) | Files that depend on each other | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`dropped-scene-child`](rules/dropped-scene-child.md) | An added node that Godot drops when it saves the scene | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`editable-children`](rules/editable-children.md) | A scene that turns on Editable Children for another scene | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`folder-cycle`](rules/folder-cycle.md) | Folders that depend on each other | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](rules/forbidden-use.md) | A use of a file that a `forbidden` entry rules out | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`foreign-node-access`](rules/foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`layer-dependency`](rules/layer-dependency.md) | A use of a file that your `layers` don't allow | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`local-bus-signal`](rules/local-bus-signal.md) | An autoload signal that only nearby nodes use | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`long-node-path`](rules/long-node-path.md) | A node path that goes through too many nodes | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`member-by-name`](rules/member-by-name.md) | A method or property named by a string in a call | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`missing-resource-path`](rules/missing-resource-path.md) | A `res://` or `uid://` path to a missing file | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-path-leaves-scene`](rules/node-path-leaves-scene.md) | An exported `NodePath` that points outside its scene | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](rules/node-search.md) | A `find_child()` or `find_children()` call | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`overloaded-script`](rules/overloaded-script.md) | A large script that depends on many files | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`port-only-use`](rules/port-only-use.md) | Code that names a subclass of a script in `ports` | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](rules/private-member-access.md) | A private `_member` used on another object | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`protected-use`](rules/protected-use.md) | A use of a protected file by a file outside `allow` | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`public-interface`](rules/public-interface.md) | A class with too many public members | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`root-attach`](rules/root-attach.md) | A node added directly to the root of the scene tree | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`root-node-access`](rules/root-node-access.md) | A node looked up from the root of the scene tree | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`scene-inheritance-depth`](rules/scene-inheritance-depth.md) | A scene that inherits through too many scenes | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`script-inheritance-depth`](rules/script-inheritance-depth.md) | A class that inherits through too many classes | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`signal-bubbling`](rules/signal-bubbling.md) | A signal passed up through two or more parents in a row | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](rules/signal-by-name.md) | A signal named by a string when connected or emitted | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`static-var`](rules/static-var.md) | A public `static var`, which any script can change | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`unused-file`](rules/unused-file.md) | A file that the game doesn't seem to use | :lucide-circle-minus:{ .level-off } off | :lucide-triangle-alert:{ .level-warn } warn |
| [`upward-node-access`](rules/upward-node-access.md) | A script that reaches up the scene tree | :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
