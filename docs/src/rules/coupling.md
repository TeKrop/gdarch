# 🔗 Coupling

How files depend on each other: cycles, files that many others use or that use many others, global state and deep inheritance.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`allowed-autoloads`](allowed-autoloads.md) | An autoload that isn't in `allow` | none | <span class="chip level-off">off</span> |
| [`dependency-cycle`](dependency-cycle.md) | A dependency cycle between files | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`fan-in`](fan-in.md) | A file that more than `max` files depend on | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`fan-out`](fan-out.md) | A file that depends on more than `max` files | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`folder-cycle`](folder-cycle.md) | A dependency cycle between folder groups | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`public-interface`](public-interface.md) | A class with too many public members | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`scene-inheritance-depth`](scene-inheritance-depth.md) | An inherited scene more than `max` steps deep | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`script-inheritance-depth`](script-inheritance-depth.md) | A class more than `max` classes deep in its `extends` chain | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`static-var`](static-var.md) | A `static var`, which is global state | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
