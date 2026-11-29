---
icon: lucide/flask-conical
---

# :lucide-flask-conical: A worked example

Take three scripts in a `game/` folder.

```gdscript
# game/board.gd
class_name Board
extends Node
const Card = preload("res://game/card.gd")
var pile: Pile
```

```gdscript
# game/card.gd
extends Node
const PileScript = preload("pile.gd")
var board = load("game/board.gd")
```

```gdscript
# game/pile.gd
class_name Pile
extends "res://game/board.gd"
```

1. **Extraction** records `board.gd`'s references: `extends Node` (a class
   name), a `preload` of `res://game/card.gd`, and a `class-ref` to `Pile`.
2. **Resolution** builds the class table (`Board` maps to `game/board.gd`,
   `Pile` to `game/pile.gd`), then resolves every reference:

   ```text
   game/board.gd:2  extends Node              -> nothing, an engine class
   game/board.gd:3  preload res://...card.gd  -> game/card.gd
   game/board.gd:4  class-ref Pile            -> game/pile.gd
   game/card.gd:2   preload "pile.gd"         -> game/pile.gd   (script's folder)
   game/card.gd:3   load "game/board.gd"      -> game/board.gd  (from res://)
   game/pile.gd:2   extends "res://...board"  -> game/board.gd
   ```

   The two relative paths resolve differently. If `card.gd` wrote
   `preload("game/board.gd")`, it would look for `game/game/board.gd`.
3. **Tangle detection** finds that all three files reach each other through
   these 5 dependencies, so they form one tangle.
4. **The rule** `dependency-cycle` reports one violation on `game/board.gd`,
   the first member in path order.
5. **Output** prints the shortest cycle through `game/board.gd` and counts
   the rest. The sample sets `dependency-cycle` to `error`. The `strict` preset sets it to `warn`:

   ```text
   game/board.gd: error[dependency-cycle] 3 files depend on each other through 5 dependencies: game/board.gd -> game/card.gd -> game/board.gd
       game/board.gd:3 -> game/card.gd (preload)
       game/card.gd:3 -> game/board.gd (load)
       ... 3 more dependencies between 1 more file, see --format full

   Checked 3 files (3 gd) in 0.00s
   Found 1 error
   Read the rule with gdarch rule dependency-cycle
   ```

   The exit code is 1.
