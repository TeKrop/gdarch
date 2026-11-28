---
icon: lucide/compass
---

# :lucide-compass: Resolution {.domain .domain-graph}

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

## Names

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

## Paths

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

## Engine and extension names

An engine class like `Node` is the common target that isn't a project file, and
it resolves to nothing. gdarch embeds Godot 4.7's class, builtin type, global
enum, singleton and virtual method names. It also embeds each class's parent
and members, and the global constants, global enum values and utility
functions. `just engine-names` regenerates them from a Godot binary.

A name that `extension_classes` in `gdarch.toml` lists resolves to nothing,
like an engine class. A GDExtension library registers these classes, and gdarch
can't read the compiled library.

## Unresolved reference

A reference is **unresolved** when:

- a name resolves to none of the above,
- a `load()` argument isn't a literal,
- a path names a file that isn't on disk, or a `uid://` that no file has,
- an `ExtResource` id has no entry,
- or a `connect()` call's signal sits on an object whose type gdarch can't
  infer. See [Signal receivers](signals.md#signal-receivers) for the objects it infers.

These aren't counted:

- A file on disk that isn't a project file, like `icon.png` or a file
  `exclude` removes, and a folder. It resolves to nothing.
- A reference in an external file.

A path into a `.gdignore` or dot folder counts, since Godot doesn't import
those files. So does a path into the script templates folder, which gdarch
never reads. A reference from your own code into `addons/` counts too. The text
formats print the count, and `json` lists each one in `unresolved`.
