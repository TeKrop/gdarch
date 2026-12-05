---
icon: lucide/route
tags:
  - Explanation
---

# :lucide-route: Node paths {.domain .domain-graph}

A script's node lookup, like `$Hud` or `get_node("../Player")`, names a node,
not a file. The node only exists in a scene the script runs in. So gdarch
resolves each lookup once per scene that runs the script, and turns the
node it finds into a `node-path` dependency on the file at that node.

Only a `$Path`, `%Name`, `get_node()` or `get_node_or_null()` called on the
script's own node makes a dependency. `has_node()` only tests for the node.
A lookup on another object, like `hud.get_node("Label")`, starts at a node
gdarch doesn't know. Every lookup is still a node access, which the node
access rules read.

## Composed tree

gdarch resolves lookups against each scene's **composed tree**, the tree
Godot builds at run time:

- It holds the nodes the scene writes.
- An inherited scene adds its base's composed tree under its root.
- An instance of a project scene brings that scene's composed tree.
- A node the scene writes at a path that the base or subscene already holds
  overrides that node. A `script = null` there clears the inherited script.
- An imported model, such as a `.glb`, stays a leaf.
- A scene can instance itself, directly or through other scenes. Godot
  refuses to load such a scene. gdarch stops at the point where the scene
  repeats, and that node stays a leaf.

## Resolving a lookup

```mermaid
flowchart TD
    accDescr: A node lookup on the script's own node is followed in each scene whose composed tree runs the script, starting at the node the script runs on. Walking the path gives nothing when it is absolute, climbs above the composed root or passes a node the tree lacks. Otherwise it reaches a node: the script that runs on it when it is the lookup's own node or one above, else the script the outermost scene attaches to it or the scene it instances. When that is a project file other than the script, the result is an inferred node-path dependency.
    lookup(["A node lookup<br>on the script's own node"]) --> scenes["Each scene whose composed tree<br>runs the script"]
    scenes --> from["Start at the node the script runs on"]
    from --> walk{"Walk the path,<br>one segment at a time"}
    walk -->|"absolute, above the composed root,<br>or through a node the tree lacks"| nothing(["Nothing"])
    walk -->|"a node"| inside{"The lookup's own node,<br>or one above it?"}
    inside -->|yes| running["The script that runs on it"]
    inside -->|no| outer["The script the outermost scene<br>attaches to it, else the scene it instances"]
    running --> isFile{"A project file other<br>than the script?"}
    outer --> isFile
    isFile -->|yes| dep(["node-path dependency,<br>inferred"])
    isFile -->|no| nothing
    class lookup dFacts
    class scenes,from,walk,inside,running,outer,isFile,dep dGraph
    class nothing dNeutral
```

Each project script that runs on a node of the composed tree resolves its
lookups from that node. So a subscene's scripts resolve in every scene that
instances it, and a `..` can climb out of the subscene into the instancing
scene. A walk above the composed root resolves to nothing, since the scene can
be instanced anywhere. An absolute path resolves to nothing too. A second
instance of the same subscene under the same parent doesn't resolve its
scripts again, since it would find the same files.

Several scenes can write the same node. The outermost of them decides the
target's file: the script it attaches to the node, or else the scene it
instances there. When the target is the lookup's own node or one above it,
the file is the script that runs on the target instead. So a
subscene's root reads the same from inside an instance as in the subscene's
own file.

A dependency counts if any scene that runs the script resolves it, and
counts once however many scenes resolve it. It's `inferred`, since the
script may run in a tree gdarch never sees.

Only the lookups of the script attached to the node count. A lookup in a
parent script that it `extends` makes no `node-path` dependency, though
[signal receivers](signals.md#signal-receivers) do read it.

A lookup that finds no node isn't an unresolved reference.

An exported `NodePath` value that a scene writes isn't a lookup and makes no
dependency. The [`node-path-leaves-scene`](../../rules/node-path-leaves-scene.md)
rule reads those values from the scene.

## Unique names

A `%Name` segment finds a node marked `unique_name_in_owner` of the same
owner. It can sit anywhere in a path, as in `$Player/%Gun` or `%Player/%Gun`,
and gdarch looks it up from the node the walk has reached so far.

A scene owns every node it writes, and its base's nodes. An instance root owns
its subscene's nodes. The lookup searches the nodes the reached node owns, then
the nodes its owner owns, as Godot does. So the script on an instance root sees
its subscene's unique nodes and the instancing scene's, and a script below it
sees only the subscene's. A `..` after a `%Name` segment climbs from where the
unique node sits.
