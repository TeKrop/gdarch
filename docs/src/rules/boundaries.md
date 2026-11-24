# Boundaries

Which files may use which: layers, ports and their adapters, protected files and private members.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`layer-dependency`](layer-dependency.md) | A dependency that goes against the order of `layers` | `recommended` (error), `strict` (error) | error |
| [`port-only-use`](port-only-use.md) | Code that names a port's adapter outside the wiring | `recommended` (error), `strict` (error) | error |
| [`private-member-access`](private-member-access.md) | A `_member` used on anything but `self` | `strict` (warn) | off |
| [`protected-use`](protected-use.md) | A use of protected files from a file outside `allow` | `recommended` (error), `strict` (error) | error |
