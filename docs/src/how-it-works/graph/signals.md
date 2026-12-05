---
icon: lucide/signal
tags:
  - Explanation
---

# :lucide-signal: Signal receivers and flows {.domain .domain-graph}

## Signal receivers

gdarch reads the type of the object a signal belongs to from the script:

- `self`, written or implied, and a bare member name, which it looks up on
  the `extends` chain of the class the code sits in, the file or an inner
  class;
- an autoload, and an engine singleton such as `Input`;
- a node lookup, `$Path`, `%Name` or `get_node()`, that finds a node in a
  scene, including a lookup that a parent script writes, since it runs on
  the same node;
- a variable or parameter by its type hint: `var hud: Hud`,
  `var hud := Hud.new()`, `var hud := node as Hud`, `func f(hud: Hud)`, and
  `@export` and `@onready` variables;
- an untyped variable whose value is one of the above, as in
  `var hud = %Hud` or `var project := Global.current_project`;
- a loop variable over an `Array[Hud]`, or one typed `for hud: Hud in ...`;
- `get_tree()`, `get_viewport()` and `get_window()`, and anything read on
  them, such as `get_tree().root` or `get_tree().create_timer(1.0)`.

A function's locals and parameters hide the class members of the same name.
A chain such as `hud.shortcuts.picker` resolves one member at a time, through
the declared type of each member in its class's script. A type that names a
project `class_name` gives that script. Any other type is the engine's: the
connection resolves and makes no dependency, since no project file declares
the signal.

gdarch doesn't infer an untyped parameter, an index such as `items[0]`, the
result of any other call, or a member of an engine object, such as
`button.icon`.

## Signal flow

A connection makes `signal-connect` dependencies only from the place that
connects: the script that calls `connect()` or awaits the signal with
`await`, or the `.tscn` file of an editor connection. They go to the file
that declares the signal and to the file of the handler. So `level.gd` connecting `$Player.died` depends on `player.gd`,
and `player.gd` doesn't depend on `level.gd`, which keeps "call down, signal
up" free of cycles.

The direction from the declarer to the handler is a **signal flow**, kept
apart from the dependencies. Its declarer is the script on the `extends` chain
that declares the signal, so an engine signal has no flow. A flow also records
the signal the handler re-emits, when the signal comes from a node below the
handler's and the handler is `my_signal.emit`, or a function or lambda whose
whole body is one emit. Signal rules read flows, and the cycle and fan rules
never do.
