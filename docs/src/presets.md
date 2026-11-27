# 📦 Presets

`preset` in `gdarch.toml` picks one, and gdarch runs `recommended` when it's unset. A rule no preset holds is off until `[rules]` turns it on.

## `recommended`

The rules with a verified source and few false positives.

## `strict`

The rules of `recommended`, plus the rules with loose sources or thresholds nobody published, at `warn`.

## Rules by preset

| Rule | What it flags | `recommended` | `strict` |
|---|---|---|---|
| [`dependency-cycle`](rules/dependency-cycle.md) | A dependency cycle between files | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`editable-children`](rules/editable-children.md) | A scene that reaches inside a subscene it instances | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`fan-in`](rules/fan-in.md) | A file that more than `max` files depend on | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`fan-out`](rules/fan-out.md) | A file that depends on more than `max` files | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`folder-cycle`](rules/folder-cycle.md) | A dependency cycle between folder groups | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`foreign-node-access`](rules/foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`layer-dependency`](rules/layer-dependency.md) | A dependency that goes against the order of `layers` | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`local-bus-signal`](rules/local-bus-signal.md) | An event bus signal that only one scene and its child use | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`long-node-path`](rules/long-node-path.md) | A node path with more than `max` segments | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`missing-resource-path`](rules/missing-resource-path.md) | A `res://` or `uid://` path that names nothing | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`node-path-leaves-scene`](rules/node-path-leaves-scene.md) | An exported `NodePath` in a scene that points outside it | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`node-search`](rules/node-search.md) | A `find_child()` or `find_children()` call | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`port-only-use`](rules/port-only-use.md) | Code that names a port's adapter outside the wiring | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`private-member-access`](rules/private-member-access.md) | A `_member` used on anything but `self` | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`protected-use`](rules/protected-use.md) | A use of protected files from a file outside `allow` | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`public-interface`](rules/public-interface.md) | A class with too many public members | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`root-node-access`](rules/root-node-access.md) | A node lookup from the scene tree's root | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`scene-inheritance-depth`](rules/scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`script-inheritance-depth`](rules/script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`signal-bubbling`](rules/signal-bubbling.md) | A signal re-emitted through two or more parents in a row | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`signal-by-name`](rules/signal-by-name.md) | A signal connected or emitted by its name as a string | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`static-var`](rules/static-var.md) | A `static var`, which is global state | <span class="chip level-off">off</span> | <span class="chip level-warn">warn</span> |
| [`upward-node-access`](rules/upward-node-access.md) | A script that reaches up the scene tree | <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
