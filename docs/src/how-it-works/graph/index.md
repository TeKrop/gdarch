---
icon: lucide/network
tags:
  - Explanation
---

# :lucide-network: The dependency graph {.domain .domain-graph}

## Dependency

A dependency is one place where a project file uses another, after resolution.
Each reference resolves to zero or one dependency.

| Field | Meaning |
|---|---|
| from | The project file that uses the other |
| line | Where, in `from` |
| to | The project file being used |
| mechanism | Copied from the reference |
| confidence | How sure gdarch is that the dependency exists: `certain`, or `inferred` for a `node-path` dependency and a `signal-connect` made in code |

Every occurrence is kept, one per line. A script that uses `Pile` on three
lines has three dependencies on `pile.gd`. Two uses on one line, as in
`var pile: Pile = Pile.new()`, make one.

| Mechanism | From and to | Made by |
|---|---|---|
| `extends` | A script to its parent script, by path or `class_name` | [Resolution](resolution.md) |
| `class-ref` | A script to the script whose `class_name` it names | Resolution |
| `preload`, `load` | A script to the file at a literal path, or at a constant's string | Resolution |
| `autoload` | A script to the file of an autoload it names | Resolution |
| `attaches` | A scene or resource to the script in `script = ExtResource(...)` | Resolution |
| `instances` | A scene to the subscene it instances | Resolution |
| `resource-ref` | A scene or resource to a `.tscn` or `.tres` in a property | Resolution |
| `node-path` | A script to the file at the node a lookup finds | [Node paths](node-paths.md) |
| `signal-connect` | The connecting place to the file that declares the signal, and to the file of the handler | [Signal flows](signals.md#signal-flow) |

A type check counts as a use: `if body is Coin` makes a `class-ref`
dependency on `coin.gd`. Godot's
[interfaces page](https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html)
says the same of a cast check: "Tricky if one executes a cast check for a
user-defined type as it forces more dependencies."

## Building the graph

Graph building takes every file's facts at once. It builds the lookup
tables, resolves each reference on its own, then adds what needs the scene
trees, and drops what doesn't count:

```mermaid
sequenceDiagram
    accDescr: Graph building asks Resolution to build its tables and gets duplicate warnings back, then resolves each reference to a file, nothing or unresolved. It drops self-dependencies, asks Node paths and signals for their dependencies and signal flows, drops scene factory dependencies and duplicates, asks Tangle detection for the tangles, then finds the event buses and missing paths.
    box rgb(from var(--graph) r g b / 0.16) Graph
        participant graph as Graph building
        participant resolver as Resolution
        participant scenes as Node paths and signals
        participant tangles as Tangle detection
    end
    graph->>resolver: build the tables
    resolver-->>graph: duplicate warnings
    loop each reference
        graph->>resolver: the reference
        resolver-->>graph: file, nothing or unresolved
    end
    graph->>graph: drop self-dependencies
    graph->>scenes: connections, lookups
    scenes-->>graph: dependencies, signal flows
    graph->>graph: scene factory drop, dedup
    graph->>tangles: files and dependencies
    tangles-->>graph: tangles
    graph->>graph: event buses, missing paths
```

## Dropped dependencies

A dependency from a file to itself is dropped, whatever made it. So is a
`resource-ref` to a file that isn't a `.tscn` or `.tres`.

The scene factory drop removes a script's dependency on a scene whose root node
attaches that same script, so a script can make its own scene. An inherited
scene whose root sets no `script` runs its base scene's root script. The drop
follows the chain to it.

A script that runs in several scenes resolves its node lookups once per scene,
and each `node-path` dependency counts once. [Node paths](node-paths.md)
covers lookups.

## Tangle

A tangle is a set of two or more project files in which every member reaches
every other member through dependencies. A project with no tangles has
dependencies that all point one way.

gdarch finds tangles with Tarjan's algorithm. It follows dependencies from
file to file, depth first, and looks at each project file once. Each file
goes through these states:

```mermaid
stateDiagram-v2
    accDescr: A file starts not visited. A search reaches it and visits it, following each dependency. When done, it waits if it reaches an earlier open file, and is placed in a group once that file is placed, or right away otherwise. A group of two or more files makes each a member of a tangle, and a file alone is in no tangle.
    unvisited: Not visited
    visiting: Being visited
    waiting: Waiting
    placed: Placed in a group
    state size <<choice>>
    [*] --> unvisited
    unvisited --> visiting: a search reaches it
    visiting --> visiting: follows its next dependency
    visiting --> waiting: done, reaches an earlier open file
    visiting --> placed: done, reaches no earlier open file
    waiting --> placed: that earlier file is placed
    placed --> size
    size --> tangle: two or more files in the group
    size --> alone: the file alone
    tangle: Member of a tangle
    alone: In no tangle
    tangle --> [*]
    alone --> [*]
    class unvisited,alone dNeutral
    class visiting,waiting,placed,tangle dGraph
```

A file is open from the moment a search reaches it until it's placed in a
group. "Done" means every dependency of the file has been followed. A file
that's done but still reaches an earlier open file waits, because that
earlier file can reach it back. When the earliest file of
such a group finishes, it closes the whole group at once.

## Analyzed project

The analyzed project bundles the graph that every rule reads.

| Field | Meaning |
|---|---|
| files | Every project file, sorted |
| dependencies | Every dependency, sorted by from, line, to, mechanism |
| tangles | Each tangle's member files, sorted, and the tangles sorted by first member |
| unresolved | Every unresolved reference, sorted, with the target as the file writes it |
| signal flows | Every signal flow, sorted |
| event buses | The script of each singleton autoload that declares only signals, by name |
| missing paths | Every `res://` or `uid://` path that names nothing on disk, sorted |
| autoloads | Every `[autoload]` entry of `project.godot`, in file order |
| scripts | Each script's [facts](../facts.md), whole |
| class depths | How many project classes deep each class of each script is, the file's class first |
| chain origins | What each member chain or element that a call names a member on holds, such as `game.hud` in `game.hud.call("go")` or `games[0]` in `games[0].call("go")` |
| scenes | What the rules read of each scene and resource: nodes, `[editable]` entries and exported `NodePath` values |
| inherited scenes | Every scene whose root instances another file |
| warnings | One per `class_name` or uid that an earlier file declares |

Missing paths and unresolved references are two lists. An unresolved
reference is one that should have made a dependency. Only `missing-resource-path` reads
missing paths. A missing path can come from any whole `res://` or `uid://`
string, from an `ext_resource`, or from the main scene and autoloads in
`project.godot`.
