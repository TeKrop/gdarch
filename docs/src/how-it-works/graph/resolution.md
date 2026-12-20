---
icon: lucide/compass
tags:
  - Explanation
---

# :lucide-compass: Resolution {.domain .domain-graph}

Resolution turns each reference into one of three results: a project file,
nothing, or an unresolved reference. A project file becomes a dependency
unless a [drop](index.md#dropped-dependencies) removes it. Nothing means
the target exists but isn't a project file, like an engine class or a
texture. Unresolved means gdarch can't find the target.

The route depends on the target. Each double-edged box has a chart of its
own below.

```mermaid
flowchart TD
    accDescr: A reference's target goes to one of four tables: names, paths, scene entries or constants. A constant holding a string goes to paths, and one without is unresolved, as is any other load() argument or an ExtResource id with no entry. A table finds a project file, finds the target exists elsewhere and gives nothing, or finds nothing and leaves it unresolved. A project file passes through the dropped dependencies to become a dependency.
    ref(["Reference"]) --> kind{"Target?"}
    kind -->|"a name"| names[["Names"]]
    kind -->|"a path"| paths[["Paths"]]
    kind -->|"an ext_resource entry"| entries[["Scene entries"]]
    kind -->|"a constant"| constants[["Constants"]]
    constants -->|"a string"| paths
    constants -->|"no string"| unresolved
    kind -->|"any other load() argument,<br>or an ExtResource id with no entry"| unresolved(["Unresolved"])
    names --> results{"Result?"}
    paths --> results
    entries --> results
    results -->|"found"| file(["A project file"])
    results -->|"exists elsewhere"| nothing(["Nothing"])
    results -->|"not found"| unresolved
    file --> drops[["Dropped dependencies"]]
    drops --> dep(["Dependency"])
    class ref dFacts
    class names,paths,entries,constants,results,file,drops,dep dGraph
    class nothing,unresolved dNeutral
```

## Names

Resolution first builds a class table from each `class_name` to the script
that declares it. Godot rejects two scripts with the same `class_name`. When a
project has one anyway, the first script in path order wins. Each of the others
gets a warning on stderr that names both paths.

```mermaid
flowchart TD
    accDescr: A name in the class table resolves to its script. A singleton autoload after extends resolves to its file when that is a .gd script and is unresolved otherwise, and elsewhere goes to its path under Paths. An engine or global name, or one in extension-classes, gives nothing. Otherwise gdarch walks up each extends chain, innermost class first: an ancestor that declares the name, or a base it can't read, gives nothing, and no declaring ancestor leaves it unresolved.
    name(["A name"]) --> classes{"In the class table?"}
    classes -->|yes| file(["Its script"])
    classes -->|no| autoload{"A singleton autoload?"}
    autoload -->|"yes, after extends"| isScript{"Its file a .gd script?"}
    isScript -->|yes| file
    isScript -->|no| unresolved
    autoload -->|"yes, elsewhere"| autoloadPath[["Its path, under Paths"]]
    autoload -->|no| engine{"An engine or global name,<br>or in extension-classes?"}
    engine -->|yes| nothing(["Nothing"])
    engine -->|no| walk{"Up each extends chain,<br>innermost class first"}
    walk -->|"an ancestor declares it"| nothing
    walk -->|"a base gdarch can't read"| nothing
    walk -->|"no ancestor declares it"| unresolved(["Unresolved"])
    class name dFacts
    class classes,autoload,isScript,autoloadPath,engine,walk,file dGraph
    class nothing,unresolved dNeutral
```

A class name resolves through the class table first. Otherwise it resolves
through the autoload table, which maps each singleton autoload's name to its
file. A name found there makes an `autoload` dependency, and its path
resolves from the project root like a `res://` path. Godot rejects a
`class_name` that hides an autoload, so the two tables never compete.

An `extends` can name a singleton autoload too, as in `extends Game`, and
then makes an `extends` dependency on its file. Godot accepts it only when
that file is a `.gd` script, and tests the file a `uid://` path resolves to.
An `extends` of a scene autoload is unresolved.

A dotted name such as `Outer.Inner` resolves by its first part, so
`extends Outer.Inner` depends on the file of `Outer`.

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

### Engine and extension names

An engine class like `Node` is the common target that isn't a project file, and
it resolves to nothing. gdarch embeds Godot 4.7's class, builtin type, global
enum, singleton and virtual method names. It also embeds each class's parent
and members, and the global constants, global enum values and utility
functions. `just engine-names <minor>` regenerates them from godot-cpp's published extension API.

A name that `extension-classes` in `gdarch.toml` lists resolves to nothing,
like an engine class. A GDExtension library registers these classes, and gdarch
can't read the compiled library.

## Paths

A `uid://` path goes through the uid table, [below](#uid-paths). A `user://`
path resolves to nothing, since Godot maps it to the user data folder, outside
the project. Any other path names a file by where it sits:

```mermaid
flowchart TD
    accDescr: A user:// path gives nothing. Any other path that isn't a uid:// path is read from the project root when it starts with res:// or comes from load or an autoload, and from the file's folder when it comes from preload, extends or a scene entry. A path that climbs above the root is unresolved. A path to a project file resolves to it, a path to another file or folder on disk gives nothing, and any other path is unresolved.
    path(["A path that isn't a uid://"]) --> isUser{"Starts with user://?"}
    isUser -->|yes| nothing(["Nothing"])
    isUser -->|no| isRes{"Starts with res://?"}
    isRes -->|yes| fromRoot["Read it from the project root"]
    isRes -->|no| how{"Mechanism?"}
    how -->|"load or autoload"| fromRoot
    how -->|"preload, extends<br>or a scene entry"| fromFolder["Read it from the file's folder"]
    fromRoot --> climbs{"Climbs above the root?"}
    fromFolder --> climbs
    climbs -->|yes| unresolved(["Unresolved"])
    climbs -->|no| isFile{"A project file?"}
    isFile -->|yes| file(["Its project file"])
    isFile -->|no| onDisk{"A file or folder on disk?"}
    onDisk -->|yes| nothing
    onDisk -->|no| unresolved
    class path dFacts
    class isUser,isRes,fromRoot,how,fromFolder,climbs,isFile,onDisk,file dGraph
    class nothing,unresolved dNeutral
```

- A `user://` path, literal or in a constant, resolves to nothing. It names
  a save or settings file in the user data folder, which is no project file.
- A `res://` path resolves from the project root.
- A relative path resolves the way Godot resolves it. `preload()` and
  `extends "..."` resolve it from the script's own folder, at compile time.
  `load()` resolves it from `res://`, at run time.
- A `..` that climbs above the project root names no file, so the
  reference is unresolved.
- A path to a file on disk that isn't a project file, like `icon.png` or a
  file `exclude` removes, or to a folder, resolves to nothing.

### uid paths

```mermaid
flowchart TD
    accDescr: A uid:// path in the uid table resolves to its project file. A uid of another file on disk gives nothing, and any other uid is unresolved.
    path(["A uid:// path"]) --> uids{"In the uid table?"}
    uids -->|yes| file(["Its project file"])
    uids -->|no| assetUid{"A uid of another file on disk?"}
    assetUid -->|yes| nothing(["Nothing"])
    assetUid -->|no| unresolved(["Unresolved"])
    class path dFacts
    class uids,assetUid,file dGraph
    class nothing,unresolved dNeutral
```

- A `uid://` path resolves through the uid table. The table holds each scene's
  and resource's own `uid`, and each `.uid` file whose file is a project file.
  The first in path order wins. A uid that two files share gets the same
  warning as a duplicate `class_name`.
- At Godot 4.8, an `extends "uid://..."` isn't resolved, since the engine
  refuses it. The script has no dependency on the base, and its chain of parents
  ends there, so a name it uses isn't reported as unresolved. At 4.7 the uid resolves like any other.
- The uid of a file that isn't a project file, from its `.import` file or its
  `.uid` file, names a file on disk but makes no dependency. A texture's uid
  lives in `icon.png.import`, and a shader's in `water.gdshader.uid`.
- Godot ignores a `.uid` or `.import` file left behind when its file moves
  outside the editor, and so does gdarch.

## Constants

A `load()` or `preload()` whose argument names a constant follows it to its
string, then resolves that string as a path:

```gdscript
# library.gd
class_name Library
const ICON_ADD = "uid://ca5yfytbff5wr"

# editor.gd
add_button.icon = load(Library.ICON_ADD)
```

- `Library.ICON_ADD` looks in the project class or singleton autoload
  `Library`. A bare `ICON_ADD` looks in the class the call sits in, then each
  class around it. A parameter or local of the same name hides it.
- Each look walks up the `extends` chain and stops at the first class that
  declares the name.
- When that declaration is a `const` that one string literal sets, its string
  resolves like the same literal at the call. A relative `preload()` path
  starts at the calling script's folder, as Godot's `reduce_preload` does.
- Anything else stays unresolved: a `var`, a `const` built from an
  expression, a name no class declares, an engine constant, or another
  argument such as `Library.A if c else Library.B`.
- When the walk meets a script that failed to parse, at the declaring class
  or before it, the call resolves to nothing, as for names: no dependency
  and no unresolved entry, since that class may declare the name.

## Scene entries

An `attaches`, `instances` or `resource-ref` reference points at one of the
scene's `ext_resource` entries, which holds a `uid` and a `path`.

```mermaid
flowchart TD
    accDescr: An ext_resource entry whose uid is in the uid table resolves to its project file. A uid of another file on disk gives nothing. Otherwise the entry's path is resolved under Paths.
    entry(["An ext_resource entry"]) --> uids{"Its uid in the uid table?"}
    uids -->|yes| file(["Its project file"])
    uids -->|no| assetUid{"A uid of another file on disk?"}
    assetUid -->|yes| nothing(["Nothing"])
    assetUid -->|no| byPath[["Its path, under Paths"]]
    class entry dFacts
    class uids,assetUid,byPath,file dGraph
    class nothing dNeutral
```

A known uid wins over the path, as it does in Godot, so a file moved outside
the editor keeps its dependencies. The path resolves from the scene's folder.
A `resource-ref` to anything but a `.tscn` or `.tres` makes no dependency.

## Unresolved reference

A reference is **unresolved** when:

- a name resolves to none of the above,
- a `load()` argument is neither a literal nor a constant that one string
  literal sets,
- a path names a file that isn't on disk, or a `uid://` that no file has,
- a path climbs above the project root,
- an `ExtResource` id has no entry,
- or a `connect()` call's signal sits on an object whose type gdarch can't
  infer. See [Signal receivers](signals.md#signal-receivers) for the objects it infers.

A reference in an external file isn't counted. A path into a `.gdignore` or
dot folder counts, since Godot doesn't import those files. So does a path into
the script templates folder, which gdarch never reads. A reference from your
own code into `addons/` counts too. The text formats print the count, and
`json` lists each one in `unresolved`.

A node lookup isn't a reference, so [Node paths](node-paths.md) covers what
happens when one finds no node.
