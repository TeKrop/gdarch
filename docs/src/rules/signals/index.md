---
icon: lucide/radio
tags:
  - Reference
---

# :lucide-radio: Signals

How scripts connect and emit signals.

| Rule | What it flags | Presets | Default level |
|---|---|---|---|
| [`local-bus-signal`](../local-bus-signal.md) | An autoload signal that only nearby nodes use | `strict` :lucide-triangle-alert:{ .level-warn } warn | :lucide-circle-minus:{ .level-off } off |
| [`signal-bubbling`](../signal-bubbling.md) | A signal passed up through two or more parents in a row | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
| [`signal-by-name`](../signal-by-name.md) | A signal named by a string when connected or emitted | `recommended` :lucide-circle-x:{ .level-error } error, `strict` :lucide-circle-x:{ .level-error } error | :lucide-circle-x:{ .level-error } error |
