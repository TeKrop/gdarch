# 📡 Signals

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](local-bus-signal.md) | An event bus signal that only one scene and its child use | `strict` <span class="chip level-warn">warn</span> | <span class="chip level-off">off</span> |
| [`signal-bubbling`](signal-bubbling.md) | A signal re-emitted through two or more parents in a row | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
| [`signal-by-name`](signal-by-name.md) | A signal connected or emitted by its name as a string | `recommended` <span class="chip level-error">error</span>, `strict` <span class="chip level-error">error</span> | <span class="chip level-error">error</span> |
