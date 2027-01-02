---
icon: lucide/link
tags:
  - Reference
---

# :lucide-link: Coupling

How files depend on each other: cycles, large scripts that use many files, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](../allowed-autoloads.md) | An autoload missing from the `allow` list | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`class-ref-cycle`](../class-ref-cycle.md) | Files that need each other through a `class_name` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`dependency-cycle`](../dependency-cycle.md) | Files that depend on each other | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`folder-cycle`](../folder-cycle.md) | Folders that depend on each other | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`member-by-name`](../member-by-name.md) | A method or property named by a string in a call | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`overloaded-script`](../overloaded-script.md) | A large script that depends on many files | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`public-interface`](../public-interface.md) | A class with too many public members | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`scene-inheritance-depth`](../scene-inheritance-depth.md) | A scene that inherits through too many scenes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`script-inheritance-depth`](../script-inheritance-depth.md) | A class that inherits through too many classes | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`static-var`](../static-var.md) | A public `static var`, which any script can change | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`unused-file`](../unused-file.md) | A file that the game doesn't seem to use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
