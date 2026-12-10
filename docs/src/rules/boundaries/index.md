---
icon: lucide/brick-wall
tags:
  - Reference
---

# :lucide-brick-wall: Boundaries

Which files may use which: layers, ports and their adapters, protected files, forbidden uses and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`dropped-scene-child`](../dropped-scene-child.md) | A node added inside a subscene that Godot drops on save | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`forbidden-use`](../forbidden-use.md) | A dependency that a `forbidden` entry rules out | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`layer-dependency`](../layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`missing-resource-path`](../missing-resource-path.md) | A `res://` or `uid://` path that names nothing | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`port-only-use`](../port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`private-member-access`](../private-member-access.md) | A `_member` used on anything but `self` | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`protected-use`](../protected-use.md) | A use of protected files from a file outside `allow` | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
