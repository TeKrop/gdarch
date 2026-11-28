---
icon: lucide/network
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

Every occurrence is kept. A script that uses `Pile` on three lines has three
dependencies on `pile.gd`.

## Dropped dependencies

A dependency from a file to itself is dropped.

The scene factory drop removes a script's dependency on a scene whose root node
attaches that same script, so a script can make its own scene. An inherited
scene whose root sets no `script` runs its base scene's root script. The drop
follows the chain to it.

## Tangle

A tangle is a set of two or more project files in which every member reaches
every other member through dependencies. A project with no tangles has
dependencies that all point one way.

gdarch finds tangles with Tarjan's algorithm. It follows dependencies from
file to file, depth first, and looks at each project file once. Each file
goes through these states:

```mermaid
stateDiagram-v2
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
| warnings | One per `class_name` or uid that an earlier file declares |
