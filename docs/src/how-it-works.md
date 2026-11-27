# 🧠 How gdarch works

This page describes what happens during one `gdarch check`, and names every
entity involved along the way. It's for anyone who wants to understand the tool
or contribute to it. It describes the code as it is today. The
[last section](#not-built-yet) lists the parts the spec plans that don't exist
yet.

The terms follow the project glossary (`GLOSSARY.md` in the repository). The
full design is in the spec (`SPEC.md`).

The page groups the entities into five domains. Each domain has a color, and
the diagrams use the same colors.

| Domain | Holds |
|---|---|
| <span class="chip domain-project">The project</span> | The project root and the project files |
| <span class="chip domain-facts">Script facts</span> | What each script declares and the references it writes |
| <span class="chip domain-graph">The dependency graph</span> | Dependencies, tangles and the analyzed project |
| <span class="chip domain-rules">Rules</span> | Rules, their sources and levels |
| <span class="chip domain-results">Results</span> | Violations, the outcome, output, exit codes and errors |

## The pipeline

A check is a fixed sequence of stages. Each stage reads the output of the one
before it and never calls another stage. Only the entry point connects them.
In the chart, rectangles are stages, rounded boxes are what they produce,
and dashed boxes are what goes in and comes out.

```mermaid
flowchart TD
    paths[/"Paths on the<br>command line"/] --> findRoot["1 · Find the root"]
    findRoot --> root(["Project root"])
    root --> discovery["2 · Discovery"]
    discovery --> files(["Project files"])
    files -->|"only .gd files"| extraction["3 · Extraction<br>per script, in parallel"]
    extraction --> facts(["Script facts"])
    facts --> resolution["4 · Resolution"]
    files -->|"to resolve against"| resolution
    resolution --> dependencies(["Dependencies"])
    dependencies --> tangleDetection["5 · Tangle detection"]
    tangleDetection --> analyzed(["Analyzed project<br>files, dependencies, tangles"])
    analyzed --> rules["6 · Rules"]
    rules --> violations(["Violations"])
    violations --> counting["7 · Sorting<br>and counting"]
    counting --> outcome(["Outcome"])
    outcome --> output["8 · Output"]
    output --> result[/"Text on stdout<br>and an exit code"/]
    class findRoot,root,discovery,files dProject
    class extraction,facts dFacts
    class resolution,dependencies,tangleDetection,analyzed dGraph
    class rules,violations dRules
    class counting,outcome,output dResults
    class paths,result dNeutral
```

The same run, as the calls between the parts:

```mermaid
sequenceDiagram
    box rgb(from var(--neutral) r g b / 0.12) Entry point
        participant cli as Command line
        participant check as Check
    end
    box rgb(from var(--project) r g b / 0.16) The project
        participant discovery as Discovery
    end
    box rgb(from var(--facts) r g b / 0.16) Script facts
        participant extraction as Extraction
    end
    box rgb(from var(--graph) r g b / 0.16) Graph
        participant resolution as Resolution
    end
    box rgb(from var(--rules) r g b / 0.16) Rules
        participant rules as Rules
    end
    cli->>check: check game/
    check->>discovery: find the root
    discovery-->>check: project root
    check->>rules: build the rule list from gdarch.toml
    rules-->>check: rules and their levels
    check->>discovery: discover files, minus exclude
    discovery-->>check: project files
    rect rgb(from var(--error) r g b / 0.14)
        break no single root, an invalid config, or a file can't be read
            check-->>cli: error, exit code 2
        end
    end
    par each .gd file
        check->>extraction: path and bytes
        extraction-->>check: script facts
    end
    check->>resolution: files and facts
    resolution-->>check: analyzed project
    loop each rule
        check->>rules: analyzed project
        rules-->>check: violations
    end
    check->>check: sort and count
    check-->>cli: outcome
    Note over cli: output writes the text,<br>exit code 0 or 1
```

These properties hold across all stages:

- **Static.** gdarch reads files and never runs the game or the Godot editor.
- **Deterministic.** The same project always produces the same output, byte
  for byte. Every list is sorted before anyone reads it.
- **One reader per concern.** Only discovery touches the filesystem. Only
  extraction knows the GDScript parser. Only resolution looks across files.

## The model at a glance

Every entity on this page, and how many of each the others relate to. The
sections below describe each domain and the fields of its entities.

```mermaid
erDiagram
    root["Project root"]
    file["Project file"]
    facts["Script facts"]
    declaration["Declaration"]
    reference["Reference"]
    dependency["Dependency"]
    tangle["Tangle"]
    rule["Rule"]
    source["Source"]
    violation["Violation"]
    related["Related place"]
    outcome["Outcome"]
    summary["Summary"]
    root ||--o{ file : holds
    file ||--o| facts : "has, when it's a script"
    facts ||--o{ declaration : declares
    facts ||--o{ reference : writes
    reference ||--o| dependency : "resolves to"
    file ||--o{ dependency : "is the from of"
    dependency }o--|| file : "has as its to"
    tangle |o--|{ file : "has as members"
    rule }|--o{ source : cites
    rule ||--o{ violation : reports
    violation }o--|| file : "is reported on"
    violation |o--o| tangle : flags
    violation ||--o{ related : "points to"
    related |o--o| dependency : shows
    outcome ||--o{ violation : lists
    outcome ||--|| summary : has
    class root,file dProject
    class facts,declaration,reference dFacts
    class dependency,tangle dGraph
    class rule,source dRules
    class violation,related,outcome,summary dResults
```

A tangle has at least two members, and a project file belongs to at most one
tangle. Only built-in rules cite sources. Each built-in cites at least one.

## Domain 1: the project {.domain .domain-project}

### Project root

The project root is the folder that holds `project.godot`. gdarch searches
upward from each path given on the command line, and from the current folder
when no path is given. Every path must exist and lead to the same root.

Every path gdarch prints is relative to the project root, uses `/` separators
on every OS, and has no `res://` prefix.

### Project file

A project file is a `.gd`, `.tscn` or `.tres` file under the root that
discovery keeps. Discovery skips:

- any file or folder whose name starts with `.`, on every OS;
- folders that contain a `.gdignore` file (gdarch never reads its contents,
  just as Godot doesn't);
- nested Godot projects, meaning subfolders with their own `project.godot`;
- the script templates folder: the one the `editor/script/templates_search_path`
  project setting names, or `script_templates/` when the setting is absent.
  Templates hold placeholders such as `extends _BASE_` that never resolve.

Discovery ignores `.gitignore` files. Only Godot's own skip rules apply.

Discovery also reads `.uid` files. Since Godot 4.4, `player.gd.uid` holds the
uid of `player.gd`. A `.uid` file is not a project file: it only feeds the uid
table. An `.import` file isn't one either. `icon.png.import` holds the uid of
`icon.png` in its `[remap]` section, and feeds the uid table too.

`project.godot` is not a project file either. gdarch reads three things from
it: the `[autoload]` entries, the `[global_group]` names and
`application/run/main_scene`. An autoload written `Name="*res://x.gd"` has
the `*` singleton marker, so scripts reach it by `Name`.

### External file

An external file is a project file under `addons/`. Rules count dependencies
into it, but gdarch never reports a violation on it: after every rule runs, it
drops each violation whose path is an external file. It also leaves out every
unresolved reference in an external file, since you can't fix the addon's code.

| Field | Meaning |
|---|---|
| path | Relative to the project root |
| content | The raw bytes, read once |

Project files come out sorted by path.

## Domain 2: script facts {.domain .domain-facts}

Extraction turns one script into its **script facts**: what the file declares,
and what it refers to. It reads the file's bytes and nothing else, with no
config and no other file. This means scripts can be extracted in any order, in
parallel, and the results could be cached later.

A script that fails to parse still yields whatever the parser recovered, plus
its first parse error. The error becomes a parse warning on stderr, and the
summary counts the file as unparsed. The exit code doesn't change.

```mermaid
classDiagram
    direction LR
    class facts["Script facts"] {
        path
    }
    class declaration["Declaration"] {
        kind
        name
        line
        public
        enclosing class
    }
    class reference["Reference"] {
        mechanism
        target
        line
        enclosing class
    }
    class kind["Declaration kind"] {
        <<enumeration>>
        class_name
        inner class
        function
        static function
        variable
        exported variable
        static variable
        constant
        enum
        signal
    }
    class mechanism["Mechanism"] {
        <<enumeration>>
        extends
        class-ref
        preload
        load
    }
    class target["Target"] {
        <<one of>>
        a path as written
        a class name
    }
    facts "1" --> "*" declaration : declares
    facts "1" --> "*" reference : writes
    declaration --> kind
    reference --> mechanism
    reference --> target
    cssClass "facts,declaration,reference,kind,mechanism,target" dFacts
```

Extraction walks the parsed script once, from top to bottom. It keeps a stack
of the names each enclosing scope declares, so it can tell a project class
from a local name:

```mermaid
sequenceDiagram
    box rgb(from var(--facts) r g b / 0.16) Script facts
        participant extraction as Extraction
        participant scopes as Scope stack
    end
    box rgb(from var(--neutral) r g b / 0.12) Outside gdarch
        participant parser as GDScript parser
    end
    extraction->>parser: parse the script's bytes
    parser-->>extraction: syntax tree, with what it recovered from errors
    extraction->>extraction: record class_name and every member as declarations
    loop every element of the tree, in source order
        alt entering a file, class body, function or lambda
            extraction->>scopes: push the names it declares
        else a class name, extends, preload or load
            extraction->>scopes: does an enclosing scope declare this name?
            scopes-->>extraction: no
            extraction->>extraction: record a reference
        else leaving a file, class body, function or lambda
            extraction->>scopes: pop its names
        end
    end
```

### Declaration

Something the script defines.

| Field | Meaning |
|---|---|
| kind | `class_name`, inner class, function, static function, variable, exported variable, static variable, constant, enum or signal |
| name | The declared name |
| line | Where it's declared |
| public | True when the name has no leading `_` |
| enclosing class | The inner class it sits in, written `Outer.Inner`, or none at file level |

Each value of an unnamed `enum { A, B }` is a constant of its class, so it is a
constant declaration.

### Reference

A place where the script uses another file, recorded exactly as the script
writes it. A reference isn't resolved. It doesn't know whether its target
exists. Resolution turns references into dependencies later.

| Field | Meaning |
|---|---|
| mechanism | How the script uses the target, see below |
| target | A path as written (`res://`, `uid://` or relative), an inner class of a script by path (`extends "x.gd".Inner`), a name in type position, a name used as a value, a `load()` argument that isn't a literal, or a scene's `ext_resource` entry with its `uid` and `path` |
| line | Where the use appears |
| enclosing class | The inner class it sits in, written `Outer.Inner`, or none at file level. An inner class's own `extends` sits in that class |

| Mechanism | What the script writes |
|---|---|
| `extends` | `extends Board` or `extends "res://game/board.gd"` |
| `class-ref` | A name used as a type or a value that isn't called, as in `var pile: Pile`, `x is Pile`, `Pile.new()` or `position` |
| `preload` | `preload("...")` with a literal path |
| `load` | `load("...")`, with a literal path or any other argument |

A name is in type position after `extends`, in a type hint, and after `is` or
`as`. Any other name is used as a value, as in `Pile.new()` or `position`.
Each reference records the inner class it sits in, so resolution can walk that
class's own `extends` chain. One that names an autoload whose file is missing
counts as a missing path.

Extraction drops names the file itself declares in an enclosing scope (a
parameter, a local variable, a member, an inner class, a value of the enum the
name sits in), because those can't
name another file. A called name like `foo()` is a function, never a class, so
it isn't a reference either. Nor is the key of a Lua-style dictionary entry,
like `k` in `{k = 1}`.

### Scene facts

`.tscn` and `.tres` files share one text format. Extraction parses it into
sections and values, not line by line, so a `[node ...]` line inside a
built-in script's string stays a string. It doesn't read `format=` as an engine
version, and it needs no `load_steps`.

Scene facts hold the file's own `uid`, its `ext_resource` and `sub_resource`
entries, the node tree root first, each `script`, the `[connection]` and
`[editable]` entries, and the `NodePath(...)` values on nodes. Three more
mechanisms come from them:

| Mechanism | What the scene or resource writes |
|---|---|
| `attaches` | `script = ExtResource("...")` in any section |
| `instances` | `instance=ExtResource("...")` on a node, or `instance_placeholder="res://..."` |
| `resource-ref` | `ExtResource("...")` in any other property |

An `ExtResource("...")` with an id that no `ext_resource` declares is still a
reference, which resolution counts as unresolved. A section with a syntax error
is skipped up to the next line that starts with `[`, and the file counts as
unparsed.

## Domain 3: the dependency graph {.domain .domain-graph}

### Dependency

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

### Resolution

Resolution turns each reference into a dependency, into nothing, or into an
unresolved reference. A name and a path take different routes.

```mermaid
flowchart TD
    ref(["Reference"]) --> targetKind{"Target?"}
    targetKind -->|"a name"| inTable{"In the class table?"}
    inTable -->|yes| named["The script that declares it"]
    inTable -->|no| isAutoload{"A singleton autoload?"}
    isAutoload -->|"yes, as autoload"| named
    isAutoload -->|no| isEngine{"An engine name, or in extension_classes?"}
    isEngine -->|yes| nothing(["Nothing"])
    isEngine -->|no| walk{"Up the extends chain?"}
    walk -->|"an ancestor declares it"| nothing
    walk -->|"a base gdarch can't read"| nothing
    walk -->|"no ancestor declares it"| unresolved(["Unresolved"])
    targetKind -->|"a path"| isUid{"Starts with uid://?"}
    isUid -->|yes| uidTable{"In the uid table?"}
    uidTable -->|yes| isFile
    uidTable -->|"no, but a file on disk has it"| nothing
    uidTable -->|no| unresolved
    isUid -->|no| isRes{"Starts with res://?"}
    isRes -->|yes| fromRoot["Read it from the project root"]
    isRes -->|no| how{"Mechanism?"}
    how -->|load| fromRoot
    how -->|"preload or extends"| fromFolder["Read it from the script's folder"]
    fromRoot --> climbs{"Climbs above the root?"}
    fromFolder --> climbs
    climbs -->|yes| nothing
    climbs -->|no| isFile{"A project file?"}
    isFile -->|no| nothing
    isFile -->|yes| named
    named --> itself{"The script itself?"}
    itself -->|yes| nothing
    itself -->|no| dep(["Dependency"])
    class ref dFacts
    class dep,named dGraph
    class nothing,unresolved dNeutral
```

#### Names

Resolution first builds a class table from each `class_name` to the script
that declares it. Godot rejects two scripts with the same `class_name`. When a
project has one anyway, the first script in path order wins. Each of the others
gets a warning on stderr that names both paths.

A class name resolves through the class table first. Otherwise it resolves
through the autoload table, which maps each singleton autoload's name to its
file. A name found there makes an `autoload` dependency. Godot rejects a
`class_name` that hides an autoload, so the two tables never compete.

Any other name that names no project class, autoload, engine class, singleton
or global name goes up the `extends` chain. The walk goes through project
scripts, then through engine classes. A class with no `extends` inherits
`RefCounted`.

- In type position, an ancestor's inner class, enum or constant resolves the
  name.
- As a value, like `position` or `queue_free`, any member of an ancestor does.
- A name inside an inner class walks that class's chain first. Then it walks
  each enclosing class's chain, then the file's.
- The walk may meet a script that failed to parse. It may also meet a base
  gdarch can't follow, such as a listed extension class whose members it can't
  see. Then the name isn't counted, since that class may declare it.

#### Paths

- A `res://` path resolves from the project root.
- A relative path resolves the way Godot resolves it. `preload()` and
  `extends "..."` resolve it from the script's own folder, at compile time.
  `load()` resolves it from `res://`, at run time.
- A `..` that climbs above the project root resolves to nothing.
- A `uid://` path resolves through the uid table. The table holds each scene's
  and resource's own `uid`, and each `.uid` file whose file is a project file.
  The first in path order wins. A uid that two files share gets the same
  warning as a duplicate `class_name`.
- The uid of a file that isn't a project file, from its `.import` file or its
  `.uid` file, names a file on disk but makes no dependency. A texture's uid
  lives in `icon.png.import`, and a shader's in `water.gdshader.uid`.
- Godot ignores a `.uid` or `.import` file left behind when its file moves
  outside the editor, and so does gdarch.
- An `ext_resource` resolves by its `uid` when a table holds it, and by its
  `path` otherwise. So a file moved outside the editor keeps its dependencies.
- A `resource-ref` to anything but a `.tscn` or `.tres` makes no dependency.
- A target that isn't a project file resolves to nothing.

#### Engine and extension names

An engine class like `Node` is the common target that isn't a project file, and
it resolves to nothing. gdarch embeds Godot 4.7's class, builtin type, global
enum, singleton and virtual method names. It also embeds each class's parent
and members, and the global constants, global enum values and utility
functions. `just engine-names` regenerates them from a Godot binary.

A name that `extension_classes` in `gdarch.toml` lists resolves to nothing,
like an engine class. A GDExtension library registers these classes, and gdarch
can't read the compiled library.

### Unresolved reference

A reference is **unresolved** when:

- a name resolves to none of the above,
- a `load()` argument isn't a literal,
- a path names a file that isn't on disk, or a `uid://` that no file has,
- an `ExtResource` id has no entry,
- or a `connect()` call's signal sits on an object whose type gdarch can't
  infer. See [Signal receivers](#signal-receivers) for the objects it infers.

These aren't counted:

- A file on disk that isn't a project file, like `icon.png` or a file
  `exclude` removes, and a folder. It resolves to nothing.
- A reference in an external file.

A path into a `.gdignore` or dot folder counts, since Godot doesn't import
those files. So does a path into the script templates folder, which gdarch
never reads. A reference from your own code into `addons/` counts too. The text
formats print the count, and `json` lists each one in `unresolved`.

### Signal receivers

gdarch reads the type of the object a signal belongs to from the script:

- `self`, written or implied, and a bare member name, which it looks up on
  the `extends` chain of the class the code sits in, the file or an inner
  class;
- an autoload, and an engine singleton such as `Input`;
- a node lookup, `$Path`, `%Name` or `get_node()`, that finds a node in a
  scene;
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

### Signal flow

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

### Dropped dependencies

A dependency from a file to itself is dropped.

The scene factory drop removes a script's dependency on a scene whose root node
attaches that same script, so a script can make its own scene. An inherited
scene whose root sets no `script` runs its base scene's root script. The drop
follows the chain to it.

### Tangle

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

### Analyzed project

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

## Domain 4: rules {.domain .domain-rules}

### Rule

A rule is one architectural check with a stable kebab-case ID, such as
`dependency-cycle`. A rule receives the whole analyzed project and adds the
violations it finds. Rules don't filter anything themselves, and they never
read files.

### Built-in rule, source and strength

A built-in rule ships with gdarch and cites at least one **source**: a
published reference that backs it. gdarch won't build if a built-in has no
source.

| Source field | Meaning |
|---|---|
| title | Author and title of the reference |
| URL | Where to read it |
| quote | The sentence that states the practice |
| strength | `verified` when the source states the practice the rule checks. The spec also plans `loose`, for sources that only point in its direction. |

The one built-in today is `dependency-cycle`. It flags each tangle, and cites
Robert C. Martin's Acyclic Dependencies Principle and import-linter's acyclic
siblings contract.

```mermaid
classDiagram
    class rule["Rule"] {
        <<interface>>
        ID
        check(analyzed project) violations
    }
    class builtIn["Built-in rule"] {
        ID
        sources
        description
    }
    class cycle["dependency-cycle"]
    class source["Source"] {
        title
        URL
        quote
        strength
    }
    class strength["Strength"] {
        <<enumeration>>
        verified
        loose, planned
    }
    rule <|.. builtIn : is a
    builtIn <|-- cycle
    builtIn "*" --> "1..*" source : cites
    source --> strength
    cssClass "rule,builtIn,cycle,source,strength" dRules
```

Project rules, which users will write in their config, are the other kind of
rule the spec plans. They will cite no source.

### Level

A level says how much a rule's violations count: `off`, `warn` or `error`.
Only `error` fails a check. Each rule's `Meta` lists the presets it's in and
its level in each one. A rule outside the chosen preset is `off`.

### Config

`gdarch.toml` sits next to `project.godot`, or at the path `--config` gives.
With no file, gdarch runs the `recommended` preset. The file sets the
`preset`, gives rules a level or settings under `[rules]`, and lists
gitignore patterns under `exclude` and GDExtension class names under
`extension_classes`. A dump fills that list. Run it in the project folder once
the library is built and the project is imported:

```sh
godot --headless --dump-extension-api
jq -r '.classes[] | select(.api_type == "extension") | .name' extension_api.json
```

A `[presets.<name>]` table is a custom preset: rule entries like `[rules]`,
and an optional `extends` that names one other preset. Each rule setting resolves on its own, and a later step wins:
the rule's default, the `extends` chain from its root down, the chosen preset,
then `[rules]`. A list replaces the earlier list. A setting on a rule that
resolves to `off` gives a config warning. An excluded file isn't a project file.
An `exclude` entry that removes no file gives a config warning on stderr,
and the warning doesn't change the exit code. `gdarch init` writes a starter
file. `schema/config-v1.json` describes the file's keys.

## Domain 5: results {.domain .domain-results}

### Violation

One place where a rule's check fails.

| Field | Meaning |
|---|---|
| rule | The rule's ID |
| level | `warn` or `error` |
| path | The project file it's reported on |
| line, column | Where in that file, or none for a violation about a whole file or tangle |
| message | One sentence that states the problem |
| members | For a tangle, its member files, otherwise empty |
| related places | Other places the violation points to. For a tangle, every dependency between two of its members. |
| baseline keys | What a future baseline will match on. For a tangle, one key per pair of member files that depend on each other. |

A tangle violation is reported on its first member in path order that isn't
an external file. A tangle made only of external files isn't reported.

### Focus

The files and folders named on `gdarch check` are the focus. gdarch still
analyzes the whole project, but it reports a violation only when its path or
one of its related places is a focus file or lies in a focus folder. Only
reported violations count in the summary and the exit code. With no path,
with the project root or with its `project.godot`, the focus is the whole
project, even next to other paths. A focus path that
holds no project file, such as one `exclude` or `.gdignore` removes, gives a
warning on stderr: `x.gd is not a project file`.

### Outcome and summary

The outcome is everything a check found: the sorted violations and a summary.
gdarch sorts violations by path, line, column, rule and message, so output
never depends on the order the rules ran in.

| Summary count | Meaning |
|---|---|
| errors | Violations at `error` |
| warnings | Violations at `warn` |
| baselined | Violations the baseline hides, always 0 for now |
| files | Project files analyzed |
| gd, tscn, tres | Files of each kind, which add up to `files` |
| unparsed | Scripts, scenes and resources that failed to parse |
| unresolved | References gdarch couldn't resolve |

### Output

The default format, `regular`, prints a header line per violation, then the
related places indented below it, then a blank line and two summary lines:
what gdarch read and how long it took, then what it found. A last line names
the rules it reported, so the reader can open their pages with `gdarch rule`. A tangle can hold
many dependencies, so `regular` prints one shortest cycle through the
violation's file and counts the dependencies it leaves out. When two cycles
are equally short, the one that comes first in path order wins, so the choice
is stable across runs. `--format concise` prints only the first line of
each violation, so each violation is one line for `grep` or `wc -l`.

### Exit codes

| Code | Meaning |
|---|---|
| 0 | No violation at `error` |
| 1 | At least one violation at `error` |
| 2 | gdarch couldn't run the check |

A run moves through the stages in order, and each exit code is a final state:

```mermaid
stateDiagram-v2
    finding: Finding the root
    discovering: Discovering
    analyzing: Extracting and resolving
    checking: Running the rules
    reporting: Printing the outcome
    state errors <<choice>>
    [*] --> finding
    finding --> discovering: every path is in the same project
    finding --> exit2: a path is missing, in no project, or in another project
    discovering --> analyzing: every project file is read
    discovering --> exit2: a file or folder can't be read
    analyzing --> checking
    checking --> reporting
    reporting --> errors
    errors --> exit1: at least one violation at error
    errors --> exit0: none
    exit0: Exit 0
    exit1: Exit 1
    exit2: Exit 2, the error on stderr
    exit0 --> [*]
    exit1 --> [*]
    exit2 --> [*]
    class finding,discovering dProject
    class analyzing dGraph
    class checking dRules
    class reporting,exit0,exit1 dResults
    class exit2 dError
```

Extraction and resolution never fail. A script that doesn't parse gives
partial facts, and a reference that doesn't resolve gives no dependency.

### Errors

An error stops the check before any rule runs, and exits with code 2.

| Error | When |
|---|---|
| path | A command-line path doesn't exist, isn't inside any project, or lies in a different project than the first path |
| I/O | A project file or folder can't be read. The error names the file and gives the OS's reason. |
| config | `gdarch.toml` has an unknown key, a `res://` path, an unknown preset or rule, or a bad value. The error names the file, line and column. |

## A worked example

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
   the rest:

   ```text
   game/board.gd: error[dependency-cycle] 3 files depend on each other through 5 dependencies
       game/board.gd:3 -> game/card.gd (preload)
       game/card.gd:3 -> game/board.gd (load)
       ... 3 more dependencies between 1 more file, see --format full
   ```

   The exit code is 1. The `--format full` flag in the hint doesn't exist yet.

## Where it lives in the code

gdarch is written in Rust. Each stage is one module under `src/`. The types
that pass between stages live in `src/model.rs`, which depends on no other
module, and every stage depends only on it. The one exception is
`src/text.rs`, the parser for the text format that scenes, resources and
`project.godot` share, which both readers import. The other is
`src/engine.rs`, the embedded engine names, which `graph` and `rules` read.
`just arch` checks this.

| Stage or domain | Module | Main types |
|---|---|---|
| Entry point and exit codes | `src/main.rs`, `src/lib.rs` | `Outcome`, `Summary` |
| Root and discovery | `src/discover.rs` | `SourceFile` |
| Extraction | `src/script/` | `ScriptFacts`, `Declaration`, `Reference`, `Target`, `Mechanism` |
| `project.godot` | `src/project.rs` | `ProjectSettings`, `Autoload` |
| Scene extraction | `src/scene/` | `SceneFacts`, `ExtResource`, `SubResource`, `SceneNode`, `Connection`, `NodePathValue` |
| Resolution and tangles | `src/graph.rs` | `Dependency`, `Confidence`, `Project` |
| Engine names | `src/engine.rs`, `src/engine/*.txt` | |
| Rules | `src/rules/` | `Rule`, `Meta`, `Source`, `Strength` |
| Results | `src/model.rs` | `Violation`, `Related`, `Level` |
| Output | `src/output.rs` | |
| Config | `src/config.rs` | `Config`, `Preset`, `RuleEntry`, `RuleLevel` |
| Errors | `src/model.rs` | `Error`, `PathProblem`, `Warning` |

## Not built yet

The spec plans these, and this page will describe them once they exist:

- Project rules.
- Suppressions and per-rule exclusions.
- The baseline (#66).
