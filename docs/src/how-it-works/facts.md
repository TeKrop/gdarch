---
icon: lucide/file-code
tags:
  - Explanation
---

# :lucide-file-code: Script facts {.domain .domain-facts}

Extraction turns one script into its **script facts**: what the file declares,
and what it refers to. It reads the file's bytes and nothing else, with no
config and no other file. This means scripts can be extracted in any order, in
parallel, and the results could be cached later.

A script that fails to parse still yields whatever the parser recovered, plus
its first parse error. The error becomes a parse warning on stderr, and the
summary counts the file as unparsed. The exit code doesn't change.

```mermaid
classDiagram
    accDescr: Script facts hold a path, a parse error and comments. They declare many declarations, each with a kind, name, line, visibility and enclosing class, and write many references, each with a mechanism, a target, a line and an enclosing class. They also record other facts, such as node accesses, signal uses and resource paths. A mechanism is extends, class-ref, preload or load. A target is one of six forms, from a path as written to any other load() argument.
    direction LR
    class facts["Script facts"] {
        path
        parse error
        comments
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
    class other["Other script facts"] {
        node accesses
        signal uses
        signals by name
        members by name
        private accesses
        member types
        kept types
        existing value types
        relays
        resource paths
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
        an inner class of a path
        a name in type position
        a name used as a value
        a load() argument that names a constant
        any other load() argument
    }
    facts "1" --> "*" declaration : declares
    facts "1" --> "*" reference : writes
    facts "1" --> "1" other : records
    reference --> mechanism
    reference --> target
    cssClass "facts,declaration,reference,other,mechanism,target" dFacts
```

Extraction walks the parsed script once, from top to bottom. It keeps a stack
of the names each enclosing scope declares, so it can tell a project class
from a local name:

```mermaid
sequenceDiagram
    accDescr: Extraction sends the script's bytes to the GDScript parser and gets back a syntax tree. It records class_name and every member as declarations. Then it walks the tree in source order: on entering a file, class, function or lambda it pushes the names that scope declares, on a class name, extends, preload or load it records a reference when no enclosing scope declares the name, and on leaving a scope it pops its names.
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

## Declaration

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

## Reference

A place where the script uses another file, recorded exactly as the script
writes it. A reference isn't resolved. It doesn't know whether its target
exists. Resolution turns references into dependencies later.

| Field | Meaning |
|---|---|
| mechanism | How the script uses the target, see below |
| target | A path as written (`res://`, `uid://` or relative), an inner class of a script by path (`extends "x.gd".Inner`), a name in type position, a name used as a value, a `load()` or `preload()` argument that names a constant (`Library.ICON` or `ICON`), or any other `load()` argument. Scene facts add two more, below |
| line | Where the use appears |
| enclosing class | The inner class it sits in, written `Outer.Inner`, or none at file level. An inner class's own `extends` sits in that class |

| Mechanism | What the script writes |
|---|---|
| `extends` | `extends Board` or `extends "res://game/board.gd"`. At Godot 4.8 an `extends "uid://..."` is recorded but [resolution](graph/resolution.md#uid-paths) refuses it |
| `class-ref` | A name used as a type or a value that isn't called, as in `var pile: Pile`, `x is Pile`, `Pile.new()` or `position` |
| `preload` | `preload("...")` with a literal path or a constant |
| `load` | `load("...")`, with a literal path, a constant or any other argument |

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

## Other script facts

The rules and the graph read more than declarations and references. Each of
these lists is in file order.

| Fact | What it records | Read by |
|---|---|---|
| node accesses | Every `$Path`, `%Name`, `get_node()`, `get_node_or_null()`, `has_node()`, `get_parent()`, `find_child()`, `find_children()` and `get_tree().root`, with the object it's called on, the path as written, and what the script does with the result | [Node paths](graph/node-paths.md) and the node access rules |
| signal uses | Every `connect()`, `emit()` and `await` of a signal, with the object the signal belongs to as far as the script tells, and the handler of a connection | [Signal receivers and flows](graph/signals.md) |
| signals by name | A `connect()` or `emit_signal()` whose first argument is a string literal | `signal-by-name` |
| private accesses | A member with a leading `_` read on another object, as in `hud._label` | `private-member-access` |
| member types | What each member variable holds, from its type hint, a `Foo.new()` or `as Foo` value, a node lookup, an engine getter, a lambda or `Callable()` | Signal receivers and `member-by-name` |
| kept types | Where a type name gives a member variable, a parameter or a return value its type, written or inferred with `:=` | `port-only-use` |
| existing value types | Where a type name follows `is` or `as`, or types a local variable, and the value already exists, as in `storage as FileStorage` | `port-only-use` |
| members by name | A `call()`, `callv()`, `call_deferred()`, `set()` or `get()` whose first argument is a string literal, with what it's called on as far as the script tells | `member-by-name` |
| relays | Each function whose whole body emits one of the script's own signals | Signal flows |
| resource paths | Each string literal that is a whole `res://` or `uid://` path | `missing-resource-path` |
| comments | Each `#` and `##` comment with its line and column, and the lines that hold code | [Suppressions](../suppressions.md) |

## Scene facts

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

Their target is the `ext_resource` entry, with its `uid` and `path`. An
`ExtResource("...")` with an id that no `ext_resource` declares is still a
reference, which resolution counts as unresolved.

Resolution makes three more mechanisms that no file writes as such:
`autoload` for a name that names an autoload, `signal-connect` for a
connection, and `node-path` for a node lookup. [The dependency
graph](graph/index.md#dependency) lists all ten. A section with a syntax error
is skipped up to the next line that starts with `[`, and the file counts as
unparsed. So does a file that Godot refuses to load for one of two reasons:
an `ext_resource` entry lacks `path`, `type` or `id`, or a
`SubResource("...")` names an id that no `sub_resource` entry above it
declares. gdarch still reads its other entries and sections.
