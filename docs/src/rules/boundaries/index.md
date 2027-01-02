---
icon: lucide/brick-wall
tags:
  - Reference
---

# :lucide-brick-wall: Boundaries

Which files may use which: layers, ports and their adapters, protected files, forbidden uses and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`dropped-scene-child`](../dropped-scene-child.md) | An added node that Godot drops when it saves the scene | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](../forbidden-use.md) | A use of a file that a `forbidden` entry rules out | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`layer-dependency`](../layer-dependency.md) | A use of a file that your `layers` don't allow | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`missing-resource-path`](../missing-resource-path.md) | A `res://` or `uid://` path to a missing file | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`port-only-use`](../port-only-use.md) | Code that names a subclass of a script in `ports` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](../private-member-access.md) | A private `_member` used on another object | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`protected-use`](../protected-use.md) | A use of a protected file by a file outside `allow` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
