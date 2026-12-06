---
icon: lucide/list-tree
tags:
  - Reference
---

# :lucide-list-tree: Node access

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`editable-children`](../editable-children.md) | A scene that reaches inside a subscene it instances | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`foreign-node-access`](../foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`long-node-path`](../long-node-path.md) | A node path with more than `max` segments | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`node-path-leaves-scene`](../node-path-leaves-scene.md) | An exported `NodePath` in a scene that points outside it | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](../node-search.md) | A `find_child()` or `find_children()` call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-attach`](../root-attach.md) | A node added as a child of the scene tree's root | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-node-access`](../root-node-access.md) | A node lookup from the scene tree's root | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`upward-node-access`](../upward-node-access.md) | A script that reaches up the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
