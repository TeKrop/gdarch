---
icon: lucide/radio
tags:
  - Reference
---

# :lucide-radio: Signals

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](../local-bus-signal.md) | An event bus signal that only one scene and its child use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`signal-bubbling`](../signal-bubbling.md) | A signal re-emitted through two or more parents in a row | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](../signal-by-name.md) | A signal connected or emitted by its name as a string | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
