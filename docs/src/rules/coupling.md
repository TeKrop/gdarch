# Coupling

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload that isn't in `allow` | none | off |
| [`dependency-cycle`](dependency-cycle.md) | A dependency cycle between files | `recommended` (error), `strict` (error) | error |
| [`fan-in`](fan-in.md) | A file that more than `max` files depend on | `strict` (warn) | off |
| [`fan-out`](fan-out.md) | A file that depends on more than `max` files | `strict` (warn) | off |
| [`folder-cycle`](folder-cycle.md) | A dependency cycle between folder groups | `recommended` (error), `strict` (error) | error |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` (warn) | off |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` (warn) | off |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` (warn) | off |
| [`static-var`](static-var.md) | A `static var`, which is global state | `strict` (warn) | off |
