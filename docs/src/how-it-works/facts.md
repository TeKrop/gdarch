---
icon: lucide/file-code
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

An `ExtResource("...")` with an id that no `ext_resource` declares is still a
reference, which resolution counts as unresolved. A section with a syntax error
is skipped up to the next line that starts with `[`, and the file counts as
unparsed.
