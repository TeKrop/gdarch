# 🌳 Node access

How a script reaches other nodes, and how much of the scene tree's shape it then depends on.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`foreign-node-access`](foreign-node-access.md) | `get_node()` or `get_parent()` called on another node | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`long-node-path`](long-node-path.md) | A node path with more than `max` segments | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`node-search`](node-search.md) | A `find_child()` or `find_children()` call | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`root-node-access`](root-node-access.md) | A node lookup from the scene tree's root | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`upward-node-access`](upward-node-access.md) | A script that reaches up the scene tree | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
