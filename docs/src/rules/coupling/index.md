---
icon: lucide/link
tags:
  - Reference
---

# :lucide-link: Coupling

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](../allowed-autoloads.md) | An autoload that isn't in `allow` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`class-ref-cycle`](../class-ref-cycle.md) | A dependency cycle between files that needs a class-ref | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`dependency-cycle`](../dependency-cycle.md) | A dependency cycle between files | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`fan-in`](../fan-in.md) | A file that more than `max` files depend on | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`fan-out`](../fan-out.md) | A file that depends on more than `max` files | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`folder-cycle`](../folder-cycle.md) | A dependency cycle between folder groups | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`member-by-name`](../member-by-name.md) | A method or property named by a string in a call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`public-interface`](../public-interface.md) | A class with too many public members | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`scene-inheritance-depth`](../scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`script-inheritance-depth`](../script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`static-var`](../static-var.md) | A `static var`, which is global state | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`unused-file`](../unused-file.md) | A file that no root reaches | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
