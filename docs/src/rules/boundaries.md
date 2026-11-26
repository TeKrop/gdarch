# 🧱 Boundaries

Which files may use which: layers, ports and their adapters, protected files and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`layer-dependency`](layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`missing-resource-path`](missing-resource-path.md) | A `res://` or `uid://` path that names nothing | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`port-only-use`](port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`private-member-access`](private-member-access.md) | A `_member` used on anything but `self` | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`protected-use`](protected-use.md) | A use of protected files from a file outside `allow` | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
