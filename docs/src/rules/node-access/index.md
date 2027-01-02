---
icon: lucide/list-tree
tags:
  - Reference
---

# :lucide-list-tree: Node access

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`editable-children`](../editable-children.md) | A scene that turns on Editable Children for another scene | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`foreign-node-access`](../foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`long-node-path`](../long-node-path.md) | A node path that goes through too many nodes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`node-path-leaves-scene`](../node-path-leaves-scene.md) | An exported `NodePath` that points outside its scene | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`node-search`](../node-search.md) | A `find_child()` or `find_children()` call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-attach`](../root-attach.md) | A node added directly to the root of the scene tree | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`root-node-access`](../root-node-access.md) | A node looked up from the root of the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`upward-node-access`](../upward-node-access.md) | A script that reaches up the scene tree | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
