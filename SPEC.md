# gdarch v0.1 spec

gdarch is a Rust CLI that statically lints Godot 4.7 and 4.8 projects (GDScript, `.tscn`, `.tres`, `project.godot`) against built-in architecture rules. Each rule cites published sources, and rules are grouped into presets. Users add their own project rules in `gdarch.toml`.

This file collects every decision from the map [Chart the way to a gdarch v0.1 spec](https://github.com/TeKrop/gdarch/issues/1) and its tickets, with all later amendments applied. Where two tickets disagree, the later one wins, and [Reading notes](#reading-notes) lists each place where this spec had to pick a reading. Terms follow [GLOSSARY.md](GLOSSARY.md).

Analysis is static and deterministic. gdarch runs no LLM and never runs the game, and the same input always gives the same output.

## Contents

1. [Scope](#1-scope)
2. [The project and its files](#2-the-project-and-its-files)
3. [Extraction](#3-extraction)
4. [The dependency graph](#4-the-dependency-graph)
5. [Built-in rules](#5-built-in-rules)
6. [Project rules](#6-project-rules)
7. [Configuration](#7-configuration)
8. [Suppressions and exclusions](#8-suppressions-and-exclusions)
9. [The baseline](#9-the-baseline)
10. [Output formats and exit codes](#10-output-formats-and-exit-codes)
11. [Command-line interface](#11-command-line-interface)
12. [Code architecture](#12-code-architecture)
13. [Toolchain, lints and dev tools](#13-toolchain-lints-and-dev-tools)
14. [Tests](#14-tests)
15. [Documentation site](#15-documentation-site)
16. [CI, versioning and release](#16-ci-versioning-and-release)
17. [Build order](#17-build-order)
18. [The editor plugin](#18-the-editor-plugin)
19. [Reading notes](#reading-notes)
20. [Decision index](#decision-index)

## 1. Scope

In v0.1:

- Godot 4.7 and 4.8, GDScript only. This is the one place SPEC lists the supported versions. Cite every supported tag with its own lines, and link to the newest supported version that has a stable release.
- A CLI with four commands: `check`, `baseline`, `init`, `rule`.
- 29 built-in rules in two presets, plus `[[forbid]]`, `[[require]]` and `[[companion]]` project rules.
- Inline suppressions, per-rule exclusions and a baseline.
- Five output formats: `concise`, `regular`, `full`, `json`, `github`.
- A Zensical site on GitHub Pages, binaries for six targets, and a crates.io package from 0.1.0.

Out of v0.1:

- C# projects, and Godot versions below 4.7.
- An LSP server.
- The editor plugin, which came after v0.1 (section 18). v1.0 needs it (16.2).
- Integration with gdsuite. gdarch is standalone with its own `gdarch.toml`.
- Style and naming rules, which gdlint covers.
- Complexity metrics that measure code inside a file (cognitive and cyclomatic complexity, function and file length). Interface width is a coupling rule (`public-interface`), not a complexity metric, because it counts what other files can depend on. File length is no rule of its own either, but it can be a condition of a coupling rule, as in `overloaded-script`.
- Repo-structure checks other than companion files (6.8), such as lists that must match across `.md` and `.txt` files. Project rules don't read files outside the project either, such as files the top-level `exclude` removes or text types other than `.gd`, `.tscn` and `.tres` (6.4).
- Performance rules, such as `get_node()` inside `_process()`.
- Signal chain length and signal loops, which have no published source.
- Checks that only guard export correctness, such as requiring the `[editable]` tag, or snake_case file and folder names. `missing-resource-path` already flags a `res://` path whose case differs from the file ([issue 184](https://github.com/TeKrop/gdarch/issues/184)).
- A fact cache (planned for after v0.1, see [12.6](#126-speed-determinism-and-cache-readiness)).
- An HTML architecture report (after v0.1, its own map, [issue 30](https://github.com/TeKrop/gdarch/issues/30)).
- A `--verbose` flag, `--format json` on `rule`, filtering for `baseline`, and listing project rules in `rule`.
- Versioned docs, rule redirects, a changelog page and a playground on the site.
- macOS in CI, where only the editor plugin's tests run now (16.1), musl targets, SHA-pinned actions, a tag ruleset on `v*`, and Dependabot for the dev tool table.

## 2. The project and its files

### 2.1 The project root

The project root is the folder holding `project.godot`. gdarch finds it by searching upward from each `PATH` given on the command line (default `.`). Every path gdarch prints or reads from config is relative to that folder, uses `/` separators and has no `res://` prefix.

### 2.2 Discovery

- gdarch walks the project root single-threaded. It skips any file or folder whose name starts with `.`, folders that contain a `.gdignore` file, nested Godot projects (a subfolder with its own `project.godot`), the script templates folder and the project data folder.
- The project data folder is `.godot/`, which the dot rule skips. When `project.godot` sets `application/config/use_hidden_project_data_directory=false`, it is `godot/` at the project root, and gdarch skips that folder too. A `godot/` folder below the root is walked. Godot's `EditorFileSystem::_should_skip_directory` skips the same folder (`editor/file_system/editor_file_system.cpp`, 4.7-stable, lines 3477-3480; 4.8-stable, lines 3476-3479), named by `ProjectSettings` (`core/config/project_settings.cpp`, 4.7-stable, lines 885-886; 4.8-stable, lines 901-902).
- The script templates folder is the one the `editor/script/templates_search_path` setting of `project.godot` names, `res://script_templates` when the setting is absent. The name and default come from Godot's `doc/classes/ProjectSettings.xml` at `4.7-stable`, line 1206 (checked 2026-11-22), and at `4.8-stable`, line 1213 (checked 2026-12-12). A setting that names a missing folder, `res://` itself or a path outside `res://` skips nothing and is not an error.
- Godot's editor scan does not skip the script templates folder: `EditorFileSystem::_should_skip_directory` checks only for the project data folder, nested projects and `.gdignore`. gdarch skips it anyway. Templates hold placeholders such as `extends _BASE_` that never resolve, and a template with a `class_name` or a `preload` would add fake vertices and dependencies. Godot's own guide says the same and tells users to add a `.gdignore` there. **Source:** Godot docs, "Creating script templates" (checked 2026-11-22): "This may lead to an issue of a script parser treating those templates as actual scripts within a project. To avoid this, make sure to ignore the directory containing them by creating an empty .gdignore file."
- Godot's editor scan skips every folder whose name starts with `.`, on every OS (`editor/file_system/editor_file_system.cpp`, 4.7-stable, lines 1178-1180; 4.8-stable, lines 1175-1177). For a file it asks the OS whether the file is hidden. On Linux, `DirAccessUnix::is_hidden` treats a leading `.` as hidden. On macOS, `DirAccessMacOS::is_hidden` reads the Finder hidden flag (`NSURLIsHiddenKey`) and falls back to the leading `.` only when that read fails (`platform/macos/dir_access_macos.mm`, 4.7-stable and 4.8-stable, lines 83-91). On Windows, Godot skips only a file with the hidden attribute (`drivers/windows/dir_access_windows.cpp`, 4.7-stable, line 111; 4.8-stable, line 118), so it scans a file like `.tool.gd`. gdarch skips dot names on every OS, so one project gives the same output everywhere.
- A `.gdignore` file's contents are ignored, as Godot does. Discovery checks only that the file exists and never reads it as a pattern file.
- The top-level `exclude` list in `gdarch.toml` (gitignore patterns) removes more files, on top of `.gdignore`. It never removes a `.uid` or `.import` file, which still gives the uid of a file on disk.
- Each discovered file is read once.

### 2.3 Project files and external files

- A **project file** is a `.gd`, `.tscn` or `.tres` file that discovery keeps. It is one vertex of the dependency graph, identified by its project-relative path after uid resolution. An inner class belongs to its file.
- An **external file** is a project file under `addons/`. Rules may count dependencies into it but never flag anything inside it. The engine drops violations whose `path` is an external file after all rules run, and drops unresolved items in an external file before it counts them. A reference from a non-external file into `addons/` still counts.
- `project.godot` is not a vertex. It provides the autoload table, `[global_group]` and the main scene path.
- A `.uid` file is not a vertex. Since Godot 4.4, `player.gd.uid` holds the uid of `player.gd`. Discovery reads its bytes, and the `scene` module parses it for the uid table.
- An `.import` file is not a vertex either. `icon.png.import` holds the uid of `icon.png` as `uid=` in its `[remap]` section, where the editor writes it on every import (`editor/file_system/editor_file_system.cpp`, 4.7-stable, lines 2683-2717; 4.8-stable, lines 2688-2722). Discovery reads its bytes, and the `scene` module parses it for the uid table. For `unused-file`, the `scene` module also keeps every complete `res://` or `uid://` string of an `.import` file, such as a model's external material in `[params]` `_subresources`, but not the paths of an option that the same dictionary turns off with `<option>/enabled = false`. Godot loads an external material only while `use_external/enabled` is true (`editor/import/3d/resource_importer_scene.cpp`, 4.7-stable, line 1650; 4.8-stable, lines 1638-1643 and 1687). gdarch never reads `.godot/uid_cache.bin`, which is editor state in a folder discovery skips.
- Other files (`.png`, `.glb` and so on) are not vertices. A path to one still counts as existing for `missing-resource-path`.
- A **test file** is a project file that the top-level `test-files` matches (7.2). It stays a vertex, and only the rules listed in 7.2 treat it differently. gdarch detects no test on its own: a base class such as `GutTest` or `GdUnitTestSuite` would miss the helpers, which extend neither.
- Users can also drop test folders from the project with the top-level `exclude`. No rule then reads them, a `[[forbid]]` or `[[require]]` rule included, and a `[[companion]]` `glob` doesn't take them as sources (6.4).

### 2.4 The target Godot version

Each `check` and `baseline` run checks the project as one target Godot version. gdarch resolves it once per run, after it finds the root and loads the config, and before discovery. It takes the first of these that gives a version:

1. `gdarch check --godot-version <X.Y>`.
2. The first entry of `config/features` under `[application]` in `project.godot` that matches `<digits>.<digits>`. The editor writes its own `major.minor` there, among feature tags such as `"Forward Plus"`, on every save (`core/config/project_settings.cpp`, 4.7-stable, lines 1222-1248; 4.8-stable, lines 1238-1264). gdarch skips the tags, and an entry such as `4.7.2` doesn't match.
3. The newest supported Godot version.

- A missing key, or an array with no `X.Y` entry, gives the newest version with no message. A `project.godot` that doesn't parse stays silent, and gdarch reads the entries that parse.
- A `config_version` below 5 is a Godot 3 project, and the run exits 2, with or without the flag. Godot 3 writes `config_version=4` (`core/project_settings.h`, 3.6-stable, line 150), and Godot 4.0 and later write 5 (`core/config/project_settings.h`, 4.7-stable, line 161; 4.8-stable, line 164). A missing `config_version` isn't Godot 3.
- Versions compare as numbers, so `4.10` is newer than `4.7`.
- A declared version older than the oldest supported one gives the config warning `project.godot targets Godot 4.6; gdarch supports 4.7 and later, so it checks as 4.7`, and the run checks as the oldest supported version.
- A declared version newer than the newest gives the config warning `project.godot targets Godot 4.9; this gdarch knows up to 4.8, so it checks as 4.8. A newer gdarch may support it`, and the run checks as the newest.
- Both warnings name the declared version and the supported versions of the binary. With `--godot-version` neither prints. `baseline` refuses the flag (11).
- `gdarch.toml` has no key for the version, and `gdarch init` writes none.

## 3. Extraction

Extraction turns one file into owned facts. It is a pure function of the file's path, its bytes, and the gdarch and parser versions. It reads no config and no other file. Config only decides which files get extracted, and it drives the rules later. rayon runs extraction in parallel (`files.par_iter().map(extract).collect()`), which keeps the input order.

Facts:

- are owned types with project-relative paths, and hold no parser types or arenas;
- keep every reference to another file as the file writes it: a `preload` path, an `ext_resource` `uid` with its `path`, a `class_name` use;
- are never resolved across files. Only `graph` resolves.

### 3.1 Scripts (`script` module)

The parser is **gdsyntax**, pinned to an exact version. The `script` module is the only code that names gdsyntax. It produces `ScriptFacts`:

- declarations: `class_name`, inner classes, functions (`func`, `static func`), variables (`var`, `@export var`, `static var`), constants, enums, signals, each with line and whether it is public (no leading `_`);
- references with file and line: the `extends` target, by path or class name (a reference, never a declaration), type hints, `is`, `as`, `.new()`, static calls, constant uses, `preload`, `load`, `ResourceLoader.load` and `ResourceLoader.load_threaded_request` arguments, autoload-looking names, string literals that are complete `res://` or `uid://` paths;
- node accesses: every `$Path`, `%Name`, `get_node()`, `get_node_or_null()`, `has_node()`, `get_parent()`, `find_child()`, `find_children()`, `get_tree().root` and `/root/` path, with the receiver expression, the path as written, how the script uses the node it returns, and the call that ends a member chain read on it (`get_tree().root.add_child(popup)`);
- signal connections and emits: `connect()` and `emit()` calls, `emit_signal()`, `connect` with a string first argument, and handler bodies that consist of one `emit`, each with what its receiver is as far as the script tells (4.2);
- member variable types: what each class member variable holds, from its type hint, a `Foo.new()` or `as Foo` value, a node lookup, an engine getter, a lambda or `Callable()`. A typed collection keeps the type of its elements;
- kept types: the span of each name that gives a member variable, a parameter or a return value its type, written or inferred with `:=`, which `port-only-use` reads. A dotted type gives none;
- existing value types: the span of each type name in `x is Foo`, in `x as Foo` when `x` creates or loads nothing, and in a local `var y: Foo = x` when `x` is a node lookup or a variable with a written type, whose span it holds too. `port-only-use` reads them;
- private member accesses `x._name` with the receiver;
- members named by a string: `call()`, `callv()`, `call_deferred()`, `set()` and `get()` with a string or `StringName` literal first, with what the receiver is when the script tells: the own object, a typed local or parameter, a node lookup, an engine getter, or a member variable of the class whose declaration says what it holds. A member chain, an element `x[i]`, or a name the class doesn't declare, is kept as written for the graph to resolve. Each also records whether the receiver is a variable declared with no type;
- comment and `##` doc-comment spans, and the lines that hold code, which suppressions and `overloaded-script` read;
- calls, for the `call` matcher: each call expression with its callee, its receiver chain as written (each segment with whether the code calls it, a leading `self.` dropped) and its span (see [6.1](#61-matching));
- class names, for the `class` matcher: each class name written in code with its span, apart from the name a declaration creates;
- writes, for the `write` matcher: each write of a field with the written chain, without indexes, parentheses or a leading `self.`, and its span (see [6.1](#61-matching) and [6.3](#63-violations)). The `func`, `var` and `load` matchers read the declarations and references above and need no fact of their own;
- parse errors, which turn into parse warnings.

Name resolution has two halves. `script` resolves per-file scopes (locals, parameters, members, inner classes) and filters shadowed names. Names it can't resolve become open references with a line. `graph` resolves those across the project.

A file that fails to parse still yields what gdsyntax recovered, plus a parse warning. Extraction keeps going on the other files.

The parser stays swappable. Switching to a gdsyntax fork is a `Cargo.toml` change. Switching to tree-sitter-gdscript means a second adapter producing the same `ScriptFacts`, which the rules' `.gd` tests check. There is no `Parser` trait until a second parser runs.

### 3.2 Scenes and resources (`scene` module)

`.tscn` and `.tres` share one text format (`ResourceLoaderText`). gdarch parses it properly, not line by line. `SceneFacts` holds:

- `ext_resource` entries with `uid`, `path`, `type` and span, which the `load` matcher reads (6.1), and `sub_resource` entries;
- the node tree from `[node name= parent= type=]` headers, root first, with `instance=ExtResource(...)`, `groups=[...]` and `unique_name_in_owner = true`. The `class` matcher reads the `type` of these headers (6.1);
- `script = ExtResource(...)`, and `SubResource(...)` for built-in scripts stored in `script/source`;
- `[connection signal= from= to= method=]` entries with `flags`, `binds` and `unbinds`;
- `[editable path=]` entries;
- `ExtResource(...)` property values that reference `.tscn` or `.tres` files, and exported `NodePath` values;
- complete `res://` or `uid://` string values in properties, which `missing-resource-path` reads and which make no dependency;
- the key and span of every property line in `[node]`, `[sub_resource]` and `[resource]` sections, which the `scene_property` matcher reads (6.1);
- whether the root node is an instance of another scene (an inherited scene).

The `format=` number doesn't identify the engine version, since most 4.7 files still write `format=3`. Godot writes `format=4` only for a file that holds a byte array over 64 bytes or a `PackedVector4Array` (`scene/resources/resource_format_text.h`, 4.7-stable and 4.8-stable, lines 46-48). A node may carry `unique_id`, `parent_id_path` and `owner_uid_path` keys, and a connection `from_uid_path` and `to_uid_path` keys (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 2031-2047 and 2116-2126; 4.8-stable, lines 1975-1991 and 2060-2070). gdarch reads none of them. Godot writes no `load_steps`.

### 3.3 `project.godot` (`project` module)

The `project` module reads `[autoload]` (`Name="*res://x.gd"`, where `*` means global singleton), `[global_group]`, `application/run/main_scene`, `editor/script/templates_search_path` and `application/config/use_hidden_project_data_directory`. For `unused-file` it also keeps every complete `res://` or `uid://` string of any setting, and adds `res://default_bus_layout.tres` when no `audio/buses/default_bus_layout` is set. Godot loads that file then, if it exists (`core/config/project_settings.cpp`, 4.7-stable, line 1753; 4.8-stable, line 1801; `servers/audio/audio_server.cpp`, 4.7-stable, lines 1642-1650; 4.8-stable, lines 1471-1479).

## 4. The dependency graph

The `graph` module builds the class table, the uid-to-path table and the autoload table from the full fact set, then resolves every open reference. It looks up `uid` before `path`. The uid table holds each scene's and resource's header `uid` and each `.uid` file whose file is a project file, the first in path order winning. A second table holds the uids of files on disk that are not project files: those of `.import` files, such as a texture's, and of `.uid` files next to other files, such as a shader's. Such a uid makes no dependency, but it names a file that exists. Godot reads `a.gd.uid` only while `a.gd` exists, so a `.uid` or `.import` file left behind by a move outside the editor names nothing.

Godot rejects two scripts that declare the same `class_name`. gdarch resolves the name to the first of them in path order and warns with both paths. Two files with the same uid get the same warning.

### 4.1 Dependencies

A **dependency** is one occurrence, with file, line, mechanism and confidence. Every occurrence is kept.

| Mechanism | From → to | Confidence |
|---|---|---|
| `extends` | script → parent script, by path, `class_name` or singleton autoload whose file is a `.gd` script | certain |
| `class-ref` | script → script whose `class_name` appears in a type hint or as a name that isn't called: `is`, `as`, `.new()`, a static call, a constant, or a value such as `foo(Board)` or `var t = Board`, after filtering shadowed names | certain |
| `preload` / `load` | script → file at a literal path or `uid://`, or at the string of a constant (4.4), from `preload()`, `load()`, `ResourceLoader.load()` or `ResourceLoader.load_threaded_request()` | certain |
| `autoload` | script → the autoload's file | certain |
| `attaches` | scene or resource → script in `script = ExtResource(...)` | certain |
| `instances` | scene → sub-scene from `instance=`, or from `instance_placeholder=` by path | certain |
| `resource-ref` | scene or resource → `.tscn` or `.tres` in a property value | certain |
| `signal-connect` | connecting place → declaring file, and connecting place → handler file | certain in `.tscn`, inferred in code |
| `node-path` | script → file at the resolved node | inferred |

These make no dependency: a `load` whose argument is neither a literal nor a constant, `get_tree().change_scene_to_file()`, `add_child()`, group calls, method calls on untyped values, non-vertex files, and engine classes and singletons. A scene change makes none because a menu and the level it opens would form a false cycle.

A relative path resolves the way Godot resolves it. `load()` resolves it against `res://` at run time (`ResourceLoader::_validate_local_path`). `preload()` and `extends "..."` resolve it against the script's own folder at compile time (`GDScriptAnalyzer::reduce_preload` and `resolve_class_inheritance`). A `..` that climbs above the project root is unresolved.

An `extends` path may be a `uid://` path at Godot 4.7: `resolve_class_inheritance` hands any `extends_path` to `get_depended_parser_for` (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 437-444). At 4.8 it may not: `resolve_class_inheritance` rejects a path without the `gd` extension as "not a GDScript" and refuses to compile the script (`modules/gdscript/gdscript_analyzer.cpp`, 4.8-stable, lines 443-446). At 4.8 such an `extends` makes no dependency and ends the class chain, so `script-inheritance-depth` and inherited member lookup stop there. At 4.7 it resolves like any path.

A dependency from a file to itself is dropped. The **scene factory drop**: a script's dependency on a scene whose root attaches that same script is dropped too, so the scene factory idiom makes no cycle. An inherited scene whose root sets no `script` runs its base scene's root script, up the chain, and the drop follows it.

Counting rules count distinct pairs of project files.

### 4.2 Signal flows

Godot recommends "call down, signal up". A declarer-to-handler edge would turn `level.gd` connecting `$Player.died` into a cycle, so a connection makes dependencies only from the connecting place. The declarer-to-handler direction is a separate **signal flow**. Signal rules read signal flows, and cycle and fan rules never do.

A connection's receiver is inferred from the script. A bare name is a local or parameter of the function or lambdas around it, declared before it, else a member of the object of the class it sits in, the file or an inner class, looked up along that class's `extends` chain. A parent script's node lookups run on the node too. A name no project script on the chain declares is an autoload, then an engine singleton. A local or parameter holds what its type hint names (`var x: Foo`, `func f(x: Foo)`, `for x: Foo in`), else what its value gives: `Foo.new()`, `y as Foo`, a node lookup, an engine getter, or, for an untyped local, the object its value names. A loop variable over a variable typed `Array[Foo]`, bare or through `self`, holds a `Foo`. A member chain `a.b.c` resolves one member at a time through each member's declared type. A type that names a project `class_name` resolves to its script, and any other type to the engine. `get_tree()`, `get_viewport()` and `get_window()`, on any object, return the engine's object, and every member read on it is the engine's too. An engine receiver resolves with no dependency. An untyped parameter, an index, any other call and a member of an engine-typed object stay unresolved.

### 4.3 Node accesses

Every `$`, `get_node()` and `%Name` lookup is recorded as a node access for the node-access rules. It also makes a `node-path` dependency when the target resolves to a file. An unresolved node path is not counted as unresolved.

gdarch resolves lookups against each scene's **composed tree**, the tree Godot builds at run time. It holds the nodes the scene writes. An inherited scene's composed tree adds its base's composed tree under the root, and an instance of a project scene gets that scene's composed tree. A node the scene writes at a path the base or subscene already holds overrides that node. An imported model, such as a `.glb`, stays a leaf. A scene that instances itself, directly or through others, stays a leaf where it repeats, since Godot rejects it.

Each project script that runs on a node of the composed tree resolves its lookups from that node. So a subscene's scripts resolve in every scene that instances it, and a `..` can climb out of the subscene into the instancing scene. A walk above the composed root resolves to nothing, since the scene can be instanced anywhere. An absolute path resolves to nothing too. A second instance of the same subscene under the same parent doesn't resolve its scripts again.

The target's file is the script the outermost scene that writes the node attaches, else the scene it instances. When the target is the lookup's own node or one above it, the file is the script that runs on the target, so a subscene's root reads the same from inside an instance as in the subscene's own file.

A `%Name` segment finds a node marked `unique_name_in_owner` of the same owner. It can sit anywhere in a path, as in `$Player/%Gun` or `%Player/%Gun`, and gdarch looks it up from the node the walk has reached so far. A scene owns every node it writes, and its base's nodes. An instance root owns its subscene's nodes. The lookup searches the nodes the reached node owns, then the nodes its owner owns, as Godot does. So the script on an instance root sees its subscene's unique nodes and the instancing scene's, and a script below it sees only the subscene's. A `..` after a `%Name` segment climbs from where the unique node sits.

A dependency counts if any scene that runs the script resolves it, and counts once however many scenes resolve it.

### 4.4 Engine names and unresolved items

gdarch embeds the class, singleton and virtual method names in the binary, along with each class's parent and members and the global names, all from the `extension_api.json` of each supported version.

A name resolves the way GDScript resolves it at compile time: to a local, a value of the enum it sits in, an own or inherited member, an enclosing class's member, a project class, an autoload, an engine class or singleton, a class `extension-classes` lists (7.2), a global constant or enum value, or a utility function. Inherited members come from the `extends` chain through project scripts, then through engine classes. A listed extension class makes no dependency, and as a base it stops the walk, since gdarch can't see its members. A dependency is **unresolved** when its target name resolves to none of these, when a `load` path is neither a literal nor a constant that one string literal sets, or when a path names a missing file. A `user://` path resolves to nothing: `ProjectSettings::globalize_path` maps it to the user data folder, outside the project (`core/config/project_settings.cpp`, 4.7-stable, lines 278-283; 4.8-stable, lines 282-287). A signal flow is unresolved when gdarch can't infer the receiver type of a `connect()` call. Unresolved items stay in the output and are counted in the summary, except those in an external file (2.3).

### 4.5 Tangles

A **tangle** is a set of two or more project files, or of two or more folder groups, in which every member reaches every other through dependencies. gdarch finds tangles with Tarjan's algorithm. The cycle rules use exactly the dependencies of 4.1: all nine mechanisms, `signal-connect` at the connecting place, the scene factory drop, no self-dependencies, no signal flows. `dependency-cycle` leaves out the `class-ref` ones.

## 5. Built-in rules

### 5.1 Model

- Every rule has a stable kebab-case ID and a level: `off`, `warn` or `error`. Only `error` fails a check.
- IDs are flat. Each rule's family (coupling, boundaries, node access, signals) is metadata.
- Every built-in applies to every supported Godot version. Rules, presets, `forbid` rules and rule pages stay the same at every version; only the engine names a rule resolves against change.
- Every built-in cites at least one **source**: a published reference with a title, a URL (Godot docs pinned to `/en/4.8/`, the newest supported version with a stable release), a quoted sentence, a **strength** (`verified` or `loose`) and an optional note such as "no number". teklondike, broquel, agent skills and blog posts like dredyson.com are not sources.
- `recommended` holds rules with a verified source and few false positives, all at `error`. `strict` is `recommended` plus the rules with loose sources, thresholds nobody published, or too many false positives on real projects for an `error`, which it adds at `warn`. There is no "all" preset.
- One exception: `root-node-access` sits in `recommended` with loose sources only. A lookup from the root names nodes of every scene above it, and it rarely misfires, but no published source found so far says so outright. Godot's best practices pages (checked 2026-11-29) cover `/root` only for autoloads.
- Another exception: `class-ref-cycle` sits in `strict` at `warn` with verified sources. Godot compiles a cycle of `class-ref` dependencies (see the rule's page), so it is coupling, not a defect. `dependency-cycle` ignores `class-ref` dependencies and stays in `recommended`.
- Rules that do nothing without user data (`layer-dependency`, `port-only-use`, `protected-use`, `forbidden-use`) sit in `recommended` and pass when nothing is declared.
- Every rule has an `exclude` setting (see [8.2](#82-per-rule-exclude)) and a `level`.

### 5.2 The 29 rules

`recommended` has 13 rules at `error`. `strict` adds 16 at `warn`, `allowed-autoloads`, `unused-file`, `member-by-name` and `root-attach` among them.

| ID | Family | Settings and defaults | Preset |
|---|---|---|---|
| `dependency-cycle` | coupling | `exempt = []` | recommended |
| `folder-cycle` | coupling | none | recommended |
| `layer-dependency` | boundaries | `layers = []` | recommended |
| `port-only-use` | boundaries | `ports = []` | recommended |
| `protected-use` | boundaries | `protected = []` | recommended |
| `forbidden-use` | boundaries | `forbidden = []` | recommended |
| `missing-resource-path` | boundaries | none | recommended |
| `dropped-scene-child` | boundaries | none | recommended |
| `upward-node-access` | node access | `max = 0` | recommended |
| `root-node-access` | node access | none | recommended |
| `node-path-leaves-scene` | node access | none | recommended |
| `signal-bubbling` | signals | none | recommended |
| `signal-by-name` | signals | none | recommended |
| `class-ref-cycle` | coupling | `exempt = []` | strict |
| `overloaded-script` | coupling | `max-dependencies = 10`, `min-lines = 300`, `exempt = []` | strict |
| `script-inheritance-depth` | coupling | `max = 3` | strict |
| `scene-inheritance-depth` | coupling | `max = 1` | strict |
| `static-var` | coupling | none | strict |
| `member-by-name` | coupling | `flag-unknown-receivers = false` | strict |
| `public-interface` | coupling | `max-methods = 20`, `max-properties = 20`, `max-signals = 10` | strict |
| `private-member-access` | boundaries | none | strict |
| `foreign-node-access` | node access | none | strict |
| `long-node-path` | node access | `max = 2` | strict |
| `node-search` | node access | none | strict |
| `editable-children` | node access | none | strict |
| `root-attach` | node access | none | strict |
| `local-bus-signal` | signals | none | strict |
| `allowed-autoloads` | coupling | `allow = []` | strict |
| `unused-file` | coupling | `entries = []` | strict |

`allowed-autoloads` is in `strict` at `warn`. Its empty default list flags every autoload, which is the point: each autoload warns until the team lists it in `allow`. A public `static var` is the other global, and `strict` warns on both.

### 5.3 What each rule flags

Each entry gives the check, its sources with strength, and its baseline key (see [9.2](#92-entries-and-keys)). Every quote came from page text that agents extracted, so recheck it against the original page before it goes into a rule's docs.

#### `dependency-cycle`

- **Flags** one tangle of project files per violation, over the dependencies that aren't a `class-ref`. `path` is the first member in sort order that isn't an external file, with no line or column. The named paths are all member files. `related` holds the dependencies inside the tangle. A tangle made only of external files isn't reported.
- **Message:** `N files depend on each other through M dependencies: a.gd -> b.gd -> a.gd`, where M counts distinct file pairs and the chain is one shortest cycle from `path` back to it, ties going to the first path in sort order.
- **regular:** the summary line, one shortest cycle through `path` (breadth-first search over sorted successors, ties broken by sort order), then `... X more dependencies between Y more files, see --format full`. X counts the distinct file pairs off the shown cycle, and Y the member files off it. When every member is on the cycle, the line ends `between the same files`. A count of 1 takes the singular (`1 more dependency`, `1 more file`). With nothing left out, the line is omitted.
- **`exempt`.** Project-relative globs, in the syntax of `overloaded-script`'s `exempt`. The rule drops every dependency of a matching file before it finds tangles, so that file is in no tangle. A hub that the team accepts in cycles for good, such as an autoload every subsystem calls back into, goes here. The other files of the hub's tangle can still form smaller tangles, which the rule reports. Per-rule `exclude` accepts a whole tangle or nothing (8.2). Top-level `exclude` stops every rule from checking the file. It also stops every reference to the file's `class_name` or autoload from resolving. Baseline entries for file pairs that touch an exempt file stop matching, so they go stale (9.4) until `gdarch baseline` runs again. Accepted debt goes in the baseline. [Issue 220](https://github.com/TeKrop/gdarch/issues/220) has the corpus data behind this choice.
- **Sources:** Martin, acyclic dependencies principle; import-linter acyclic siblings (verified for packages).
- **Baseline:** one entry per distinct file pair inside the tangle. A tangle passes only when every inner file pair is baselined. New pairs come first in `related`.

#### `class-ref-cycle`

- **Flags** one tangle of project files per violation, where the files reach each other through all dependencies but not without the `class-ref` ones. A tangle of all dependencies whose members are also a tangle without the `class-ref` ones belongs to `dependency-cycle` alone. When a `class-ref` joins more files to such a tangle, `dependency-cycle` reports the core and this rule the larger tangle. `path`, the named paths, `related`, the message, the `regular` output, `exclude`, `exempt` and the baseline are those of `dependency-cycle`, over every dependency inside the tangle. The rule reads its own `exempt`, and finds both sets of tangles with the exempt files' dependencies dropped.
- **Why `strict`:** Godot compiles a cycle of `class-ref` dependencies. The rule's page cites the analyzer source (tag, file and lines).
- **Sources:** the same as `dependency-cycle`, plus the Godot analyzer lines on its page (verified).

#### `folder-cycle`

- **Folder groups.** Every folder, the project root included, splits into folder groups: each subfolder with every project file below it, and the files directly in the folder as one more group. A loose-file group takes its folder's path (`app/magik` next to `app/magik/spells`), and the root's own files are `.`. `addons/` is never a folder group and nothing below it is checked. There is no `folders` setting.
- **Comparison.** gdarch uses every dependency of 4.1, `class-ref` included, and drops those to or from external files. A file pair is compared only at the deepest folder holding both files, where they fall in different groups. Pairs that map to the same group are dropped. Per folder, Tarjan's algorithm over its groups finds tangles of two or more groups. Each file pair sits in at most one tangle.
- **Violation:** one per tangle of folder groups, at any depth. `path` is the first member in sort order, with no line. The named paths are all members. A member matches `exclude` when every project file in it matches. `related` holds the file dependencies between different members.
- **Message:** `N folder groups depend on each other through M folder dependencies (K file pairs): a -> b -> a`, the chain one shortest cycle from `path` back to it, as for `dependency-cycle`.
- **regular:** the summary line, one shortest folder cycle through `path` with a file-pair count per hop, then a line counting the rest.

  ```
  app/magik: warning[folder-cycle] 3 folder groups depend on each other through 5 folder dependencies (128 file pairs): app/magik -> app/magik/spells -> app/magik
      app/magik -> app/magik/spells (19 file pairs)
      app/magik/spells -> app/magik (71 file pairs)
      ... 3 more folder dependencies between 1 more folder group, see --format full
  ```

- **full:** every folder dependency with its file dependencies (file, line, mechanism), the ones on the cycle the message names first and in its order.
- **Sources:** Martin, acyclic dependencies principle; import-linter acyclic siblings contract (verified for packages): "An *acyclic siblings* contract forbids dependency cycles between siblings." gdarch checks siblings at every depth and has none of the contract's `ancestors`, `depth` or `skip_descendants` settings: `exclude` and the baseline do their job.
- **Baseline:** one entry per inner file pair, the same key as `dependency-cycle`.
- **Corpus:** with no config, 2 tangles on teklondike `111519f`, 3 on material-maker `842d7e1`, 3 on Pixelorama `dbeabd7`.

#### `overloaded-script`

- **Flags** a script that depends on more than `max-dependencies` distinct project files and has at least `min-lines` lines of code. Both conditions must hold, and `min-lines = 0` drops the second. The rule never flags a scene or a resource, a script that `wiring-scripts` (7.2) lists, or a test file (7.2). `path` is the script, with no line. `related` holds the first dependency on each counted target, by line, with the real path of the file it reaches.
- **Lines of code** are the lines that hold a token other than a comment or whitespace (3.1), the ones that suppressions read (8.1).
- **Message** gives both measures: `depends on 15 project files (max 10) and has 536 lines of code (min 300)`.
- **Doesn't count** an `instances` dependency. Only scenes have them, so no script does today.
- **One target.** A scene whose root node runs a project script counts as that script, so the scene and the script are one target, and so are two scenes that share a root script. An inherited scene that sets no script has its base scene's. A script doesn't count a scene whose root it runs on.
- **`exempt`.** Targets matching these globs don't count. The globs match the real path of the target, before a scene counts as its root script, so exempting only `alert.gd` leaves `alert.tscn` counted.
- **Defaults.** 10 and 300 are gdarch's. [Issue 374](https://github.com/TeKrop/gdarch/issues/374) compares them with other thresholds on 8 projects, and says why the rule replaces `fan-in` and `fan-out`, why it reads size and not the number of users, and why it leaves scenes out.
- **Corpus:** 13 scripts on GodSVG, 15 on GoZen, 9 on Material Maker, 19 on Pixelorama, and none on godot-game-template, godot-open-rpg, tps-demo and teklondike's `app/`.
- **regular:** the summary line, the first 3 `related` entries, then `... N more files, see --format full` when there are more (`1 more file` in the singular). **full**, `json` and `github` list every `related` entry.
- **Sources:** PMD, `GodClass` (loose: Java, measures complexity); NDepend, Avoid excessive class coupling (loose: .NET); Martin, package metrics (loose: no number); Godot docs, Scene organization (loose: no number).
- **Baseline:** threshold rule, key `overloaded-script`, stores the number of dependencies as `value`. An entry goes stale when the script drops below `min-lines`. Known limit: a baselined script can gain lines without a new violation.

#### `allowed-autoloads`

- **Flags** an autoload in `project.godot` whose name isn't in `allow`.
- **Source:** Godot docs, autoloads versus regular nodes (verified on avoiding global state, loose on a list): "Global access: now that any object can call Sound.play(sound_path) from anywhere, there's no longer an easy way to find the source of a bug." The page approves an autoload that manages its own data.
- **Baseline:** key is the autoload name.

#### `layer-dependency`

- **Flags** a direct dependency, of any mechanism (`autoload` and `signal-connect` included):
  - from a file in one layer to a layer listed before it;
  - from one layer item of an independent layer to another item of the same layer.
- A file in no layer is unrestricted. Paths through unlayered files aren't followed. The config is in [7.6](#76-layers).
- **Message** for an independent layer: `` depends on `app/gameplay/score.gd`, but the items of layer "features" must not depend on each other ``.
- **Sources:** import-linter layers and independence contracts (verified): "Layers contracts enforce a 'layered architecture', where higher layers may depend on lower layers, but not the other way around." and "Independence contracts check that a set of modules do not depend on each other." An ordinary layer is import-linter's `:` siblings, and an independent layer its `|` siblings. Note: import-linter also checks indirect imports, and gdarch checks direct dependencies only. Martin, Dependency Rule (loose).
- **Docs examples:** one per use of the settings, each a config and a diagram: a stack of three layers, `app/features/*/` in an independent layer above a shared layer, and a folder in a lower layer than its parent. The page also has a table of a layer's fields.
- **Baseline:** key is the target file.

#### `port-only-use`

- **Flags** code that names an adapter of a declared port outside the adapter's own file and the `wiring-scripts` (7.2), `.new()` included. Adapters are the subclasses of a port, found through `extends`. An `extends` of an adapter, a scene or resource that uses one, and a use through an autoload name pass. Ports are listed in the rule's settings, and wiring scripts in the top-level `wiring-scripts` (see [7.7](#77-ports)). The rule never flags a test file (7.2). In a wiring script, it flags an adapter only in these places:
  - The type of a member variable, a parameter or a return value: a written type, its type arguments included, or one that `:=` infers from `Adapter.new()`, `preload("adapter.gd").new()` or `as Adapter`. An `@export` variable is a member variable.
  - `x is Adapter` and `x is not Adapter`, type arguments included.
  - `x as Adapter`, type arguments included, with `x` a node lookup such as `$Storage` too. The cast passes when `x` is a `preload()` or a call to `new()`, `instantiate()`, `load()`, `ResourceLoader.load()` or `ResourceLoader.load_threaded_get()`.
  - A local `var y: Adapter = x`, when `x` is a node lookup, or a variable or parameter that the script types with a class other than an adapter. The local passes when `x` has no written type, the type `Variant`, a dotted type, or a type that names a constant or an inner class of the script. It also passes when `x` is a call, an element or a cast such as `$Storage as Storage`.

  Any other local variable, an untyped member variable, an enum or inner class of the adapter such as `Adapter.Mode`, and a type written through a constant pass.
- **Message:** `names storage/file_storage.gd, an adapter of the port storage/storage.gd, outside its own file and the wiring scripts`. In a wiring script, the message ends with `as the type of a member variable, a parameter or a return value`, or with `as the type of an existing value`.
- **Sources:** Cockburn, Hexagonal architecture, 2005 (verified for the core; the `wiring-scripts` setting is gdarch's choice). Fowler, Inversion of Control Containers and the Dependency Injection pattern (verified): "The names I'm using for them are Constructor Injection, Setter Injection, and Interface Injection." Seemann, Composition Root (loose: one root per application, where `wiring-scripts` may list several scripts).
- **Docs examples:** a wiring script that creates the adapter and passes it to `_init`, a scene that sets it on an `@export` variable, and every port in one folder.
- **Baseline:** key is the target file.

#### `protected-use`

- **Flags** a direct dependency, of any mechanism, into the protected files of an entry from a file that is neither in that entry's `paths` nor in its `allow`. The protected files of one entry may always depend on each other. When several entries cover a target, the dependency must pass every one. The config is in [7.8](#78-protected-files).
- A dependency that also breaks `layer-dependency` gives one violation in each rule.
- **Message:** `depends on addons/fmod/fmod.gd, which only files in addons/fmod or app/audio may use`, naming the `paths` and `allow` of the first entry the dependency fails.
- **Source:** import-linter protected contract (verified): "Protected contracts prevent modules from being directly imported, except by modules in an allow-list." Files inside `paths` using each other is the contract's `as_packages` default.
- **Baseline:** key is the target file.

#### `forbidden-use`

- **Flags** a direct dependency, of any mechanism, from a file that an entry's `from` matches to a file that the same entry's `to` matches. Files that no entry names stay unrestricted. The config is in [7.9](#79-forbidden-uses).
- **Direct dependencies only**, like `layer-dependency`: a file in `from` may use a file in `to` through another file.
- A dependency that also breaks `layer-dependency` or `protected-use` gives one violation in each rule.
- **Message:** `depends on app/ui/hud.gd, which files in app/rules must not use`, naming the `from` of the first entry that forbids the dependency.
- **Source:** import-linter forbidden contract (verified, 2.17): "Forbidden contracts check that one set of modules is not imported by another set of modules." Note: the contract also checks indirect imports, and gdarch checks direct dependencies only. gdarch has none of the `allow_indirect_imports`, `as_packages`, `ignore_imports`, `unmatched_ignore_imports_alerting` or `broken_contract_guidance` options. A file in both `from` and `to` is a config error. The contract instead lets a package import a forbidden module inside it.
- **Baseline:** key is the target file.

#### `missing-resource-path`

- **Flags** a path that resolves to nothing:
  - a complete `"res://..."` or `"uid://..."` string literal anywhere in a `.gd`, but not strings built with `%` or `+`;
  - an `ext_resource` in a `.tscn` or `.tres`;
  - a complete `res://` or `uid://` string value in a `.tscn` or `.tres` property, such as an `@export_file` value;
  - a path in `project.godot` (main scene, autoloads).
- **Message:** `` `res://x` names no file or folder ``. When a project file matches the `res://` path with ASCII case ignored, the message adds `` ; `res://<file>` differs only in case ``, because an exported game reads a case-sensitive pack (Godot docs, project organization, case sensitivity).
- A directory counts as existing. In a scene, a valid `uid` with a stale `path` passes, because Godot loads by uid with no warning. An invalid `uid` with a valid `path` fails, because Godot prints `ext_resource, invalid UID: ... - using text path instead` on every load.
- **Passes without a report:**
  - a path below a `.gdignore` folder or in a nested project, since the file is on disk even though Godot's editor scan skips it;
  - a `res://..` path that climbs out of the project, which only a tool script reads;
  - a `user://` path, which names the user data folder outside the project (4.4), though an invalid `uid` on its `ext_resource` still fails;
  - a string with a `%`, a format template such as `res://icons/%s.png`, and a bare `uid://`, a prefix to test for;
  - an `ext_resource` with an unknown `uid` whose `path` is a file that is no project file and has no `.uid` or `.import` file beside it, such as a binary resource (`.res`, `.mesh`, `.theme` and so on), which keeps its uid in a header gdarch doesn't read.
    - Godot skips the unknown-uid warning in the editor when the file at the path has the scene's uid (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 491-504; 4.8-stable, lines 479-492); a binary resource's header holds that uid (`core/io/resource_format_binary.cpp`, 4.7-stable, lines 978-986; 4.8-stable, lines 969-977).
    - A never-imported texture passes too, since it has no `.import` file either.
- **Known counterexamples.** A save or generation target that doesn't exist yet, such as `ResourceSaver.save(theme, "res://temp.tres")`, and a path to build output that is gitignored, such as `res://doc/_build/html`, are flagged. Baseline them.
- **Sources:** Godot docs, file system ("Never move assets from outside Godot, or dependencies will have to be fixed manually"); UID changes coming to Godot 4.4 (verified).
- **Baseline:** key is the path as written, or an `ext_resource`'s `uid` when it has one.

#### `upward-node-access`

- **Flags** `get_parent()` when the receiver is `self` (written or implied) or a `get_viewport()` call, and a node lookup that climbs more than `max` levels with `..`, so siblings are covered too. `owner` is allowed. A parent assigning `$Child.target_path = ".."` isn't a lookup.
- **Sources:** KidsCanCode, node communication 4.x; Godot docs, instancing with signals (verified); Godot docs, scene organization (verified, for siblings): "Nodes which are siblings should only be aware of their own hierarchies while an ancestor mediates their communications and references."; Godot docs, autoloads versus regular nodes (verified, for the `owner` exemption): "Store the data in an object to which each node has access, for example using the owner property to access the scene's root node."; abmarnie (loose): "The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected".
- **Known counterexample.** Godot notifications caches `get_parent()` on `NOTIFICATION_PARENTED` and connects to the parent's signal, calling it "Useful on data-centric nodes potentially created at runtime." The rule flags it with no exemption, and its page names the example and the fix: the node that adds the child connects it.
- **Baseline:** key is the call as written, whitespace collapsed.

#### `foreign-node-access`

- **Flags** `get_node()`, `get_node_or_null()`, `has_node()` and `get_parent()` on any receiver other than `self`, your own children included, so `$Hud.get_node("Label")` fails. These pass: a `get_parent()` whose result is only tested for null (`if`, `not`, `and`, `or`) or compared with `==` or `!=`, `get_child()`, `get_children()`, and `get_parent()` on a `get_viewport()` call, which belongs to `upward-node-access`. The rule never flags a test file (7.2).
- **Message** names the rewrite: a `%` field for your own container, `free()` without the `remove_child()`, or a transform from the node itself instead of its parent.
- **Sources:** Lieberherr, Law of Demeter, general formulation (verified as a general principle); Godot docs, scene unique nodes; Godot docs, scene organization (loose: backs mediation by an ancestor, but its own example, `$Left.target = $Right.get_node("Receiver")`, reaches into a sibling's child); KidsCanCode, node communication; abmarnie (loose).
- **Baseline:** key is the call as written, whitespace collapsed.

#### `root-node-access`

- **Flags** `get_node()`, `get_node_or_null()` and `has_node()` called on `get_tree().root` or `get_tree().get_root()`, and `/root/` paths, except `/root/<AutoloadName>`. Other uses of the root `Window`, such as `get_tree().root.add_child(popup)` or `get_tree().root.content_scale_factor`, name no node and pass. `find_child()` on the root is `node-search`'s, and `add_child()` on it is `root-attach`'s.
  A root stored in a variable is not followed.
- **Sources:** KidsCanCode, node communication 4.x (loose); abmarnie (loose). The autoloads page uses `/root/<Autoload>`, hence the exemption.
- **Baseline:** key is the call as written.

#### `root-attach`

- **Flags** `add_child()` called on `get_tree().root` or `get_tree().get_root()`, directly or through its `Callable` (`get_tree().root.add_child.call_deferred(popup)`). A root stored in a variable is not followed, as in `root-node-access`. An `add_child` `Callable` passed on without a call, as in `connect(get_tree().root.add_child)`, passes, and so does `get_tree().root.call_deferred("add_child", popup)`, which `member-by-name` flags. A `Callable` from `bind()` passes too, as in `get_tree().root.add_child.bind(popup).call()`. Other calls on the root, such as `move_child()` or `reparent()`, aren't checked: the 7 public corpora use none of them.
- **Why `strict`:** the node lands outside the script's own subtree, so the scene can't be instanced or tested alone and no scene owns the node. But Godot's change scenes manually page adds scenes to the root with `get_tree().root.add_child()`, and its scene organization page lets a GUI be "manually added as a direct child of the root". The rule has no exemption, autoloads included: a scene manager goes in `exclude` or the baseline.
- **Message:** `` `get_tree().root.add_child(popup)` adds a node to the root of the scene tree ``.
- **Sources:** Godot docs, Scene organization (loose): "If at all possible, you should design scenes to have no dependencies." and "Whichever object owns the other objects should manage the relationships between them."; KidsCanCode, node communication 4.x (loose): "As a general rule, nodes should manage their children, not the other way around."; Godot docs, change scenes manually (loose, a counterexample).
- **Corpus:** 10 calls on 4 of the 7 public corpora, 6 of them in autoload scripts (GodSVG `HandlerGUI`, gozen `PopupManager`).
- **Baseline:** key is the call as written, whitespace collapsed.

#### `node-path-leaves-scene`

- **Flags** an exported `NodePath` value in a `.tscn` that climbs above that scene's root, measured from the node that holds it, or that is absolute. Exported means the script on that node, or a project script it extends, declares the property with `@export`, so engine properties such as `MeshInstance3D.skeleton` pass. A value set by the parent scene that instances it is legal.
- **Sources:** Godot docs, scene organization (verified): "If at all possible, you should design scenes to have no dependencies." and "you must expose data and then rely on a parent context to initialize it", with "Initialize a NodePath" among the ways; Godot docs, instancing with signals (loose); abmarnie (loose).
- **Baseline:** key is the property path and value as written.

#### `long-node-path`

- **Flags** a node path with more than `max` segments, counting every segment, so `$A/B` passes and `$A/B/C` and `%A/B/C` fail. The rule never flags a test file (7.2).
- **Sources:** Godot docs, scene unique nodes (loose: calls paths fragile, gives no length); Godot docs, Godot interfaces (loose: a code comment on `@export var child: Node`, "Fastest. Doesn't break if node is moved in the Scene tree dock."); abmarnie (loose): "Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too."
- **Baseline:** key is the path as written.

#### `node-search`

- **Flags** `find_child()` and `find_children()`. The rule never flags a test file (7.2).
- **Source:** GDQuest, dependency injection glossary (verified).
- **Baseline:** key is the call as written.

#### `dropped-scene-child`

- **Flags** one violation per subscene X where a project scene adds a child below a node inside X without `[editable path="X"]`. Godot drops that child when it saves or exports the scene. The packer skips a node whose owner is a non-editable instance, and every node below it (`scene/resources/packed_scene.cpp`, 4.7-stable, lines 799-801; 4.8-stable, lines 883-885). The editor runs it on every save, and an export runs it again on each scene (`editor/export/editor_export_platform.cpp`, 4.7-stable, lines 1086-1094; 4.8-stable, lines 1090-1098). Scenes under `addons/` are never flagged, and neither is an X that instances an imported file such as a `.glb`, as in `editable-children`.
- With the tag, the same child is `editable-children`'s.
- **Source:** the engine source above, read at the `4.7-stable` and `4.8-stable` tags (verified: the code is the behavior, with no false positive).
- **Baseline:** key is the subscene path X.

#### `editable-children`

- **Flags** one violation per subscene X that a project scene reaches into. Scenes under `addons/` are never flagged, and neither is an X that instances an imported file such as a `.glb`, which has no root script to export anything. It fires when:
  - the scene adds a child below a node inside X and has `[editable path="X"]`;
  - the scene has `[editable path="X"]` and adds no children, which means it edits X's inner properties.
- A child added below X without the tag is `dropped-scene-child`'s.
- There is no exemption option. Exceptions such as collision shapes use the baseline or `exclude`, since `.tscn` files have no inline suppression.
- **Source:** abmarnie, README line 93 (loose, checked 2026-11-15): "Keep subscene children non-editable for encapsulation. Exceptions can be made (e.g., for editing collision shapes)."
- **Docs:** if Godot can expose an inner node of a subscene without Editable Children, the rule page points to that as the fix.
- **Baseline:** key is the subscene path X.

#### `script-inheritance-depth`

- **Flags** a project script more than `max` project scripts deep in its `extends` chain. Engine classes don't count, and neither do scripts under `addons/`, whose chain the project can't shorten. So `Actor`, `Mob`, `Enemy` pass and `Boss extends Enemy` fails. Only the script that goes over is flagged.
- **Sources:** Chidamber and Kemerer, Towards a metrics suite for object oriented design, MIT working paper 1991, DIT (verified definition, no number; the 1994 IEEE paper is paywalled); Gamma interviewed by Venners, Artima 2005, for the Gang of Four's composition over inheritance (loose); GDQuest, Composition glossary (loose: backs composition, no depth); Microsoft CA1501 (loose: a .NET rule, five or more levels). Other tools: SonarQube more than 5, pylint 7.
- **Baseline:** threshold rule, key `depth` plus the inner class name when there is one, stores `value`.

#### `scene-inheritance-depth`

- **Flags** an inherited scene, one whose root node is an instance of another scene, that is more than `max` steps deep. The step from an imported `.glb`, `.gltf`, `.blend` or `.fbx` counts. `robot.tscn` inheriting `robot.glb` passes, and `boss.tscn` inheriting `robot.tscn` fails. Only the scene that goes over is flagged, at its root node.
- **Sources:** abmarnie, README line 92 (loose, checked 2026-11-24): "Limit inheritance to one layer if it's too convenient to pass up. It is most useful and necessary when inherting from an imported scene (from a `.blend` or a `.gltf` file)." Godot docs, import configuration, scene inheritance (loose: the case for inheriting an imported file).
- **Baseline:** threshold rule, key `depth`, stores `value`.

#### `static-var`

- **Flags** every public `static var` in any project script, with or without `class_name`, inner classes included. `static func` and `const` are never flagged. Files opt out with the rule's `exclude`, and single lines with a suppression.
- **Passes** a private `static var`, whose name starts with `_`, such as `_cache`. The rule exists because any script that names the class can read and write the value, and `private-member-access` flags that access to a private one. This relies on that rule. gdarch doesn't flag such an access in a file that `private-member-access` excludes or in a test file (7.2), or anywhere when `private-member-access` is `off`. Neither rule flags a subclass that uses the bare name `_cache`, nor a private `static var` that holds mutable state all instances share. There is no setting for it. [Issue 375](https://github.com/TeKrop/gdarch/issues/375) has the reasons.
- **Sources:** Nystrom, Game Programming Patterns, Singleton (verified); Godot docs, GDScript basics, static variables (verified for the fact that they are shared).
- **Framing.** Godot's autoloads versus regular nodes page offers `static var` as a way to share variables "without having to create a separate autoload". gdarch counts both as global state, and the rule page says so. Hevery, Root cause of singletons, is left out: its site no longer resolves.
- **Baseline:** key is the variable name.

#### `member-by-name`

- **Flags** `call()`, `callv()`, `call_deferred()`, `set()` and `get()` with a string or `StringName` literal first argument, on a receiver the script tells: the own object, as a bare call or through `self`, a node lookup, an engine getter's object, a local or parameter whose type hint or value names a class or one of these objects, or a member variable of the class the code sits in whose declaration says what it holds. An element `x[i]` of a variable typed `Array[Foo]` or `Dictionary[Key, Foo]` is a `Foo`. gdarch resolves a member chain `a.b.c` one step at a time, along the `extends` chain of each project class, and an element is a step too, as in `games[0].hud` or `hud.nodes[0]`. A local that takes its value from an element holds its type, as in `var n := nodes[0]`. Each member holds what its type or its value says, so `@onready var child = $Child` is a node. A chain can start at a member a parent script declares or at an autoload, and either one alone counts too, as in `Global.call("x")`. A local, or a constant or variable of a class around the code, hides an autoload of the same name. A local constant or a `match` binding hides a member variable of the same name. It flags `call()`, `callv()` and `call_deferred()` on a variable declared with no type, too: a parameter, local, loop variable or member variable of the class the code sits in, with no `: Type`, no `:=`, no typed array to loop over, no value the script can tell and no value that may hold a `Callable`, as in `func f(x): x.call("go")`. A member read on an engine getter's object stays the engine's (4.2), so `get_tree().current_scene.call("x")` is flagged. Every method has a typed form, `Callable.call_deferred()` included (`doc/classes/Callable.xml`, 4.7-stable and 4.8-stable, line 114).
- **Passes** a receiver typed `Dictionary`, `Callable` or `Variant`: among the builtin types, only `Dictionary.get()` and `set()` and `Callable.call()`, `callv()` and `call_deferred()` take a first argument that isn't an int index, and it names no member. A method of a project class read as a value is a `Callable` too, as in `take.call_deferred("sword")`, `hud.refresh.call("x")` or, for a `static func`, `Util.log_it.call("x")`, and so are a lambda and `Callable(self, "take")`. Godot types a method read as a value as a `Callable` (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 4248-4251; 4.8-stable, lines 4312-4315). `Dictionary.get()` and `set()` take a `Variant` key (`doc/classes/Dictionary.xml`, 4.7-stable lines 253-256 and 514; 4.8-stable, the same lines), `Callable.call()`, `call_deferred()` and `callv()` take the call's arguments (`doc/classes/Callable.xml`, 4.7-stable lines 108, 114 and 134; 4.8-stable, the same lines), and `Array.get()` and `set()` take an int index (`doc/classes/Array.xml`, 4.7-stable lines 450-452 and 728-730; 4.8-stable, the same lines), as the packed arrays do in `extension_api.json` 4.7 and 4.8. A receiver gdarch can't tell passes unless `flag-unknown-receivers` is on, since it may hold a `Callable`. These are:
  - an element of an untyped array or of an array of arrays (`grid[0][0]`);
  - a chain with a step whose type and value don't tell what it holds;
  - a chain with an engine type (`label.owner`) or a node lookup before the last step;
  - a chain with a member typed with a sibling inner class of its own script, before the last step;
  - a chain that starts at a class name (`Hud.instance.title`);
  - the result of a method, as in `hud.get_child(0)`, and a local that holds it;
  - a member variable or a parameter whose value is a name, a chain or an element, as in `var cb := take` or `var first := huds[0]`;
  - a method read on a preloaded constant, on the name of an inner class, on a node lookup or on an autoload that is a scene, as in `$Hud.refresh.call("x")`;
  - the `Callable` of an engine method or of a signal, as in `emit_signal.call_deferred("died")`.

  `get()` and `set()` on a variable declared with no type pass: on the 8 corpora they would add 74 calls, nearly all of them taking a `Dictionary` key. An untyped local whose value is a member chain gdarch can't resolve or a bare name of no typed variable passes, as in `var cb = generator.set_parameter`, since such a value may hold a `Callable`. A variable typed `Variant` passes, since its type says it may hold a `Callable`, while one declared with no type says nothing. A name with a `/`, such as `parameters/playback`, is a property path with no typed form and passes. `set_deferred()`, `tween_property()` and `has_method()` take names with no typed form and are not checked.
- **`flag-unknown-receivers`:** with `true`, the rule also flags `call()`, `callv()` and `call_deferred()` on every receiver gdarch can't tell. `get()` and `set()` there still pass. It is off by default: on the 8 corpora it adds 6 calls, and 4 of them are false positives, each the `Callable` of `emit_signal`, as in `emit_signal.call_deferred("resized")`. The other 2 call a method on the result of a method. A project that types its code can accept the few that remain. A variable typed `Callable` passes, so `var cb: Callable = $Hud.refresh` clears one. [Issue 385](https://github.com/TeKrop/gdarch/issues/385) has the reasons.
- **Test files:** in a test file (7.2), a name that starts with `_` passes, as `x._name` does in `private-member-access`. A public name follows the same rules there as in any other file, since a test can use its typed form too. [Issue 377](https://github.com/TeKrop/gdarch/issues/377) has the reasons.
- **Message:** `` `set()` names the property `visible` by a string ``, or `the method` for `call()`, `callv()` and `call_deferred()`.
- **Sources:** Godot docs, Scene organization (loose: ranks a `Callable` above a method call); Godot interfaces (loose: labels `call("set_visible", false)` a dynamic lookup without judging it).
- **Corpus:** 131 calls on the 7 public corpora, 98 of them on gozen, mostly `call()`, `get()` and `set()`. 4 of them are on a variable declared with no type, 3 on an element of a typed collection, 1 on a member chain and 1 on an element of one.
- **Baseline:** key is the member name.

#### `public-interface`

- **Flags** a class, each inner class on its own, whose public members declared in it exceed a threshold: `func` and `static func` against `max-methods`; `var` (`@export` and `static` included) against `max-properties`; `signal` against `max-signals`. These don't count: `const`, `enum`, inner classes, inherited members and overrides. Engine virtual methods all start with `_`, so they are never public, and Godot's `NATIVE_METHOD_OVERRIDE` check reports any other engine override. Every violation is file-level, inner classes included. The rule never flags a test file (7.2).
- **Overrides:** a public `func` or `static func` doesn't count when a project class above it on its `extends` chain declares a `func` or `static func` with the same name, since the base already declares it to callers. The base can be any number of levels up, in a script or a sibling inner class, and an `@abstract func` in it is a declaration. A base under `addons/` counts, unlike in `script-inheritance-depth`, because the subclass can't remove those overrides either. The chain ends at an engine class or at a parent gdarch can't resolve. A chain that loops ends too, and a class is never its own base.
- **Message:** gives the number of overrides left out when there are any: `the script declares 37 public methods (14 overrides not counted), more than the max of 20`. The number shown and the baseline `value` leave overrides out.
- **Godot:** only methods need this, since Godot rejects a `var` or `signal` that shares its name with a member of a parent script class (`check_class_member_name_conflict` in `modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 291-318, called at lines 1050 and 1121; 4.8-stable, lines 293-320, called at lines 1079 and 1150).
- **Sources:** pylint, too-many-public-methods R0904 (loose: a Python linter, default 20; unlike this rule, pylint counts every method the class defines, overrides included); gdtoolkit linter wiki, `max-public-methods` (loose: no number on the page). Other tools: SonarQube S1820 20 fields, graydwarf godot-gdscript-linter 10 signals and 20 functions. No published source gives a signal count. Basili, Briand and Melo, UMD CS-TR-3443 (1995), is left out: the only copy found is a scan with no text to quote.
- **Baseline:** threshold rule, key `methods`, `properties` or `signals`, prefixed with the inner class path and a `.` when there is one (`Hud.signals`), stores `value`.

#### `private-member-access`

- **Flags** `x._name` where `x` is not `self`. Engine virtual methods from `extension_api.json` are exempt. The rule never flags a test file (7.2), since a test sometimes has to use private members.
- **Sources:** Godot docs, GDScript style guide (loose: defines the convention only); abmarnie (loose).
- **Baseline:** key is the access as written.

#### `signal-bubbling`

- **Flags** a signal re-emitted through two or more parents in a row. The two re-emit forms are `child.sig.connect(my_sig.emit)` and a handler connected to another node's signal whose whole body is one `emit`.
- **Source:** GDQuest, best practices with signals (verified).
- **Baseline:** key is the signal name.

#### `signal-by-name`

- **Flags** `connect("x", ...)` and `emit_signal("x")` with a string or `StringName` literal first argument.
- **Source:** Godot `Object.connect` reference (verified).
- **Baseline:** key is the signal name.

#### `local-bus-signal`

- **Flags** an event bus signal whose emit and connect sites all sit in one scene file, or in a scene and a scene it instances directly. A script attached in several scenes counts as being in each. An **event bus** is an autoload whose script declares only signals.
- **Source:** GDQuest, Events bus singleton (loose).
- **Baseline:** key is the signal name.

#### `unused-file`

- **Roots:** the main scene, the autoloads, every `res://` or `uid://` path of `project.godot` and of every `.import` file (3.3, 2.3), `res://default_bus_layout.tres` when no setting names the bus layout, every external file and the project files that `entries` globs match. Test files (7.2) are no roots. Godot finds editor plugins, and the export plugins they add, only under `res://addons/` (`editor/plugins/editor_plugin_settings.cpp`, 4.7-stable and 4.8-stable, lines 76 and 207), so external files cover them. Scripts run by hand, such as an `EditorScript` or a `godot --script` `SceneTree`, are no roots: users list them in `entries`.
- **Uses:** every dependency of 4.1, including those the scene factory drop removes, every `ext_resource` of a scene or resource, which Godot loads with it, and every complete `res://` or `uid://` string a script, scene or resource writes, such as a `change_scene_to_file()` argument or an `@export_file` value. These make no dependency.
- **Flags** each project file, test files (7.2) aside, that no root reaches through uses. So a file that only a test uses is flagged. `path` is the file, with no line. A group of files that use only each other gives one violation per file. A non-literal `load` reaches nothing, and the rule says nothing about it: the summary counts it as unresolved.
- **Passes** when the main scene resolves to no project file and `entries` is empty, as in an addon project, whatever `test-files` lists.
- **Config error:** an `entries` glob that matches no project file, as for the other glob settings.
- **Message:** `no root reaches this file`.
- **Sources:** Knip, How Knip works (verified, about JavaScript): "a file is unused when no entry reaches it". Godot's Orphan Resource Explorer (`editor/file_system/dependency_editor.cpp`, 4.7-stable, lines 1119-1131; 4.8-stable, lines 1140-1152) (loose): it lists a file no other file depends on, with no roots.
- **Corpus:** a prototype with the roots above flagged 0 of 376 files on Pixelorama `dbeabd7`, 2 of 515 on godot-open-rpg `d59f2f7`, both dead, and 4 of 105 on tps-demo `a82f154`. material-maker `842d7e1` gives about 70, mostly scenes its node factory loads by a built path.
- **Baseline:** key is the rule ID, at the file.

### 5.4 Practices dropped from v0.1

- Addon isolation, which conflicts with never flagging external files.
- `get_parent().add_child()` and calling a parent's method. `upward-node-access` covers both.
- Computed `get_node(variable)` paths (broquel only).
- `scene-internals-access`. The scene unique nodes page shows `Hand/Sword/%Hilt` as supported.
- `call("m")` and `call_deferred("m")`, unknown group names, `_get_configuration_warnings()` presence, the instability metric, and folder versus community mismatch. Some of these can be project rules.
- Never emitting an engine signal. The `Timer.stop()` docs say to emit `timeout` by hand.
- `literal-resource-path`. Godot's "Logic preferences" page recommends preloaded constants.
- `export-preload-default`, an `@export` variable whose default is a `preload()` ([issue 183](https://github.com/TeKrop/gdarch/issues/183)). The same page says a scene "will overwrite the preloaded initial value anyway (wasting it)". The source disagrees, and the source wins. A `preload` is a constant, so the export's default is the preloaded resource (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 4778 and 5652-5660; 4.8-stable, lines 4845 and 5719-5727). The packer skips a property equal to its default (`scene/resources/packed_scene.cpp`, 4.7-stable, lines 980-995; 4.8-stable, lines 1064-1079), so a scene that keeps the field stores nothing, and the game uses the preloaded file. The load is wasted only when a scene sets another value. That makes it a performance point, which [1](#1-scope) puts out of scope. Nine local projects had no case outside `addons/`, and the three GitHub projects found that use it all keep the default.
- import-linter's `containers` and `exhaustive` layer options. None of nine checked Godot projects keeps layer subfolders inside feature folders, and the Godot docs group files "as close to scenes as possible". `exhaustive` would also force every file into a layer, which 7.6 rejects.
- Following indirect dependencies in `layer-dependency`. One unlayered helper that touches a top-layer file would flag every lower-layer file that calls it, with no single line to fix. A team that wants the helper checked puts it in a layer.
- Single field owner, "only these files call this API" and word bans, which are left to project rules.

## 6. Project rules

A project rule is a table in `gdarch.toml`, of one of three kinds. It cites no source.

- `[[forbid]]` (6.1 to 6.4, 6.6): code the files it covers must not hold, named through eight matchers that read the syntax tree.
- `[[require]]` (6.7): a call that each script which declares a method or makes another call must also make.
- `[[companion]]` (6.8): a companion file or folder each source file needs.

The kinds share `id`, `message` and `exclude`, with the same config errors, and the machinery of 6.5. An ID is unique across the kinds. A project rule reads only project files and never flags an external file.

### 6.1 Matching

A `[[forbid]]` rule matches facts, never text. The set of matchers is closed, and no config names a grammar node, so a parser change breaks no config. Matching is syntactic: it compares names as the code writes them, and never reads the contents of a string or comment. Two cases read a string literal: the name given to `emit_signal()`, `set()` or `set_deferred()`, and the path given to a load, which `load` resolves to a file. Line breaks, spaces and comments inside an expression don't count, so a call split over two lines matches like one line.

| Matcher | Reads | Matches |
|---|---|---|
| `call` | `.gd` | A call expression, by the callee and the receiver chain as written: `print(x)`, `Time.get_ticks_msec()`, `get_tree().change_scene_to_file(p)`, `Log.info(x)`. Any callee, engine or project. `call`, `emit_signal` and `connect` are ordinary methods here, with no condition on their arguments. A function named without a call (`timeout.connect(print)`, `Callable(self, "print")`) doesn't match. |
| `class` | `.gd`, `.tscn` | In a script, a class name written in code, engine (`Area2D`, `Timer`, `PhysicsServer2D`), extension (listed in `extension-classes`, 7.2) or project (`class_name`, inner class, enum), in any position: a variable, parameter or return type, `is`, `as`, `extends`, `Foo.new()`, the receiver of a static call. The whole written name counts: `GameLog.Entry` names the inner class and `GameLog.Kind.MOVE` the enum `GameLog.Kind`, not `GameLog`, while `GameLog.new()` names `GameLog`. gdarch tells them apart from what the project declares. A declaration never matches: `class_name GameLog`, `class Entry:` and `enum Kind` create the name and don't use it. The `extends` part of a declaration does (`class Entry extends GameLog:` flags `GameLog`), and so do uses in the declaring file. Autoload names are not classes. In a scene, the `type` a `[node]` header writes: `[node name="Zone" type="Area2D" parent="."]`. The types of `[sub_resource]` and `[ext_resource]` entries don't match. An extension class that `extension-classes` doesn't list matches only in a scene. |
| `emit` | `.gd` | An emit of a named signal, with its receiver as written: `tween.finished.emit()`, and `tween.emit_signal("finished")` with a literal name. |
| `scene_property` | `.tscn`, `.tres` | A `key = value` property line in a `[node]`, `[sub_resource]` or `[resource]` section, by its key. No node type filter. |
| `write` | `.gd` | A write of a field, by the chain as written: `board.piles = []`, `board.piles[1][0] = c`, `board.piles.append(c)`, `board.set("piles", c)`. |
| `func` | `.gd` | A `func` or `static func` declaration, by its name, in an inner class too. |
| `var` | `.gd` | A member variable declared without an `@export` annotation, by its name, in an inner class too. `@onready var`, `static var` and a property with `get` or `set` count. A local variable doesn't. |
| `load` | `.gd`, `.tscn`, `.tres` | A file the code or the scene loads, by its path in the project. |

**What `write` counts.**

- `=` and every compound assignment (`+=`, `|=` and so on), with or without an index. `var x = 1` is a declaration, not a write.
- A call to a method that changes an `Array`, a `Dictionary` or a `Packed*Array`, as a write of its receiver: `append`, `append_array`, `assign`, `bswap16`, `bswap32`, `bswap64`, `clear`, `encode_double`, `encode_float`, `encode_half`, `encode_s16`, `encode_s32`, `encode_s64`, `encode_s8`, `encode_u16`, `encode_u32`, `encode_u64`, `encode_u8`, `encode_var`, `erase`, `fill`, `get_or_add`, `insert`, `merge`, `pop_at`, `pop_back`, `pop_front`, `push_back`, `push_front`, `remove_at`, `resize`, `reverse`, `shuffle`, `sort` and `sort_custom`. These are the methods without the `const` or `static` qualifier in `doc/classes/Array.xml`, `Dictionary.xml` and `Packed*Array.xml`, the same names in 4.7-stable and 4.8-stable. Two are left out: `make_read_only`, which doesn't change the content, and `set`, which the next two points cover. A call with no receiver (`append(c)`) writes nothing.
- `set("x", v)` and `set_deferred("x", v)` with a literal name, as a write of `x` on the receiver (`Object::_set_bind` and `Object::set_deferred`, `core/object/object.cpp`, 4.7-stable, lines 1685 and 2002; 4.8-stable, lines 1756 and 2078).
- `set(0, v)` with an integer literal as its first argument, as a write of the field it is called on. `Object.set` takes a property name, so an integer there means an `Array`, a `Dictionary` or a `Packed*Array` (`core/variant/variant_call.cpp`, 4.7-stable, lines 2656, 2683 and 2741-2750; 4.8-stable, lines 2616, 2646 and 2704-2713). `board.piles.set(0, c)` writes `board.piles`. So does `board.piles.set(-1, c)`: `-1` is one literal (`modules/gdscript/gdscript_tokenizer.cpp`, 4.7-stable, lines 1516-1518; 4.8-stable, lines 1535-1537).

Indexes and parentheses don't count: `board.piles[1][0] = c` and `(board.piles)[0] = c` write `board.piles`, and `a[0].b = 1` writes `a.b`. Only the whole chain is written: `Global.canvas.a = 1` doesn't write `Global.canvas`.

**What `load` counts.** In a script, `preload()`, `load()`, `ResourceLoader.load()` and `ResourceLoader.load_threaded_request()`, with a string literal or a constant that one string literal sets (4.4). In a scene or resource, each `[ext_resource]` entry, whatever its `type`, since Godot loads every entry of the file (`ResourceLoaderText::load`, `scene/resources/resource_format_text.cpp`, 4.7-stable, lines 452-520; 4.8-stable, lines 443-508). The matcher compares the path of the file, not the text the code writes:

- A relative path resolves as in 4.1.
- In a script, a `uid://` path stands for the file that has this uid (`ResourceLoader::_validate_local_path`, `core/io/resource_loader.cpp`, 4.7-stable and 4.8-stable, lines 689-698; `GDScriptAnalyzer::reduce_preload` calls `ResourceLoader::load`, `modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, line 4767; 4.8-stable, line 4834). An unknown uid matches nothing, and `missing-resource-path` flags it.
- In an `[ext_resource]`, a known `uid` wins over `path`, and an unknown one falls back to `path` (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 491-504; 4.8-stable, lines 479-492).
- The file doesn't have to exist, be a project file or be a file type gdarch reads. The dependency graph doesn't change: an asset is no vertex and no target.

The class matcher and `forbidden-use` overlap on project classes, which is accepted. `forbidden-use` forbids a dependency between files, whatever the mechanism. The class matcher forbids a written name. The `load` matcher overlaps with `forbidden-use` on scripts and scenes, which is accepted too: it sees only loads, but it also sees assets. Autoload names stay with `forbidden-use` and `allowed-autoloads`.

Known limits, all from matching what the code writes:

- `var t := Time` then `t.get_ticks_msec()` doesn't match `Time.get_*`.
- A name is never resolved. In `game_log.gd` or a subclass of `GameLog`, `Entry.new()` and `var e: Entry` don't match `GameLog.Entry`. A rule that wants them adds `Entry`.
- An instanced node, or a node an inherited scene overrides, has no `type` in its header, so it never matches.
- Godot writes the engine class of a node, never the `class_name` of its script (`SceneState::_parse_node`, `scene/resources/packed_scene.cpp`, 4.7-stable, lines 1052-1064; 4.8-stable, lines 1136-1148). `class = ["Player"]` flags no node that runs `player.gd`. The entry gives no warning, since it can match in a script.
- A subclass never matches its base: `CollisionObject2D` doesn't flag an `Area2D`, in a script or a scene.
- With no position filter, `class = ["*Spell"]` flags `Spell` in every position, so it can't ban `is *Spell` and keep `var ward: WardSpell`. Such a rule lists its classes. `class = ["Node"]` also flags each `Node` of a scene. A rule for scripts only sets `paths = ["app/**/*.gd"]`.

Known limits of `write`:

- An alias doesn't match: `var p = board.piles`, then `p.clear()`.
- The receiver's type is unknown, so `game.log.clear()` counts even when `log` is an object. `clear()` and `fill()` are the usual cases, on a `PopupMenu` or an `Image`.
- `Global.size.x = 3` writes `Global.size.x`, so a rule on `size` also lists `Global.size.*`.
- `get_items().append(x)` and `set_indexed()` don't match. Nor does a `set()` whose first argument is neither a literal name nor an integer literal, or a `set_deferred()` whose name isn't a literal.
- `set()` on a container reads as `Object.set` unless its first argument is an integer literal. So `board.piles.set(i, c)` writes nothing, and `board.piles.set("k", c)` writes `board.piles.k`, not `board.piles`.
- `board["stock"] = c` writes `board`, not `board.stock`.
- An entry with no dot, such as `face_up`, also matches a local variable of that name. Such a rule needs narrow `paths`.
- `$Board.stock = []` matches only through a leading `*.`, as for `call`.

Known limits of `var` and `load`:

- `var` flags a property that only computes a value, though it holds no state.
- A path the code builds (`load("res://icons/%s.png" % id)`, `load(path)`) doesn't match.
- A path that is only named doesn't match: a `"res://..."` string, an `@export_file` value, `ResourceLoader.exists()`. Neither does `extends "res://x.gd"`, which `forbidden-use` covers, nor `change_scene_to_file()`, which `call` covers.
- A load doesn't count for the files that lead to it. A script that loads a scene with a PNG isn't flagged for the PNG. The scene is, when `paths` covers it.
- gdarch doesn't know the uid of a `.tscn` or `.tres` that the top-level `exclude` removes, since it reads that uid in the file's header, nor the uid in a binary resource such as a `.res`. In a script, a `uid://` path to such a file matches nothing. An `[ext_resource]` with such a uid falls back to its `path`.

The `func` and `var` matchers and the `func` list of `[[require]]` (6.7) read declarations. Project rules don't match member access by name, other declarations, literal arguments (`has_feature("editor")`), substrings of identifiers, comparisons, dictionary literals or string contents. Checks like these go to a separate script.

### 6.2 Entries

Each matcher takes a non-empty list of entries. Case counts in every entry, as in GDScript. `*` matches zero or more characters, as in the path globs of the same file.

```toml
call = ["print", "Time.get_*", "Log.*", "get_tree().create_timer", "*.change_scene_to_file"]
emit = ["*.finished"]
class = ["Timer", "GameLog.Entry", "GameLog.*", "*Server2D"]
scene_property = ["pivot_offset", "theme_override_constants/separation", "shader_parameter/*"]
write = ["board.piles", "Global.*", "*.face_up"]
func = ["_input", "_*process"]
var = ["*"]
load = ["app/**/*.png", "art/"]
```

**`call` and `emit`.** An entry is a dotted chain written the way the code is. Its last segment is the callee (`call`) or the signal (`emit`), and the segments before it are the receiver chain.

- A receiver segment is a GDScript identifier. When the code calls it, the entry writes `()` after it, with no arguments: `get_tree().create_timer` matches `get_tree().create_timer(1.0)` whatever the arguments, and `get_tree.create_timer` matches only a property named `get_tree`. The last segment never takes `()`.
- `$Path`, `%Name`, subscripts (`a[0]`) and `super` can't be written as segments. Only a leading `*.` covers them.
- An entry with no dot (`print`) matches only a call with no written receiver.
- A leading `self.` in the code doesn't count: `self.foo()` is `foo()`, and `self.tween.finished.emit()` is `tween.finished.emit()`.
- The entry covers the whole receiver chain, not its end. `Time.get_ticks_msec` doesn't match `x.Time.get_ticks_msec()`, and `get_tree().create_timer` doesn't match `node.get_tree().create_timer()`.
- `*` inside a segment is a glob: `Time.get_*`, `Log.*`, `*.change_scene_to_*`. A leading `*.` matches any written receiver of one or more segments, of any form, and never a call with no receiver: `*.finished` flags `tween.finished.emit()` but not the class's own `finished.emit()`. A rule that wants both lists both: `call = ["play", "*.play"]`.
- An `emit` entry names the signal, not the `emit` method: `emit = ["*.finished"]` flags `tween.finished.emit()` and `tween.emit_signal("finished")`.

| Entry | Code | Matches |
|---|---|---|
| `print` | `self.print("x")` | yes |
| `print` | `logger.print("x")` | no |
| `*.create_timer` | `node.get_tree().create_timer(1)` | yes |
| `get_tree().create_timer` | `node.get_tree().create_timer(1)` | no |
| `*.finished` (`emit`) | `tween.emit_signal("finished")` | yes |
| `*.finished` (`emit`) | `finished.emit()` | no |
| `*.play` | `$Anim.play()` | yes |

**`class`.** A dotted chain as the code writes it, each segment a GDScript identifier: `Timer`, `GameLog.Entry` (an inner class), `GameLog.Kind` (an enum). `*` inside a segment is a glob: `*Spell`, `GameLog.*`. No `()` and no leading `*.`.

**`scene_property`.** The key as Godot stores it, with any quotes removed: `pivot_offset`, `theme_override_constants/separation`, `metadata/_tab_index`. Any character except whitespace. `*` is the only special character, and it matches across `/`: `shader_parameter/*`, `theme_override_*`. Godot writes a key without quotes unless it holds `=`, `"`, `;`, `[`, `]`, a space, a control character or a non-ASCII character (`String::property_name_encode`, `core/string/ustring.cpp`, 4.7-stable, lines 5053-5064; 4.8-stable, lines 5068-5079), so `/`, `:`, `.` and `-` appear in keys without quotes. A key with a space can't be written as an entry.

**`write`.** An entry takes the grammar of `call`, with the field as its last segment: `board.piles`, `get_tree().paused`, `*.face_up`. It covers the whole chain, without the indexes the code writes.

| Entry | Code | Matches |
|---|---|---|
| `board.piles` | `board.piles[1][0] = c` | yes |
| `board.piles` | `self.board.piles.append(c)` | yes |
| `board.piles` | `board.set("piles", c)` | yes |
| `board.piles` | `game.board.piles = []` | no |
| `Global.canvas` | `Global.canvas.a = 1` | no |
| `*.stock` | `$Board.stock = []` | yes |

**`func` and `var`.** The declared name, with `*` as a glob, as the `func` list of `[[require]]` (6.7). `var = ["*"]` forbids every member variable without `@export`, such as runtime state in a `Resource`.

**`load`.** A glob relative to the project root, with the syntax of `paths` (6.4): `app/**/*.png`. A folder stands for every file below it.

Config errors, in every matcher: a bare string instead of a list, an empty list, an empty entry, and `*` alone, except in `var`.

- `call`, `emit` and `write`: an empty segment (`Time..get`, `.print`, `print.`); a character other than identifier characters, `*` and `()`; arguments inside `()`; `()` on the last segment (`print()`); an entry that starts with `self.`, which could never match; `*.*`; `**`; a lone `*` mid-chain (`a.*.b`).
- `emit`: an entry that ends with `.emit`, with a message that says to write the signal.
- `class`: an empty segment (`GameLog..Entry`, `.Timer`, `Timer.`); a character other than identifier characters and `*`; `()` anywhere; a leading `*.`.
- `scene_property`: whitespace in the entry.
- `func` and `var`: a character other than identifier characters and `*`, and `**`.
- `load`: an absolute path, `res://`, `uid://` or `..`.

Config warnings (7.10):

- a duplicate entry in one list;
- a `class` entry without `*` that names no class of the target Godot version, no class `extension-classes` lists, no `class_name`, inner class or enum of the project and no node type of a scene the rule reads, or a `class` entry with `*` that matches none of them. gdarch knows no engine enums, so `Node.ProcessMode` gets this warning too. An entry with no dot that is the short name of a project inner class or enum (`Entry`, `Kind`) gets none, since it matches code the file writes. Like a port no script extends, the rule isn't wrong, it does nothing;
- a `class` entry that names an autoload, with its own message, which points to `forbidden-use`;
- a `load` entry that matches no file on disk, project file or not. It is no error, so a rule can forbid `app/**/*.exr` before the first one exists.

`call`, `emit`, `scene_property`, `write`, `func` and `var` entries get no name check. A typo such as `call = ["prnt"]` looks the same as a rule the project respects.

### 6.3 Violations

- One violation per occurrence, not one per line.
- The span follows 10.1: the whole call expression for `call` and `emit`, from the written receiver chain to the closing parenthesis, over several lines when the call is split; the whole written class name for `class` in a script, and the `[node]` header in a scene; the property from its key to the end of its value for `scene_property`; the declared name for `func` and `var`.
- For `write`, the span of an assignment is its target with the indexes, `board.piles[1][0]`, without the value, which can run over many lines. The span of a mutating call, `set()` or `set_deferred()` is the whole call.
- For `load`, the span in a script is the string literal, or the first name of the constant (`Library` in `load(Library.ICON_ADD)`). In a scene it is the `[ext_resource]` header, once per entry however many nodes use it.
- The message is the rule's `message`, then ``Matches `<entry>`.``, with the entry as written in the config:

```text
app/main.gd:12:10: error[main-owns-screen-swaps] Only Main swaps screens. Matches `*.change_scene_to_file`.
```

- A `load` message names the file before the entry, since a `uid://` or a constant doesn't show it:

```text
server/match.gd:8:20: error[no-art-in-server] The server loads no art. Loads `app/ui/card.png`. Matches `app/**/*.png`.
```

- One violation per matcher and occurrence. When several entries of one list match the same code (`Time.get_*` and `Time.get_ticks_msec`), the violation names the first matching entry in config order. Two matchers on the same code give two violations at their own spans: `class = ["Time"]` flags `Time`, and `call = ["Time.get_ticks_msec"]` flags the whole call.

The baseline key is the code rewritten as the narrowest entry that would match it, built from the syntax tree. The config entry that matched goes only in the message (9.2).

| Matcher | Code | Key |
|---|---|---|
| `call` | `self.get_tree().create_timer(1.0)` | `get_tree().create_timer` |
| `call` | `get_node("A").play()` | `get_node().play` |
| `call` | `$Anim.play()` | `$Anim.play` |
| `emit` | `tween.finished.emit()`, `tween.emit_signal("finished")` | `tween.finished` |
| `emit` | `self.finished.emit()` | `finished` |
| `class` | `var t: Timer` and `Timer.new()` in one file | `Timer`, count 2 |
| `class` | `GameLog.Kind.MOVE` | `GameLog.Kind` |
| `class` | `type="Timer"` on two nodes of one scene | `Timer`, count 2 |
| `scene_property` | `pivot_offset = Vector2(8, 8)` on two nodes of one scene | `pivot_offset`, count 2 |
| `write` | `self.board.piles[1][0] = c`, `board.piles.append(c)`, `board.set("piles", c)` | `board.piles` |
| `write` | `$Board.stock = []` | `$Board.stock` |
| `func` | `func _input(event):` in two inner classes of one file | `_input`, count 2 |
| `var` | `@onready var label = $Label` | `label` |
| `load` | `preload("res://app/ui/card.png")`, `load("uid://...")` of the same file | `app/ui/card.png` |

- `call` and `emit`: the receiver chain as written with a leading `self.` dropped, `()` kept on a called segment and arguments dropped in every segment. A receiver an entry can't write (`$Anim`, `%Name`, `a[0]`, `super`) stays as written, whitespace collapsed and comments dropped. An emit keys by the signal and its receiver chain, so both ways to emit give one key.
- `class`: the whole class name the matcher recognized, without the members after it and without its position. In a scene, the node's type, without its name or path.
- `scene_property`: the key alone, without the node path or the value, so renaming a node in the editor makes no entry stale.
- `write`: the written chain, by the rules of `call`, without indexes or parentheses.
- `func` and `var`: the declared name, without its inner class.
- `load`: the path of the file from the project root, so changing a path to a `uid://` changes no key.

Reformatting a call, changing an argument or editing the config entry (`Time.get_ticks_msec` to `Time.get_*`) changes no key. `get_node("A").play()` and `get_node("B").play()` share one key with a count of 2.

### 6.4 Fields

Unknown keys are config errors.

| Field | Required | Default | Config error when |
|---|---|---|---|
| `id` | yes | | not kebab-case, duplicates another project rule, or equals a built-in ID, `all` or `stale-baseline-entry` |
| `message` | yes | | empty or multi-line. No placeholders. |
| `paths` | no | every project file | empty, absolute, `res://`, `..`, or an entry matching no project file. When the entry matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files that none of the rule's matchers read (6.1), the error says which file types they read. |
| `exclude` | no | `[]` | same path errors as `paths`. An entry that removes nothing is a config warning. |
| `call` | no | | see 6.2 |
| `class` | no | | see 6.2 |
| `emit` | no | | see 6.2 |
| `scene_property` | no | | see 6.2 |
| `write` | no | | see 6.2 |
| `func` | no | | see 6.2 |
| `var` | no | | see 6.2 |
| `load` | no | | see 6.2 |

A table needs at least one matcher, and one with none is a config error. A table with several matchers flags what any of them finds:

```toml
[[forbid]]
id = "magik-reads-no-clock"
message = "Magik reads time from the game clock."
paths = ["app/magik/"]
call = ["Time.get_ticks_msec", "OS.get_ticks_usec"]
class = ["Timer"]
```

Paths are globs relative to the project root, and a directory stands for every file below it. `exclude` follows gitignore rules, so a bare `log.gd` matches that name in any folder. Project rules read only project files and never flag external files.

A `[[forbid]]` rule reads the same files as the built-in rules: the `.gd`, `.tscn` and `.tres` files that discovery keeps (2.3). It never reads a file that the top-level `exclude` removes, nor another text type such as `.po` or `project.godot`. If a rule read past them, the project would mean one set of files for the built-in rules and another for project rules, and `exclude` would no longer mean that gdarch leaves these files out. Checks across other text files are out of scope (1). A project that keeps conventions for its tests keeps `tests/` in the project, and can list it in `test-files` (7.2) so the built-in rules that don't suit a test skip it. A `[[require]]` rule reads the `.gd` files among them. A `[[companion]]` companion differs because gdarch only checks that it exists and never reads it (6.8).

### 6.5 Shared machinery

A project rule's ID works in `[rules]` level overrides and custom presets, like a built-in ID. It starts at `error` whatever the preset, and no project rule table has a `level` field. Suppressions and the baseline work on it unchanged: a `[[forbid]]` violation has a span, keyed by the code rewritten as an entry (6.3), a `[[require]]` violation has one too, keyed by the method or call that matched `when` (6.7), and a `[[companion]]` violation covers a file, keyed by the missing companion. `--statistics` counts every kind under `project rules`. If a later release adds a built-in with the same ID, the user renames their rule.

### 6.6 Example

```toml
[[forbid]]
id = "print-through-log"
message = "Every print() in app/ goes through Log."
paths = ["app/"]
exclude = ["log.gd"]
call = ["print", "print_rich"]

[[forbid]]
id = "no-manual-tween-finished"
message = "Only a Tween emits its finished signal."
emit = ["*.finished"]

[[forbid]]
id = "no-hardcoded-pivot"
message = "Set pivots in code from the size."
scene_property = ["pivot_offset"]
```

teklondike's 31 forbid rules in `scripts/archlint.toml` are a test corpus, not a spec. The checks the matchers can't express stay in its archlint script.

### 6.7 `[[require]]`

A `[[require]]` rule says that a script which declares or calls one thing also calls another.

```toml
[[require]]
id = "process-has-off-switch"
message = "A script with _process() also calls set_process()."
paths = ["app/"]
when = { func = ["_process"] }
call = ["set_process"]

[[require]]
id = "thread-is-joined"
message = "A script that creates a Thread also joins one."
paths = ["app/"]
when = { call = ["Thread.new"] }
call = ["*.wait_to_finish"]
```

Unknown keys are config errors.

| Field | Required | Meaning | Config error when |
|---|---|---|---|
| `id`, `message` | yes | as in `[[forbid]]` | as in `[[forbid]]` |
| `paths`, `exclude` | no | as in `[[forbid]]`. The rule reads only `.gd` files. | as in `[[forbid]]` |
| `when` | yes | what a script holds for the rule to apply to it: a table with one key, `func` or `call` | has no key or both, or a wrong entry |
| `call` | yes | the calls that satisfy the rule. One is enough. | a wrong entry (6.2) |

- A `func` entry is a method name, with `*` as a glob: `_process`, `_*process`. It matches a `func` or `static func` declaration, in an inner class too. A character other than identifier characters and `*`, `**` and a lone `*` are config errors.
- Both `call` lists take the entries of 6.2, with the same config errors. A repeated entry in any list is a config warning.
- A script that doesn't parse gets no violation, since the parser may have lost the call. The parse warning still shows (3.1).
- The scope is the file. A call in any class of the file satisfies the rule, wherever the declaration or call that matched `when` sits.

There is one violation per script, at the first declaration or call in the file that matches `when`: over the method's name for `func`, over the whole call for `call`. The message is the rule's `message`, then ``Matches `<when entry>`, with no call to `<call entry>`.`` The `when` entry is the one that matched. Several `call` entries each take backticks and are joined by "or": ``with no call to `set_process` or `*.set_process`.`` The baseline key is the method's name, or the call rewritten as an entry (6.3).

```text
app/ui/dial.gd:8:6: error[process-has-off-switch] A script with _process() also calls set_process(). Matches `_process`, with no call to `set_process`.
```

Known limits, all from matching what the code writes:

- The rule checks that the call exists, not that it is in the right place. A `set_process(true)` alone passes.
- `wait_to_finish()` on another thread of the same file passes.
- A call in a base class or in another file doesn't count, nor does a method named without a call (`hidden.connect(set_process)`).

No built-in rule asks for `set_process()`: of the 52 scripts with a `_process()` in the public corpora, 36 never call it, and gdarch can't tell which of them have work on every frame.

### 6.8 `[[companion]]`

A `[[companion]]` rule says that each source file has a companion file or folder. It doesn't check what a file contains.

```toml
[[companion]]
id = "tests-mirror-app"
message = "tests/ mirrors app/."
glob = "app/*/*.gd"
companion = "tests/{1}/"

[[companion]]
id = "suite-per-game-script"
message = "One suite per script in app/game/."
glob = "app/game/*.gd"
exclude = ["app/game/rule.gd"]
companion = "tests/game/test_{1}.gd"
```

Unknown keys are config errors. There is no matcher field.

| Field | Required | Meaning | Config error when |
|---|---|---|---|
| `id` | yes | as in `[[forbid]]` | as in `[[forbid]]` |
| `message` | yes | as in `[[forbid]]` | as in `[[forbid]]` |
| `glob` | yes | the source files: one glob, `*` matches within a segment and `**` at any depth | matches no project file, uses `?`, `[...]` or `{...}`, has a `**` that isn't a whole segment, or is absolute, `res://` or has `..`. When `glob` matches files that the top-level `exclude` or a `.gdignore` removes, the error says so. When it matches only files of other types, the error says it matches no `.gd`, `.tscn` or `.tres` file. When it matches only external files, the error says gdarch never flags them, and when it also matches removed files, the error names those instead. |
| `exclude` | no | as in `[[forbid]]` | as in `[[forbid]]` |
| `companion` | yes | the path each source needs. `{n}` is the text the n-th wildcard of `glob` matched, from 1. A trailing `/` means a folder. | names `{0}` or an `{n}` past the last wildcard, or is absolute, `res://` or has `..` |

- Sources are project files: `glob` matches only files the top-level `exclude` keeps, since excluded files get no violations (7.2), and never an external file.
- A companion with no `{n}` is allowed. `{` around anything but digits is text.
- An empty `**` match removes its slash: `app/**/*.gd` on `app/x.gd` gives `{1}` = `""`, and `tests/{1}/test_{2}.gd` becomes `tests/test_x.gd`.

A companion is any file, of any type, at that path inside the project folder, as the discovery walk from the project root finds it. The top-level `exclude` and `.gdignore` don't hide a companion: teklondike excludes `tests/` and must still pass. Files inside a nested project (a subfolder with its own `project.godot`) and dot-named entries don't count. A folder companion needs at least one file below it, because git doesn't track an empty folder. `companion` can't leave the project, and the `{n}` values come from project paths.

There is one file-level violation per missing companion, at the first source in sort order that needs it: ten files in `app/card/` with no `tests/card/` give one violation. The message is the rule's `message`, then ``Missing `<companion>`.``:

```text
app/ui/hud.gd: error[tests-mirror-app] tests/ mirrors app/. Missing `tests/ui/`.
```

Up to 0.4.1 this table was `[[require]]`. A `[[require]]` table with `glob` or `companion` and no `when` is a config error at its header that says to rename it:

```text
error: gdarch.toml:180:1: tests-mirror-app: `[[require]]` with `glob` and `companion` is now `[[companion]]`. Rename the table header. Its fields don't change.
```

## 7. Configuration

### 7.1 The file

- One `gdarch.toml` next to `project.godot`. `--config <path>` replaces that location, and a relative `--config` resolves from the cwd. gdarch doesn't search parent folders for config, merge several files or let a config extend another file.
- With no file, gdarch runs `recommended` with default settings.
- Every path in the config is a glob relative to the project root, and a directory stands for every file below it. `res://` is a config error.
- Unknown keys are config errors (exit 2).
- Output format isn't a config key, because output belongs to the run.

### 7.2 Top-level keys

| Key | Meaning |
|---|---|
| `preset` | one preset name: `recommended`, `strict` or a custom one. Not a list. |
| `exclude` | gitignore patterns that remove files from the project. They aren't vertices, get no violations, and dependencies into them aren't counted. Applies on top of `.gdignore`. `addons/` stays external without it. Project rules don't read these files either (6.4). |
| `extension-classes` | the class names a GDExtension library registers, which gdarch can't read from the compiled library. A listed name resolves like an engine class with no known members (4.4), and counts as a class name for the `class` entries of `[[forbid]]`, in scripts too (6.1). An extension class that isn't listed matches them only in scenes. An entry that isn't a GDScript identifier is a config error. A dump made in the project fills the list: `jq -r '.classes[] \| select(.api_type == "extension") \| .name' extension_api.json`. |
| `wiring-scripts` | project-relative globs of the scripts that create the project's objects and pass them to the code that uses them, such as `["main.gd"]`, anchored at the project root. `port-only-use` lets them name adapters, except as the type of a member variable, a parameter, a return value or an existing value, and `overloaded-script` doesn't flag them. A glob that matches no file, or a file that isn't `.gd`, is a config error. |
| `test-files` | project-relative globs of the test files, helpers included, such as `["tests"]`, anchored at the project root. `unused-file` doesn't count one as a user. `foreign-node-access`, `long-node-path`, `node-search`, `overloaded-script`, `port-only-use`, `private-member-access`, `public-interface` and `unused-file` report no violation on one. `member-by-name` reports none on a name that starts with `_`. These exemptions are fixed, not a setting. Every other rule treats a test file like any project file, `[[forbid]]`, `[[require]]` and `[[companion]]` included. A glob that matches no project file is a config error. |
| `[presets.<name>]` | a custom preset, see 7.3 |
| `[rules]` | rule entries keyed by rule ID, built-in or project |
| `[[forbid]]` | a project rule, see 6 |
| `[[require]]` | a project rule that needs a call, see 6.7 |
| `[[companion]]` | a project rule that needs a companion file, see 6.8 |

### 7.3 Presets

`[presets.<name>]` has an optional `extends = "<preset>"` (single inheritance) and rule entries in the same form as `[rules]`. A custom preset can't be named `recommended` or `strict`. Presets never merge with each other.

### 7.4 Rule entries

```toml
[rules]
signal-by-name = "warn"                                   # level only
overloaded-script = { min-lines = 400 }                   # settings only, level from the preset
public-interface = { level = "error", max-methods = 30, exclude = ["app/log"] }
```

- An entry is a level string or a table of `level` and the rule's settings.
- A threshold key is named after the threshold (`max`, `max-methods`), never a generic `threshold`.
- A rule not in the chosen preset is `off` unless `[rules]` sets it. Project rules start at `error`.

### 7.5 Merge order

Each field is resolved on its own, and a later step wins:

1. the rule's built-in default;
2. the parent of a custom preset (`extends`), recursively;
3. the chosen preset;
4. `[rules]`;
5. `check`'s `--error`, `--warn` and `--ignore` flags (11), in command-line order.

A list replaces the earlier list and never appends to it. The flags set a rule's level only, never its settings. Each takes a built-in or project rule ID, or `all` for every rule, rules at `off` included, and the last flag for a rule wins: `--ignore all --error overloaded-script` runs only `overloaded-script`. An ID that names no rule exits 2, as an unknown ID in `[rules]` does, so `all` can't be a project rule's ID. A rule that config turns on and a flag turns off gets no config warning for its settings (7.10), its allows stay quiet (8.3), and its baseline entries aren't stale (9.4).

Example: `strict` sets `overloaded-script` to `warn`, `[presets.mine]` extends it with `min-lines = 400`, and `[rules]` sets `overloaded-script = "error"`. The result is `error` with `min-lines = 400`.

### 7.6 Layers

Layers are a setting of `layer-dependency`, an ordered list from top to bottom:

```toml
[[rules.layer-dependency.layers]]
name = "board"
paths = ["app/game", "app/magik", "app/hud"]

[[rules.layer-dependency.layers]]
name = "model"
paths = ["app/solver", "app/rules", "app/referee", "app/leaderboard"]

[[rules.layer-dependency.layers]]
name = "base"
paths = ["app/log", "app/card", "app/pile", "app/ui", "app/board"]
```

- A file in a layer may depend on files in the same layer and in any layer listed after it. A dependency to a layer listed before it is a violation.
- Layers have no exception setting. A dependency up means the layers are in the wrong order or two layers form a cycle, so the fix is to reorder the layers or break the cycle. Known debt goes in the baseline or in per-rule `exclude`, and a deliberate exception gets an inline allow with its reason.
- A file in no layer is unrestricted, and paths through unlayered files aren't followed.
- When two layers' paths match a file, the deepest match wins. Two matches at the same depth are a config error.
- A layer is ordinary by default: its files may depend on each other, and a cycle between its folders still fails `folder-cycle`. To order folders inside a tier, give each folder its own layer.
- `independent = true` makes the layer's items independent: no layer item may depend on another item of the same layer. Items may still depend on the layers listed after them. A single independent layer gives independence with no order.
- Layer items of an independent layer:
  - each `paths` entry is one item. Messages name the two files and the layer, as in 5.3;
  - an entry whose last segment is a glob gives one item per match. `app/features/*/` gives one item per folder, following the gitignore rule for a trailing slash, and loose files next to those folders stay out of the layer. `app/features/*` also makes each loose file an item.

```toml
[[rules.layer-dependency.layers]]
name = "features"
paths = ["app/features/*/"]
independent = true

[[rules.layer-dependency.layers]]
name = "shared"
paths = ["app/shared"]
```

- Config errors: a layer name that isn't kebab-case or isn't unique, a layer with no `paths`, a path that matches no project file, and an independent layer whose entries give fewer than two items.

### 7.7 Ports

`[rules.port-only-use] ports = [...]` lists the port scripts by project-relative glob, such as `"app/storage/storage.gd"` or `"ports/*.gd"`. The top-level `wiring-scripts` (7.2) lists the scripts that choose adapters, such as `"main.gd"`: they create adapters and hand them to the code that uses them, so they may name adapters. They type what they keep with the port. An adapter in the type of a member variable, a parameter or a return value is a violation there too, and so is getting the adapter back from a value with `is`, `as` or a typed local variable. With no `wiring-scripts`, only scenes, resources and autoloads choose adapters, since `instantiate()` calls `_init()` with no arguments and a scene sets an adapter on an `@export` variable instead. A test file (7.2) may name adapters too. Both are anchored at the project root. A glob that matches no file, or matches a file that isn't `.gd`, is a config error. A port that no script extends is a config warning.

### 7.8 Protected files

`protected-use` takes a list of entries. Each has two required fields: `paths`, the protected files, and `allow`, the files that may depend on them besides the protected files themselves. `allow = []` makes the files private to their own entry.

```toml
[[rules.protected-use.protected]]
paths = ["addons/fmod"]
allow = ["app/audio"]

[[rules.protected-use.protected]]
paths = ["app/magik/internal"]
allow = ["app/magik"]
```

Config errors: an entry with no `paths`, a `paths` or `allow` entry that matches no project file, and an `allow` entry inside its own entry's `paths`, where every file or folder it matches is protected.

### 7.9 Forbidden uses

`forbidden-use` takes a list of entries. Each has two required fields: `from`, the files that depend, and `to`, the files they may not use.

```toml
[[rules.forbidden-use.forbidden]]
from = ["app/rules"]
to = ["app/ui"]
```

Config errors: an entry with an empty `from` or `to`, a `from` or `to` entry that matches no project file, and a project file that the `from` and the `to` of one entry both match. An entry that flags nothing gives no config warning, since finding no such dependency is the expected case. Since `from` and `to` may not overlap, `from = ["app"]` with `to = ["app/ui"]` is an error. `layer-dependency` keeps the rest of a folder from using a subfolder, because a file sits in the layer of its deepest match there (7.6).

### 7.10 Config warnings

Config warnings print on stderr like parse warnings. They aren't violations, they don't change the exit code, they never go into the baseline, and in `json` they go in the `warnings` list. The first ten below always show, even with a focus or `--quiet`. Unused allows and unused per-rule `exclude` entries follow the focus (see [11](#11-command-line-interface)).

- a setting on a rule that resolves to `off`, unless only a `check` level flag turns it off (7.5);
- a `protected-use` `allow` entry that no dependency into its protected files uses in this run;
- a port that no script extends;
- a top-level `exclude` entry that removes nothing;
- a project rule's `exclude` entry that removes nothing;
- a duplicate entry in one `[[forbid]]` or `[[require]]` matcher list (6.2, 6.7);
- a `class` entry that names no class, or names an autoload (6.2);
- a `load` entry that matches no file on disk (6.2);
- `project.godot` targets a Godot version older than the oldest supported one (2.4);
- `project.godot` targets a Godot version newer than the newest supported one (2.4);
- an unused inline allow or a per-rule `exclude` entry that excludes no violation (see [8.3](#83-unused-allows-and-entries)).

## 8. Suppressions and exclusions

### 8.1 Inline allows (`.gd` only)

```gdscript
# gdarch:allow foreign-node-access, private-member-access -- the HUD owns this panel until the split
var label := hud._title_label

var p := get_parent()  # gdarch:allow upward-node-access -- tool script, runs in the editor only
```

- Syntax: `# gdarch:allow <id>[, <id>...] -- <reason>`. Several IDs share one reason. Only `#` comments count, and a `##` doc comment is never a suppression. A comment whose text, after the `#` and any spaces, starts with `gdarch:allow` is an allow, and one that doesn't follow the syntax is malformed.
- On its own line, an allow covers the next line that holds code, past blank and comment lines. At the end of a line, it covers that line.
- An allow in the file's header covers that file's file-level violations (`overloaded-script`, `public-interface`, `script-inheritance-depth`). The header is the comment lines before the first code line. An allow on a code line never covers a file-level violation.
- A missing or empty reason, an unknown rule ID or a malformed `gdarch:allow` gives a warning at the comment, or at the ID, and the check goes on, as ruff warns on a bad `# noqa` code (checked with ruff 0.14.0). A malformed allow covers nothing. An unknown ID covers nothing, and the comment's other IDs still apply. These warnings cover the whole project, whatever the focus.
- `.tscn`, `.tres` and `project.godot` have no inline allows, because Godot 4.7.2 drops comments when it saves text resources (tested headless with `ResourceSaver.save`). A `;` comment in them that looks like an allow is ignored with no warning.
- Tangles have no line, so they have no inline allow.

### 8.2 Per-rule `exclude`

```toml
[rules]
public-interface = { exclude = ["app/log"] }
folder-cycle = { exclude = ["app/magik"] }
dependency-cycle = { exclude = ["app/magik"] }
```

- Every rule, built-in or project, has an `exclude` list of project-relative globs, where a directory stands for every file below it. It follows the merge order, and lists replace.
- The rule still sees excluded files, so their dependencies still count for other files. It just reports no violation on them. So `unused-file` still counts an excluded test as a user, and doesn't count one that `test-files` lists (7.2). A project that wants no violation on its tests from a rule that `test-files` leaves on, such as `static-var`, uses that rule's `exclude`.
- A violation is excluded only when every path it names matches. Related locations aren't named paths. A `dependency-cycle` or `class-ref-cycle` violation names all member files, and a `folder-cycle` violation names all member folder groups, where a group matches when every project file in it matches. So `exclude` accepts a whole tangle or nothing, and `dependency-cycle = { exclude = ["app/magik"] }` accepts cycles that stay inside `magik` while one reaching outside still fails.
- There is no reason field. A TOML comment does that job.
- `exclude` is permanent acceptance. The baseline is for existing debt that should shrink.
- `exempt` is different. On `overloaded-script`, matching targets aren't counted. On `dependency-cycle` and `class-ref-cycle`, the rule drops the dependencies of matching files before it finds tangles (5.3).

### 8.3 Unused allows and entries

- An allow that covers no violation, or a per-rule `exclude` entry that excludes no violation, gives a config warning. Each ID of an allow counts on its own, and the warning names the ID.
- With a focus, an unused allow warns when its script is inside the focus, and an unused `exclude` entry when it matches a project file inside the focus.
- The engine never reads allows in external files, since it drops their violations first.
- No warning when the rule resolves to `off`, so switching from `strict` to `recommended` doesn't flood the output.

### 8.4 Order

After all rules run, the engine:

1. drops violations in external files;
2. applies per-rule `exclude`;
3. applies inline allows. An allow in a file that `exclude` already covers is unused and warns;
4. applies the baseline.

Suppressed and excluded violations don't appear in any output and never go into the baseline.

## 9. The baseline

### 9.1 File

`gdarch-baseline.json` sits next to the config file the run uses, or next to `project.godot` when there is no config file. The name is fixed, with no config key. A missing file means an empty baseline. It has no committed schema.

```json
{
  "tool": "gdarch",
  "baseline_version": 1,
  "entries": [
    { "rule": "foreign-node-access", "path": "app/ui/alert.gd", "key": "$Hud.get_node(\"Label\")", "count": 2 },
    { "rule": "public-interface", "path": "app/game/game.gd", "key": "methods", "value": 53 }
  ]
}
```

- Pretty-printed, entries sorted by rule, path and key, so a rerun with no change writes the same bytes.
- A malformed file, an unknown field or an unknown `baseline_version` is a config error (exit 2).

### 9.2 Entries and keys

An entry is `rule` + `path` + `key` + `count`, or `value` for threshold rules. The key is a stable text the rule defines and documents on its page, never a line number or a hash. Section 5.3 lists each rule's key. The general pattern:

- dependency rules: the target file;
- node-access rules: the call as written, whitespace collapsed;
- signal rules: the signal name;
- `[[forbid]]`: the code rewritten as an entry (6.3);
- `[[require]]`: the method or call that matched `when` (6.7);
- `[[companion]]`: the missing companion;
- `dependency-cycle`, `class-ref-cycle` and `folder-cycle`: one entry per inner file pair, `path` the from-file and `key` the to-file.

A run groups its violations by rule, path and key. If it finds more than the count allows, it reports every occurrence of that key, and the message ends with `(baseline allows 2, found 3)`, or `(baseline allows 50, measured 53)` for a threshold rule. A stale entry uses the same wording. A violation with several keys, like a tangle, is baselined only when every key is.

An entry names no matcher, so in a `[[forbid]]` rule with `call = ["finished"]` and `emit = ["finished"]`, `finished()` and `finished.emit()` share the key `finished` and one count. So do `func = ["_input"]` and `call = ["_input"]`. This is a known limit. A matcher prefix in the key (`emit:finished`) can come later if a rule needs it, and only that rule's entries would go stale.

### 9.3 Threshold rules

`overloaded-script`, `public-interface`, `script-inheritance-depth` and `scene-inheritance-depth` store `value`. When the measured value goes above the stored value, the run reports the violation again, and fails only if the rule is at `error` (10.4). A value at or below it is accepted, even when it's still over the threshold. This is how per-file caps that only go down work, since the config has none.

### 9.4 Stale entries

An entry is **stale** when it matches nothing, or allows more than the run finds (a lower count, or a measured value below the stored one). These are stale too: an entry whose rule is `off` (unless config turns it on and only `check --ignore` turns it off, 7.5) or no longer exists, an entry whose file is now excluded, and an entry whose violation is now suppressed.

A stale entry fails the run with exit 1, so a fix also shrinks the baseline. Known cost: turning a rule off for a while drops its entries.

### 9.5 Levels

The baseline records warn-level violations too, and matching ignores the level. Raising a rule from `warn` to `error` doesn't break a baselined project.

### 9.6 The `baseline` command

- With no baseline file, it writes every current violation.
- With a file, it only removes stale entries and lowers counts and values. `--add` also adds new entries.
- `--add` also raises a count or value that grew. Without `--add`, the excess stays out of the file and every run keeps reporting it.
- Without `--add` and with new violations, it prints one summary line to stderr: `2 entries removed, 1 lowered, 3 new violations not added. Run `gdarch baseline --add` to add them.`
- It first prints the run's warnings on stderr, as `check` does, so a bad `gdarch:allow` that hides nothing can't get its violation recorded unseen.
- It prints `Wrote gdarch-baseline.json: +N added, -M removed` to stderr, where `added` counts new and raised entries, exits 0 when it writes the file, and exits 2 on a config error. A malformed file stays as it is.

Accepted cost: moving or renaming a file churns its entries.

## 10. Output formats and exit codes

### 10.1 Formats

`--format concise|regular|full|json|github|sarif`, default `regular`. The output goes to stdout. Parse warnings, config warnings and config errors go to stderr. A warning that carries a project path, such as a parse, `gdarch:allow` or duplicate warning, prints it with the project root as seen from the cwd before it, as the text formats do. `json` and `sarif` keep project paths.

`-o <file>` (`--output-file`) writes the output to the file in the `--format` format, without color, and replaces a file already there. In the text formats the file holds the same text stdout would get, so it also ends with the summary lines. stdout then gets only the summary lines below, with the rule line and the stale entry line when they apply, so a CI step can keep `json` on disk and a readable summary in its log. `-o` takes no second format for stdout, as in ruff and eslint. A file that can't be written exits 2 after the warnings, with nothing on stdout.

`-q` (`--quiet`) leaves the summary lines out of stdout, as ruff's `-q` does. The rule line and the stale entry line go with them. Every violation and stale entry still prints, `warn` level included, unlike eslint's `--quiet`. stderr keeps every warning, since a warning says gdarch couldn't read something. `json` keeps its whole document, `summary` included, and `sarif` its whole log. With `-o`, stdout gets nothing and the file still ends with the summary lines. In the text formats, a run with nothing to report prints nothing on stdout. The exit code doesn't change.

`--statistics` replaces the violations and stale entries with their counts, as ruff's `--statistics` does, in four tables: `Rules`, `Files`, `Families` and `Levels`, separated by a blank line, then after another blank line a `Total` line: the word `Total`, two spaces and the number of counted items. Each line is a count right-aligned to the width of the total, two spaces, and the rule ID, the path from the cwd, the family name or the level as the text formats print it. Each table lists the highest count first, then by name. It counts what the report would list: the violations `--min-level` shows, then each stale entry under the rule `stale-baseline-entry` and the family `baseline`. A project rule's violations fall under the family `project rules`. Baselined violations don't count. The summary lines, the rule line and the stale entry line follow as usual, `-q` drops them, and `-o` writes the tables to the file. `concise`, `regular` and `full` print the same tables, and `github` prints them without color, escapes each path as its annotations do, and still writes the parse warning annotations after the tables. `json` and `sarif` have no statistics form, so `--format json --statistics` and `--format sarif --statistics` exit 2. The exit code doesn't change.

A message describes the problem at its location and never restates the path the header opens with, since every format prints that path next to it. A cycle's chain is the exception, since it starts and ends at that path.

- **`concise`:** one line per violation, the header line `regular` prints, with nothing below it.
- **`regular`:** a header line per violation, `path:line:col: error[rule-id] message`, with `related` entries on indented lines below. A tangle prints one shortest cycle and a count of the rest instead (see 5.3). A threshold violation prints its first 3 related entries and a count of the rest (see 5.3). A violation with a line has a span, which holds its 1-based start line and character column and its end. The end sits one character past the token, as ruff's `end_location` does. In a script it is the token or expression the rule flags, such as the whole `get_node("..")` or the name a `static var` declares. In a `.tscn`, `.tres` or `project.godot` file it is the whole entry: a section header from `[` to `]`, or a property from its key to the end of its value. A tangle or a whole-file violation has no line and prints `path: error[rule-id] message`. Text formats print `error` and `warning`. After the violations, each stale entry prints `path: error[stale-baseline-entry] message`. The message names the entry's rule and key, the key left out when it is the rule ID, then `matches no violation` or what it allows and what the run found: `` `node-search` `find_child("Enemy")`: baseline allows 2, found 1 ``.
- **`full`:** rustc-style snippets with carets, rendered with `annotate-snippets`. The caret underlines the span, over several lines when the span has several. Every violation and stale entry starts with `error[rule-id]: message` and a `-->` line. One with no snippet, because it has no line or its file isn't read, has no gutter. A tangle then prints every inner dependency (see 5.3), the ones on the cycle the message names first and in its order. A built-in's violation ends with `help:` and its rule's `help`, a one-line fix, as ruff does. A project rule and a stale entry have no help line.
- **`json`:** one pretty-printed document (10.3).
- **`github`:** `error` becomes `::error` and `warn` becomes `::warning`. A violation with a span sends `line=`, `col=`, `endLine=` and `endColumn=`, as ruff does, and one with no line sends only `file=`. `title=` holds `gdarch (rule-id)`, and the message ends with `docs_url`, except for a project rule, which has none. `related` entries are extra lines (`%0A`) in the same annotation, so they don't use up GitHub's 10 error and 10 warning annotations per step. Parse warnings become `::warning`. A stale entry becomes `::error file=<path>,title=gdarch (stale-baseline-entry)::...` with no line, its message ending with `Run gdarch baseline to drop or lower the entry`. The same two summary lines follow, without color.
- **`sarif`:** one pretty-printed SARIF 2.1.0 log for GitHub code scanning, with one run and no summary lines. It holds no run time, so a run prints the same bytes every time. `tool.driver.rules` lists each rule a result names, sorted by ID, with its summary as `shortDescription` and `fullDescription`, its help as `help`, and `docs_url` as `helpUri`. A project rule has no summary, help or page, so its texts are its `message` and it has no `helpUri`. Each result has `ruleId`, `ruleIndex`, `level` (`error` or `warning`), the message, and one location: the path relative to the cwd, as `github` prints it, percent-encoded as a URI, and a region. When that path is absolute, as when the cwd shares no prefix with the project root, such as on another Windows drive, the location is an absolute `file:` URI, which GitHub resolves against the checkout. A violation with a span sends its four numbers. One with no line points at line 1, since GitHub requires a start line. The run sets `columnKind` to `unicodeCodePoints`, since gdarch counts columns in characters. `related` entries become `relatedLocations`, numbered from 1, each with its line and its text as `regular` prints it. Baselined violations stay out, as in the text formats. A stale entry becomes a result under the rule `stale-baseline-entry` with no line, whose summary is `A baseline entry that matches no violation or allows more than found` and whose help is `Run gdarch baseline to drop or lower the entry`, the line `github` ends a stale annotation with. A `folder-cycle` result's path is a folder group, which GitHub can't show, so its location is the file and line of its first related entry. It keeps its related locations. Parse warnings go only to stderr. gdarch sends no `partialFingerprints`, since GitHub's `upload-sarif` action computes them.

Without `-q`, the text formats end with one blank line, then two summary lines, and `concise`, `regular` and `full` add a third line when they show a violation (below):

```
Checked 41 files (30 gd, 8 tscn, 3 tres) in 0.12s, 1 unparsed, 7 references not resolved, listed in --format json
Found 3 errors and 1 warning, and the baseline accepted 40 violations
```

- The `Checked` line leaves out a file kind, `unparsed` or the unresolved count when its count is 0. The unresolved count reads `N references not resolved, listed in --format json`, since only `json` lists them. With 0 files it reads `Checked 0 files in 0.01s`, and stderr warns `warning: <absolute root> holds no .gd, .tscn or .tres file`, which `json` lists in `warnings` too. The exit code doesn't change.
- The time is wall-clock, from the start of `check` to the end of reporting. Under 1 second it has two decimals (`0.12s`), above it one (`3.4s`). A time that would round to `1.00s` prints `1.0s`.
- The `Found` line lists only the nonzero counts, in the singular at 1: `Found 1 warning`. Stale entries come last, in the error style: `Found 2 errors, 1 warning and 1 stale baseline entry`. The counts take in the errors and warnings outside the baseline, hidden ones included. With no errors, warnings or stale entries it reads `All checks passed`. `, and the baseline accepted N violations` follows either one when N is above 0.

The third line tells the reader how to open the page of each built-in rule shown. With one rule it gives the full command, and with several it names them, sorted and once each. Project rules have no page, so the line leaves them out. `json` and `github` give `docs_url` instead.

```
Read the rule with gdarch rule dependency-cycle
Read a rule with gdarch rule <id>: dependency-cycle, overloaded-script
```

When they show a stale entry, a last line follows: `Run gdarch baseline to drop or lower the stale entries`, or `the stale entry` for one.

Text formats and `sarif` hide baselined violations. Color follows `--color <auto|always|never>` on `check` and `rule`, default `auto`. `auto` follows anstream's defaults: on for a terminal that supports it, off when piped, when `NO_COLOR` is set or when `TERM=dumb`, and on under `CLICOLOR_FORCE`. `NO_COLOR` wins over `CLICOLOR_FORCE`. `always` and `never` ignore the environment, as eslint's `--color` and `--no-color` do. The flag sets anstream's global choice, so the warnings and errors on stderr follow it too. `-o` still writes its file without color. Without color the text keeps the same spacing. `json`, `github` and `sarif` never use color.

The text formats and the warnings on stderr write each control character in a violation's rule, path, message, members and related entries, and in a warning, as its Rust escape: `\u{1b}` for ESC, `\n` for a newline. Control characters are C0, DEL and C1, as `char::is_control` defines them. A checked project then can't send the terminal an escape sequence or start a fake violation line. `json` and `sarif` keep the text as it is, since JSON escapes it. Errors escape control characters in each line and keep their line breaks, since a config error spans several lines. `full` snippet lines keep their source text. annotate-snippets shows C0 and DEL there as control pictures, such as `␛` for ESC, and `full` replaces each C1 character with U+FFFD. A path that holds a control character shows no snippet in `full`.

Spacing: `concise` and `regular` put no blank line between violations, and `full` puts one between them. One blank line goes before the summary. There is no spinner or progress bar.

The palette uses only the 16 basic ANSI colors, bold and dim. `src/output/style.rs` defines it:

| Part | Style |
|---|---|
| The path in a violation's first line | bold |
| The colons in `path:line:col:`, also on related lines | cyan |
| The line and column numbers, the message, a related line's paths | plain |
| `error[rule-id]` | bold bright red |
| `warning[rule-id]` | bold bright yellow |
| The `->` arrow and the `(kind)` on related lines, and the `... N more` line | dim |
| `Checked` and `All checks passed` | bold green |
| `N unparsed` and `N references not resolved, ...` | yellow |
| The error count and word on the `Found` line | bold bright red |
| The warning count and word on the `Found` line | bold bright yellow |
| `, and the baseline accepted N violations` | dim |
| The `Run gdarch baseline` line | dim |
| The `Read a rule` line | dim |

`full` keeps annotate-snippets' layout and its other styles. Its level words and rule IDs take the styles above, and its gutter and `-->` arrow are cyan. On stderr, warnings start with `warning:` in bold bright yellow and errors with `error:` in bold bright red. A command that writes a file prints a status line that starts with its verb in bold green: `Wrote gdarch.toml`.

### 10.2 Paths

Every format prints paths with `/` and no `res://`. `concise`, `regular`, `full`, `github` and `sarif` print each path the header, a related line or a snippet shows relative to the cwd, so a terminal or editor can open it, as ruff does. `github` and `sarif` need that too, because GitHub needs repo-relative paths and in Actions the cwd is the checkout. `json`, the baseline and every message keep paths relative to the project root, so they don't change with the cwd. A folder group uses its folder's path, and `.` for the root's own files, except where `sarif` points a `folder-cycle` result at a file.

### 10.3 JSON

```json
{
  "tool": "gdarch", "version": "0.6.0", "schema_version": 3,
  "godot": { "version": "4.7", "declared": "4.6" },
  "summary": { "errors": 3, "warnings": 2, "hidden": 0, "baselined": 40, "files": 41, "gd": 30, "tscn": 8, "tres": 3,
               "unparsed": 1, "unresolved": 7 },
  "violations": [
    { "rule": "…", "level": "error", "path": "…", "line": 12, "column": 5,
      "message": "…", "docs_url": "…", "help": "…", "keys": [ { "path": "…", "key": "…" } ], "baselined": false,
      "related": [ { "path": "…", "line": 3, "target": "…", "mechanism": "preload" },
                   { "path": "…", "line": 3, "note": "…" } ] }
  ],
  "rules": { "folder-cycle": { "title": "Folders that depend on each other", "problem": "…" } },
  "stale": [ { "rule": "…", "path": "…", "key": "…", "count": 2 },
             { "rule": "…", "path": "…", "key": "…", "value": 53 } ],
  "warnings": [ { "path": "…", "line": 2, "column": 12, "message": "…" } ],
  "parse_warnings": [ { "path": "…", "line": 3, "column": 1, "message": "…" } ],
  "unresolved": [ { "path": "…", "line": 9, "mechanism": "class-ref", "target": "Health" } ]
}
```

- `godot.version` is the target Godot version of the run (2.4). `godot.declared` is the `config/features` entry the version came from, as written, or `null` when the key is missing or holds no `X.Y` entry. `--godot-version` doesn't change `declared`.
- `gd`, `tscn` and `tres` count the files of each kind and add up to `files`. The summary holds no run time, so the document stays deterministic (12.6).
- `line` and `column` are 1-based and left out, not `null`, when the violation has none.
- `message` is written per violation and names the real files, layers and members involved.
- `docs_url` is the rule's page, which lists its sources. Sources aren't copied into the record. A project rule has no page, so its records leave `docs_url` out.
- `help` is the rule's one-line fix, the line `full` prints. A project rule has none, so its records leave `help` out.
- `json` keeps baselined violations, marked `baselined: true`. `summary.errors` and `summary.warnings` count only the others.
- `check --min-level error` leaves `warn` violations out of `violations`, baselined ones too, as every format does. `summary.warnings` still counts them, and `summary.hidden` counts the ones the baseline doesn't accept.
- `stale` lists the stale entries inside the focus as the baseline file writes them, sorted by rule, path and key.
- `rules` explains each rule present in `violations`, baselined violations included, by rule ID. `title` is the rule's `summary` and `problem` its `problem` (12.3). A project rule has its ID as `title` and its config `message` as `problem`, without the text gdarch appends to it, such as ``Matches `...`.``.
- Tangle violations also carry `members`, the sorted member paths, and every inner dependency in `related` with file, line, target and mechanism. They alone have `cycle` and `pairs`.
- `cycle` holds the members of the cycle the `message` names, in the same order, with the start at both ends: `["app", "app/magik", "app"]`.
- `pairs` groups the `related` entries of a tangle by ordered pair of members, files or folder groups: `{ "from": "app", "to": "app/magik", "related": [1] }`. `related` holds 0-based indexes into the violation's `related`, and every entry is in exactly one pair. Pairs are sorted by `from`, then `to`.
- `node`, on a violation or a `related` entry whose line is in a `.tscn`, is a node's path from the scene root, as `get_node()` on the root takes it, and `.` for the root. The section that holds the line gives the node: a `[node]` itself, the `from` node of a `[connection]`, the node an `[editable]` names in `path`. Any other section, such as `[ext_resource]` or `[sub_resource]`, leaves `node` out. Godot connects a signal on the `from` node (`scene/resources/packed_scene.cpp`, 4.7-stable, line 682; 4.8-stable, line 766), and the Signals dock lists the connections of the selected object (`editor/scene/connections_dialog.cpp`, 4.7-stable, line 1690; 4.8-stable, line 1707).
- `rules`, `cycle`, `pairs` and `node` are in `json` only.
- `keys` lists the baseline entries the violation needs (9.2), each a `path` and a `key`. Most rules give one, a tangle one per inner file pair.
- A `related` entry for a dependency has `target` and `mechanism`, any other entry a `note`.
- The fingerprint is rule, path and key, all readable. There is no hash.
- Violations are sorted by path, line, column, end line, end column, rule ID, then message. Enum strings are snake_case. Mechanisms are names, like rule IDs, so they keep the kebab-case of section 4 (`class-ref`).
- `warnings` holds the config warnings, then the focus warnings (11), then the warning that the project holds no file (10.1), then the duplicate `class_name` and uid warnings (4), which stderr prints too. `path` is the config file as given or found, `project.godot` for the two Godot version warnings (2.4), the focus path as given, or the absolute project root. A Godot version warning, a focus warning and the no-file warning have no `line` or `column`.
- `unresolved` lists every unresolved reference (4.4) outside external files (2.3), sorted by path, line, mechanism, then target, with no focus applied. `target` is as the file writes it, as in `Library.ICON`, and is left out for a `load` whose argument is neither a literal nor a constant. The text formats only count them.
- Any change to the document's shape bumps `schema_version`: adding, removing or renaming a field, or changing what one means. Version 2 added `godot` and made the schema strict. Version 3 added `rules`, `cycle`, `pairs` and `node`.
- A committed `schemars` JSON Schema (`output-v3.json`) describes the document, and a test checks it. It rejects unknown fields: each object sets `additionalProperties: false`, or `unevaluatedProperties: false` where it merges the fields of another type. `output-v1.json` and `output-v2.json` stay unchanged for documents of schemas 1 and 2, and no test reads them.

### 10.4 Exit codes

| Code | Meaning |
|---|---|
| 0 | no `error`-level violation that isn't baselined, and no stale entry. Warnings are allowed. |
| 1 | at least one `error`-level violation that isn't baselined, or a stale baseline entry |
| 2 | a usage or config error found before any rule runs: unknown config keys, no `project.godot`, a Godot 3 project (2.4), a malformed baseline. Also a `check -o` file that can't be written, found after the rules ran. |
| 101 | a panic (Rust's default) |

- A file that fails to parse prints a warning on stderr and is counted as `unparsed`. It never changes the exit code.
- Config warnings never change the exit code.
- There is no `--fail-on` or `--warnings-as-errors`. `--error all`, or raising a rule to `error` in config, does that job.
- `--min-level` only changes what the report shows, never the exit code.
- With a focus, only reported items count toward the exit code.

## 11. Command-line interface

Built with clap. A bare `gdarch` prints help and exits 2. `--version` and `--schema-version` (prints the JSON output schema version) are on the top-level command, and every command takes `--help`. Each command's `--help` ends with a description and example usages, from clap's `after_long_help`, so the CLI reference shows the same text. Help screens take their colors from the report palette, and color follows the report rules: off when piped, under `NO_COLOR` or with `TERM=dumb`. clap prints help while it parses, before `--color` applies, so help follows the environment only.

| Command | Arguments | Flags | Library function |
|---|---|---|---|
| `check` | `[PATH]...`, the focus | `--config`, `--format`, `-o`/`--output-file`, `-q`/`--quiet`, `--error`/`--warn`/`--ignore <ID>`, `--min-level <warn\|error>`, `--statistics`, `--godot-version <X.Y>`, `--color <auto\|always\|never>` | `check(root, &options)` with a `CheckOptions` built from the flags, then `Outcome::hide_below(min_level)`, and with `--statistics` `Outcome::show_statistics()` |
| `baseline` | `[PATH]`, only locates the project. More than one exits 2. | `--config`, `--add` | `update_baseline(root, config, update)`, where `--add` gives `BaselineUpdate::Add` |
| `init` | `[PATH]`, only locates the project | none | `init_config` |
| `rule` | `[ID]` | `--color <auto\|always\|never>` | `rule_docs` |

**Finding the project.** `PATH` defaults to `.`. gdarch searches from each path upward for the first `project.godot`. It exits 2 if a path doesn't exist, if no `project.godot` is found, or if the paths belong to different projects.

**Focus.** The files and folders named on `check`'s command line. A focused check still analyzes the whole project. It reports a violation, a stale entry or an unused-suppression warning only when the item's `path` or any related location is inside the focus. Parse warnings, duplicate `class_name` and uid warnings, and unresolved references always cover the whole project. A focus path that `exclude` or `.gdignore` removes gives one warning (`x.gd is not a project file`). With no path, or with the root's `project.godot` among the paths, the focus is the whole project.

**Level flags.** `--error`, `--warn` and `--ignore` repeat, and their command-line order is merge step 5 (7.5). `--min-level` defaults to `warn`. With `error`, every rule still runs and every format leaves the `warn` violations out, the summary's `Found` line adds `, N warnings hidden`, and the exit code stays (10.4). `baseline` takes none of these flags and always works from the full config, so clap rejects them there with exit 2.

**`--godot-version`.** Sets the target Godot version (2.4) and silences the two version warnings. clap takes its possible values from `GodotVersion`, so `--help` and shell completion list them and any other value exits 2. Only `check` has it. `baseline` always works from the version `project.godot` declares, so clap rejects the flag there with exit 2, and a run against another version never rewrites the baseline.

**`init`.** Writes `gdarch.toml` next to `project.godot` with `preset = "recommended"` and a comment linking the config reference. It refuses to overwrite an existing file (exit 2), prints a hint to run `gdarch baseline`, and doesn't write the baseline. There is no `--preset` flag.

**`rule`.** With no ID, it lists every built-in rule with its family, presets, default level and what it flags (its `summary`). With an ID, it prints that rule's page rendered for a terminal: the docs site's page without its diagram, with each paragraph and list item rewrapped at 72 columns, breaking only at spaces so a URL stays whole, styled headings, code blocks indented without fences, quotes indented without `>`, inline code without backticks, links as their text (an absolute URL follows in parentheses) and aligned tables. It prints no Markdown syntax. It uses color in a terminal and the same layout as plain text when piped. It reads no project and no config, so project rules aren't listed. An unknown ID exits 2. `gdarch rule --help` doesn't copy the list, since its rows run past the 80 columns of the help.

## 12. Code architecture

### 12.1 Package

One Cargo package with two crates: a library (`src/lib.rs`) that does all the work and a thin binary (`src/main.rs`) that parses arguments with clap, calls the library and sets exit codes. `main.rs` sees only what the library marks `pub`. Split into a workspace only when a second program needs the library.

### 12.2 Modules

| Module | Holds |
|---|---|
| `model` | every fact type (`ScriptFacts`, `SceneFacts`, `UidFile`, `Project`, `Violation` with `key`, dependencies, signal flows, node accesses), and the library's `Error`, which `lib.rs` re-exports. Imports only `engine`, for the Godot version `Project` records. |
| `discover` | the walk, `.gdignore`, the script templates folder, top-level `exclude`, reading each file's bytes once |
| `script` | the gdsyntax adapter and per-file scopes |
| `scene` | the `.tscn`, `.tres`, `.uid` and `.import` reader |
| `project` | the `project.godot` reader, and the target Godot version it resolves (2.4) |
| `graph` | cross-file resolution, dependencies, unresolved counts, duplicate warnings, tangles |
| `engine` | `GodotVersion`, the ordered enum of supported Godot versions, and per version the class, singleton, member, global and virtual method names embedded from its `extension_api.json` (4.4), one folder of tables per version under `src/engine/`. The name lookups are `GodotVersion` methods, and a run parses only the tables of the version it asks. |
| `config` | `gdarch.toml`, the preset name and custom preset tables, config errors and warnings, writing `init`'s file |
| `rules` | the `Rule` trait, `declare_rule!`, the registry, which merges preset levels and settings, one file per built-in, the `forbid/` folder |
| `docs` | the docs generator: the rule list and rule pages `gdarch rule` prints, and, in tests, the other generated pages and the config schema |
| `suppress` | inline allows and per-rule `exclude` |
| `options` | `CheckOptions`, the optional inputs of a `check` run, which `lib.rs` re-exports |
| `baseline` | reading, matching and writing the baseline |
| `output` | the `Format` enum, one module per format, the report palette, and the renderer that turns a rule's Markdown page into terminal text |

- Every module imports only `model`, except `model`, which imports only `engine`, `rules`, which also imports `config` for rule settings, `docs`, which also imports `config` and `rules` to render their metadata, `options`, which imports `config` and `engine` for the level flags and the Godot version, `graph`, `rules`, `scene` and `build`, which also import `engine`, and `scene` and `project`, which also import `text`, the parser for the text format that `.tscn`, `.tres` and `project.godot` share. Stages never import each other. `lib.rs` passes each stage's output to the next.
- The library's `pub` interface is four functions: `check`, `update_baseline`, `init_config` and `rule_docs`, plus the types they take and return. `main.rs` and the integration tests in `tests/` call the same four. `main.rs` prints a check's outcome with `Outcome::display`, or with `-o` writes it with `Outcome::write_to` and prints `Outcome::display_summary`. With `-q` it prints `Outcome::display_violations`, and with `-q` and `-o` nothing. It refuses `--statistics` with a format whose `Format::writes_document` is true. Besides them, `main.rs` styles its own lines and help screens with `error_line`, `warning_line`, `status_line`, `paint` and the palette constants `HEADING`, `LITERAL` and `PLACEHOLDER`.
- `update_baseline(root, config, update: BaselineUpdate) -> Result<BaselineChange, Error>`. `BaselineUpdate` is `Rewrite` or `Add`, and is `#[non_exhaustive]`, because `max-fn-params-bools = 0` bans `bool` parameters.
- The library returns one hand-written `Error` enum: a config error with file and position, an I/O error, and a path error for a command-line path that locates no single project (missing, outside any project, or in a second project). It lives in `model`, so a stage that fails imports only `model`. `main.rs` maps it to exit 2, and an outcome with an `error`-level violation or a stale entry to exit 1. No `anyhow`, no `thiserror`.
- No repositories, per-layer DTOs, interactors or DI container.

### 12.3 Rules

```rust
pub(crate) trait Rule {
    fn id(&self) -> &str;
    fn check(&self, project: &Project, out: &mut Vec<Violation>);
}
```

- The trait holds only what built-ins and project rules share. Docs metadata (one-line summary, family, presets with level, thresholds with defaults, `why`, sources, version added) is a `META` constant on each built-in, read only by the registry and the docs generator. The constant also holds a one-line `help`, which the registry hands to the engine, and the engine sets it on each violation for `full` and `json`.
- `problem`, also in `META`, says in one or two sentences what is wrong and what it costs the reader. `json` gives it in `rules` (10.3), and the rule's page shows it under its title, on the site and in `gdarch rule <id>`.
- `summary`, `problem` and `help` are in plain words, for a reader who doesn't know the glossary. They describe the thing and give it no new name: "files that depend on each other", "folders that depend on each other", a script that uses another's `class_name`. They never use "tangle", "folder group", "class-ref", "subscene", "cycle" or "link". They may use words of the Godot editor and docs, and a config key when the fix is to edit it. Backticks are their only markup.
- `summary` stays under 60 characters and `help` under 80. `problem` has at most 160 and ends with a full stop. A test checks the lengths, the full stop, the words and the markup.
- Rules are held as `Vec<Box<dyn Rule>>`. The registry is a hand-written function in `src/rules/mod.rs`. Each rule struct owns its settings struct, built from config when the registry builds the list.
- Every rule receives the whole analyzed `&Project` and reads what it needs. Rules filter nothing, except that a rule may read the files that the top-level `wiring-scripts` and `test-files` list (7.2). The engine applies the order in [8.4](#84-order) afterwards.
- `declare_rule!` is a `macro_rules!` macro of about 35 lines. It wraps a built-in's struct and implements the `Builtin` trait with its `META`, keeps the `///` doc comment on the struct, copies it into `const DOCS: &str` (Rust drops doc comments at compile time), and adds `const` asserts so a built-in with no source, an empty `why`, an empty `problem` or no fix fails to compile. `impl Rule` sits outside the macro.
- Built-ins live flat in `src/rules/<id>.rs`, with dashes changed to underscores. There are no family folders.
- A rule joins a preset through the `presets` field in its `META`. Preset contents are collected from the metas.

### 12.4 Adding a rule

1. Copy a similar rule to `src/rules/<id>.rs`, then fill in `declare_rule!` with at least one flagged example, one clean example, a `problem`, a `why` and one source. `why` says what Godot does or doesn't prevent, what the sources mean for a Godot project, and gdarch's opinion. Each source that isn't about Godot gets a `note` saying so.
2. Write `check`.
3. Add one line to the registry.
4. Fixture rule only: add `tests/fixtures/<rule-id>/` and accept the snapshot with `cargo insta review`.
5. Run `just generate` and commit the regenerated pages and schemas.

`cargo test` catches a missed step. A test checks that every file in `src/rules/` except `mod.rs`, the project rules and the helpers that rules share is in the registry, and that IDs are unique and kebab-case. A missing snapshot fails, and stale pages fail the drift test.

### 12.5 Output

A closed `Format` enum (`Concise`, `Regular`, `Full`, `Json`, `Github`, `Sarif`), one `match` in `output::write(outcome, format, out)`, and one module per format. Reporters write to the writer they're given, never with `print!`.

### 12.6 Speed, determinism and cache readiness

- **Target.** A cold run takes under 1 s on a laptop on every corpus, the largest being material-maker (431 files) and Pixelorama (331 files). `just bench` runs hyperfine on the release binary against each corpus, cloned at pinned commits into a gitignored folder. It reports times and never fails CI. Measured on a laptop with the corpora at their v0.1 pins: 129 ms on material-maker, 125 ms on Pixelorama and 372 ms on gozen, the slowest.
- **No cache in v0.1.** rayon parallelizes extraction. The walk stays single-threaded. Each file is read once.
- **Determinism.** Before any reporter runs, gdarch sorts violations on the total key path, line, column, end line, end column, rule ID, message. Iteration over hash maps is linted (`iter_over_hash_type`), but `.iter().map(...)` chains aren't, so the final sort stays. A snapshot test runs the same corpus several times and checks that the output is byte-identical.
- **Cache-ready guarantees.** Extraction is pure (section 3). Facts keep references unresolved, owned and project-relative. Config that changes extraction is kept apart from rule config, and in v0.1 extraction reads no config at all. The graph and every rule rerun every time, and violations are never cached.
- **The cache, for after v0.1.** A map from file to (content hash, facts). If a file's modification time and size match, reuse its facts without reading it. Otherwise read and hash it, and reuse the facts if the hash matches. Otherwise parse again. A new gdarch or parser version invalidates everything, and config never does. Known gap: an edit within the clock's resolution that keeps the size passes the first check.

### 12.7 File I/O

Three modules touch the filesystem: `discover` (the walk and reading each file once), `config` (reading `gdarch.toml`, writing `init`'s file) and `baseline` (reading and writing the baseline). `clippy.toml` bans `std::fs` through `disallowed-methods`, and each of those three modules opens with a module-level `#![expect(clippy::disallowed_methods, reason = "...")]`. One function outside them also writes a file: `Outcome::write_to` in `lib.rs`, which writes `check -o`'s output, with its own `#[expect]`. `main.rs` touches no files. Test files that read fixtures or committed docs carry the same `#![expect]` with a reason.

## 13. Toolchain, lints and dev tools

### 13.1 Toolchain

- `rust-toolchain.toml`: `channel = "1.100.0"`, `profile = "minimal"`, `components = ["clippy", "rustfmt"]`. The `default` profile adds only rust-docs, which slows the install.
- `Cargo.toml`: `edition = "2024"`, `rust-version = "1.100"`.
- A toolchain bump is one commit that also fixes new clippy warnings.
- `Cargo.lock` is committed, and every cargo call in the justfile passes `--locked`.
- `.cargo/config.toml` sets `registry.global-min-publish-age = "7 days"`.
- `.gitignore` covers `target/`, `.bin/`, `.venv/` and `docs/site/`.
- `.gitattributes` holds `* text=auto eol=lf`.

### 13.2 Dependencies named by the decisions

gdsyntax (exact pin), clap, rayon, fancy-regex, annotate-snippets, anstream, serde, serde_json, toml, schemars, and `ignore` for the walk and gitignore patterns. Dev-dependencies: `insta` (features `json`, `redactions`), `insta-cmd`, and `jsonschema` without default features, which validates the `json` snapshots against `output-v3.json`. Licenses must pass `deny.toml` (13.6).

### 13.3 Lints

Every lint is at warn in `Cargo.toml`, so a half-finished edit still compiles. The `lint` and `doc` recipes set `CARGO_BUILD_WARNINGS=deny`, which fails on any warning in gdarch's own code without dropping the build cache the way `RUSTFLAGS` would.

```toml
[lints.rust]
unsafe_code = "forbid"
unsafe_op_in_unsafe_fn = "warn"
missing_debug_implementations = "warn"
missing_docs = "warn"
unreachable_pub = "warn"
rust_2018_idioms = { level = "warn", priority = -1 }

[lints.clippy]
all = { level = "warn", priority = -1 }
pedantic = { level = "warn", priority = -1 }
cargo = { level = "warn", priority = -1 }
must_use_candidate = "allow"
module_name_repetitions = "allow"
module_inception = "allow"
enum_glob_use = "allow"
too_many_lines = "allow"
similar_names = "allow"
multiple_crate_versions = "allow"   # cargo-deny's bans reports duplicates instead
missing_errors_doc = "warn"
missing_panics_doc = "warn"
missing_assert_message = "warn"
panic_in_result_fn = "warn"
allow_attributes = "warn"
allow_attributes_without_reason = "warn"
undocumented_unsafe_blocks = "warn"
multiple_unsafe_ops_per_block = "warn"
fn_params_excessive_bools = "warn"
struct_excessive_bools = "warn"
missing_const_for_fn = "warn"
clone_on_ref_ptr = "warn"
redundant_clone = "warn"
rc_buffer = "warn"
exhaustive_enums = "warn"
string_add = "warn"
wildcard_imports = "warn"
as_conversions = "warn"
cast_possible_truncation = "warn"
cast_sign_loss = "warn"
dbg_macro = "warn"
print_stdout = "warn"
print_stderr = "warn"
exit = "warn"
get_unwrap = "warn"
todo = "warn"
unimplemented = "warn"
unwrap_used = "warn"
expect_used = "warn"
panic = "warn"
self_named_module_files = "warn"
iter_over_hash_type = "warn"
cognitive_complexity = "warn"
```

The table merges gdarch's own lints into the drop-in set from the `beautiful-rust` skill (`lints/lints.toml` and `lints/clippy.toml` in [BeautifulRust](https://github.com/morganlinton/BeautifulRust)). Where they disagree, `expect_used` keeps gdarch's `warn`, and `missing_errors_doc` and `missing_panics_doc` take the skill's `warn`. The unsafe lints guard nothing while `unsafe_code` is forbidden, and stay in case that changes.

Why the non-obvious ones are there:

- `cargo` is on from day one because gdarch publishes to crates.io at v0.1.
- `unwrap_used`, `expect_used` and `panic`: a panic on a user's broken file is a bug, not a violation. The skill allows `expect`, and gdarch doesn't.
- `missing_docs`, `missing_errors_doc`, `missing_panics_doc` and `exhaustive_enums`: the `pub` types and four functions are a crates.io API, so each documents its failures and each public enum is `#[non_exhaustive]`.
- `max-fn-params-bools = 0`: a `bool` argument can't be read at the call site and can't grow a third mode, so a parameter with two modes is an enum.
- `print_stdout` and `print_stderr` send all output through the reporter's writer. `exit` leaves `main.rs` as the only place that sets the exit code, with one `#[expect(clippy::exit, reason = "...")]`.
- `allow_attributes` and `allow_attributes_without_reason`: every suppression in gdarch's Rust code is an `#[expect]` with a reason, and a stale one gets reported.
- `unreachable_pub`: internals are `pub(crate)`, so only the four functions and their types are `pub`.
- `self_named_module_files` keeps the `src/rules/mod.rs` layout.
- `iter_over_hash_type`: `HashMap` order would make snapshots flaky.
- `cognitive_complexity` and `missing_const_for_fn` are the two `nursery` lints gdarch turns on. Clippy's `cognitive_complexity` counts branches without weighting nesting, so it works as a cyclomatic check, and `just complexity` measures the nesting-weighted score (13.9).
- `module_name_repetitions` is allowed as the skill lists it, though clippy moved it to `restriction` in 1.84 and it would be off anyway.

Skipped: `indexing_slicing`, `string_slice`, `redundant_pub_crate` (it asks for the opposite of `unreachable_pub`), the rest of the `nursery` group, the `restriction` group, `arithmetic_side_effects`, `error_impl_error`, `dead_code_pub_in_binary`, `mod_module_files`.


### 13.4 `clippy.toml`

```toml
cognitive-complexity-threshold = 15
excessive-nesting-threshold = 3
max-fn-params-bools = 0
allow-unwrap-in-tests = true
allow-expect-in-tests = true
allow-panic-in-tests = true
allow-print-in-tests = true
disallowed-methods = [
  { path = "std::fs::read", reason = "only discover, config and baseline do I/O" },
  { path = "std::fs::read_to_string", reason = "only discover, config and baseline do I/O" },
  { path = "std::fs::read_dir", reason = "only discover, config and baseline do I/O" },
  { path = "std::fs::write", reason = "only discover, config, baseline and Outcome::write_to do I/O" },
  { path = "std::fs::metadata", reason = "only discover, config and baseline do I/O" },
  { path = "std::fs::File::open", reason = "only discover, config and baseline do I/O" },
  { path = "std::fs::File::create", reason = "only discover, config, baseline and Outcome::write_to do I/O" },
]
```

`cognitive-complexity-threshold` is 15, the same limit as `just complexity`. `excessive-nesting-threshold` is 3. Every block counts as a level, including a function body and the `impl` or `mod` around it, so a method may hold one nested block, such as a loop or an `if`, but not a second one inside it. The other thresholds stay at their defaults (`too-many-arguments-threshold` 7, `type-complexity-threshold` 250). `allow-one-letter-params-in-short-closures` is not a real setting, and clippy refuses to run with it.

### 13.5 Formatting

There is no `rustfmt.toml`. Edition 2024 sets `style_edition`, and the options worth changing are nightly-only.

### 13.6 Dependency checks

cargo-deny runs four checks from `deny.toml`:

- `advisories` fails on vulnerable, unmaintained and yanked crates;
- `licenses` allows MIT, Apache-2.0, Unicode-3.0, BSD-2-Clause, BSD-3-Clause, ISC and Zlib;
- `bans` sets `multiple-versions = "warn"`;
- `sources` allows crates.io only.

Cargo's built-in `unused_dependencies` lint covers unused dependencies. typos runs with a `_typos.toml` that only excludes the vendored `docs/src/mermaid.min.js` and the engine name lists, and gets more config only when a false positive shows up.

### 13.7 Module direction

[cargo-strata](https://github.com/uw-syfi/cargo-strata) 0.4.0 checks which module may name which. `strata.toml` at the repo root is the only record of allowed edges, and each edge beyond `model` gets a one-line reason comment:

```toml
[[crate]]
name = "gdarch"

# Every top-level module, including new ones: model only.
[[crate.module]]
path = "*"
depends_on = ["model"]

[[crate.module]]
path = "model"
depends_on = []

[[crate.module]]
path = "rules"
depends_on = ["model", "config"]   # rule settings are built from config

[[forbid]]
name = "gdsyntax-in-script-only"
patterns = ["gdsyntax"]
allow = ["src/script/**"]
```

`lib.rs` and `main.rs` are the crate root, which no rule governs. Known gaps, left to review: cargo-strata ignores references to crate-root items, so a top-level `use super::*;` followed by `scene::read()` passes, and so does a stage calling `crate::check`.

**Fallback.** cargo-strata is young with one author, and the pin protects against new releases. If a toolchain bump or a cargo-strata release breaks the check, drop it and add `tests/architecture.rs` instead, with no new decision needed. The test is the `ALLOWED` table and line scan given in full in [Extra clippy lints and module-direction checks](https://github.com/TeKrop/gdarch/issues/29). It needs no dependency, but it fails on comments that mention `crate::<module>`, bans `crate::{` grouped imports, and misses a top-level `use super::*;`.

### 13.8 Dev tools

Cargo has no tool dependencies, so tools are pinned in `Cargo.toml` metadata and run through [cargo-run-bin](https://github.com/dustinblackman/cargo-run-bin), which installs each into a gitignored `.bin/`:

```toml
[package.metadata.bin]
cargo-binstall = { version = "1.27.0" }
lychee = { version = "0.24.2", locked = true }
cargo-insta = { version = "1.49.0", locked = true }
cargo-deny = { version = "0.20.2", locked = true }
typos-cli = { version = "1.52.2", bins = ["typos"], locked = true }
cargo-strata = { version = "0.4.0", locked = true }
hyperfine = { version = "<pin at implementation>", locked = true }
rust-code-analysis-cli = { version = "0.0.25", locked = true }
```

With `cargo-binstall` in the table, cargo-run-bin downloads prebuilt binaries. This table is the only list of Rust tool versions, and CI runs `cargo bin --install` from it. The docs site's Zensical is a Python tool, so `pyproject.toml` and `uv.lock` pin it instead (15.1). Only `just`, `cargo-run-bin`, `jq` and `uv` are installed globally, and uv fetches the Python that `.python-version` names, 3.15. `jq` is used only by `just complexity`, and the `ubuntu-24.04` runner ships it.

rust-code-analysis-cli has no prebuilt binary for cargo-binstall, so it builds from source: 26 seconds on a 12-core machine, 3 minutes 20 seconds of CPU time, so longer on a small CI runner with a cold `.bin/` cache. Its last release is from January 2023. On syntax it can't parse, it either drops the whole file, which fails the file count in `just complexity`, or keeps the file and leaves out the functions it couldn't read, which nothing catches. If that starts happening, the fallback is to drop the recipe and keep clippy's `cognitive_complexity` and `excessive_nesting`.

Added later, each when its trigger shows up: cargo-nextest when tests get slow, cargo-llvm-cov and a `coverage` recipe when someone wants a number (it needs `llvm-tools-preview`), cargo-shear for unused dev-dependencies, tombi when TOML formatting matters. Skipped: cargo-audit, cargo-machete, taplo.

### 13.9 Justfile

Every recipe has a full-sentence comment above it. `check` is what CI's `check` job runs, and it changes no files. It needs no Godot, so the `plugin-*` recipes stay out of it.

| Recipe | Command |
|---|---|
| `help` | `just --list --unsorted` |
| `install-tools` | `cargo bin --install` |
| `build profile="debug"` | `cargo build --locked`, with `--release` for `release` |
| `run *args` | `cargo run --locked -- {{ args }}` |
| `exec *args` | Runs `target/<profile>/gdarch` with the args, without building it. A first arg of `debug` or `release` picks the profile; the default is release. Fails with the `just build` command to run if the binary is missing. |
| `format` | `cargo fmt --all` |
| `fix` | `cargo clippy --fix --allow-dirty --allow-staged --all-targets --all-features --locked`, then `cargo fmt --all` |
| `lint` | `CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets --all-features --locked` |
| `complexity` | `cargo bin rust-code-analysis-cli -m -O json -p src`, then `jq` fails on any named function whose `cognitive.sum` is over 15, and on any file missing from the report. A function's score includes its closures and inner functions. |
| `arch` | `cargo bin cargo-strata check` |
| `doc` | `CARGO_BUILD_WARNINGS=deny cargo doc --no-deps --locked` |
| `test *args` | `cargo fetch --locked`, then `cargo bin cargo-insta test --unreferenced reject {{ args }}`. cargo-insta has no `--locked`, so `cargo fetch` checks the lockfile first. |
| `snapshots` | `cargo bin cargo-insta review` |
| `generate` | `GDARCH_UPDATE_DOCS=1 cargo test --locked`, then again for `docs::llms` alone, since `llms-full.txt` copies the pages the first pass writes |
| `typos` | `cargo bin typos` |
| `deps` | `cargo bin cargo-deny check` |
| `package` | `cargo package --locked` |
| `site` | `uv run zensical build --strict --clean -f docs/zensical.toml` |
| `site-links` | `just site`, then `cargo bin lychee --no-progress docs/site` |
| `site-serve` | `uv run zensical serve -f docs/zensical.toml --open` |
| `corpora` | clones the 7 public corpora at their pinned commits into `.corpora/` (gitignored), each only when missing. With `GDARCH_TEKLONDIKE` set to the private repo's path, it also clones that repo's HEAD as `teklondike` |
| `test-corpora` | `just corpora`, then the ignored tests of `tests/corpora.rs`. The teklondike test runs only when `GDARCH_TEKLONDIKE` is set |
| `bench` | `just corpora`, builds the release binary, then hyperfine on every directory of `.corpora/` and writes `bench.md` (gitignored). It ignores gdarch's exit code, since the corpora have violations |
| `plugin-test` | runs the editor plugin's tests in Godot (18.7) |
| `plugin-lint` | runs gdarch's `strict` preset and `gdscript-formatter --check` on the plugin's code (18.7) |
| `plugin-zip <folder>` | makes `gdarch-editor-plugin.zip` from the folder of the release archives (18.8) |
| `check` | `cargo fmt --all --check`, then `just lint`, `complexity`, `arch`, `doc`, `test --check` (writes no `.snap.new` files), `typos`, `deps`, `package`, `site` |

No aliases, no `watch` and no `new-rule` scaffold.

## 14. Tests

- **Runner.** `cargo insta test --unreferenced reject` runs unit tests, integration tests and doctests, and fails when a `.snap` file belongs to no test.
- **Script rules** are tested by their doc-comment examples. A test pulls each `gdscript` block out of `DOCS` and expects at least one violation of that rule for a flagged block and none for a clean one.
- **Fixture rules.** A rule whose check needs more than one file has `tests/fixtures/<rule-id>/` with a `project.godot`, a `gdarch.toml` that enables only that rule, and the files. An integration test runs `gdarch::check` on each fixture and snapshots the `regular` output. These rules are `dependency-cycle`, `class-ref-cycle`, `folder-cycle`, `layer-dependency`, `overloaded-script`, `port-only-use`, `protected-use`, `forbidden-use`, `local-bus-signal`, `node-path-leaves-scene`, `scene-inheritance-depth`, `editable-children`, `signal-bubbling`, `allowed-autoloads`, `missing-resource-path` and `dropped-scene-child`.
- **Facts.** Extraction of `discover`, `script`, `scene` and `project` is snapshot-tested on a fixture.
- **Formats.** Each output format has its own snapshot tests, and `json` is checked against `output-v3.json`.
- **Baseline.** Snapshot tests on a fixture cover a grown count, a swap, a stale entry and a lowered threshold value.
- **Determinism.** The same corpus run several times gives byte-identical output.
- **Registry.** Every rule file is registered, and IDs are unique and kebab-case.
- **Docs drift.** A test renders every generated page and both schemas and compares them with the committed files. `GDARCH_UPDATE_DOCS=1` rewrites them.
- **Rule texts.** A test checks the `summary`, `problem` and `help` of every built-in (12.3).
- **Editor plugin.** Its tests run in Godot (18.7). A Rust test fails until `plugin.cfg` has the version of `Cargo.toml`, and `GDARCH_UPDATE_DOCS=1` rewrites it.
- **Corpora.** Seven public projects at pinned commits, taken at the tip of their default branch just before v0.1, and teklondike (private, local only) at `111519f`. The pins do not move after v0.1 without a reason. Expected `dependency-cycle` tangles, in files: material-maker (`842d7e1`) 3, 3, 3 and 4; Pixelorama (`dbeabd7`) 2, 2, 4 and 26; godot-open-rpg (`d59f2f7`) 3; GodSVG (`adb33da`) 2 and 84; gozen (`c8bf81a`, project in `src/`) 25; Godot-Game-Template (`d6ea887`), tps-demo (`a82f154`) and teklondike none. With no config, `folder-cycle` gives tangles, in folder groups, of 2, 4 and 7 on material-maker, 3, 7 and 12 on Pixelorama, 3, 3, 4 and 5 on godot-open-rpg, 6 on GodSVG, 2, 4 and 5 on gozen, 2 on Godot-Game-Template, 4 on tps-demo, and 3 and 14 on teklondike. The teklondike clone has no `gdarch.toml`, so only the default preset runs: `curse_stamp.gd:30`, `ward_break_fx.gd:50` and `:63`, `title_aura.gd:12` and `motes.gd:5` fail `upward-node-access`. `tests/corpora.rs` pins these numbers. Those tests are `#[ignore]`, so `just test` and CI skip them. A run over 8 Godot projects found 19 `dependency-cycle` tangles with the `class-ref` edges kept. 14 of them vanish without those edges, including all 7 on teklondike, and `class-ref-cycle` reports them.

## 15. Documentation site

### 15.1 Build

[Zensical](https://zensical.org/) 0.1.4 in `docs/` (`docs/zensical.toml`, pages and assets in `docs/src/`), served at `https://tekrop.github.io/gdarch/`. `use_directory_urls = false` keeps the `config.html` and `rules/<id>.html` URLs that the binary prints. Zensical is a Python tool, pinned in `pyproject.toml` and `uv.lock` and run with `uv run` on Python 3.15 (`.python-version`), outside the `cargo bin` table of 13.8. Search is Zensical's built-in search. `--strict` fails the build on a link to a missing page or anchor, and a test checks that each nav entry names a page, since Zensical builds a missing one as an external link. Diagrams are Mermaid: a ` ```mermaid ` fence becomes a `div.gd-mermaid`, which `docs/src/gd-mermaid.js` renders with the committed `docs/src/mermaid.min.js` (11.6.0). Zensical's own renderer draws into a closed shadow root that `gdarch.css` can't style. Diagrams and scripts are committed, but the theme loads two things from outside. It loads its default fonts, Inter and JetBrains Mono, from Google Fonts. `repo_url` puts a GitHub link at the top right, and the theme's script asks `api.github.com` for the repo's stars, forks and latest release. On the roadmap page, `docs/src/gd-roadmap.js` asks it for the open issues with the `roadmap` label and shows them as cards, under the description of their `area:` label. The page keeps only its link to them when the API doesn't answer. A diagram takes the content's width, up to 1.5 times its drawn size so its text stays near the page's size (`MAX_SCALE` in `docs/src/gd-mermaid.js`). An Expand button at its top right opens it in a dialog that fills the window. Zensical's lightbox zooms only images, and a diagram is an inline SVG.

### 15.2 Pages

| Page | Made by |
|---|---|
| Introduction and getting started: install, first run, reading the output | hand |
| Godot editor plugin, `editor-plugin.md`, a how-to guide right after Getting started (below) | hand |
| Rules index: one table per family, each rule with what it flags, its presets and its level | generated |
| One page per family, `rules/<family>/index.md`, with its description and its table. The file name makes it the index page of the family's nav section, which holds the family's rule pages | generated |
| One page per built-in rule (29) | generated |
| Presets: one table of the rules any preset holds, with what each flags and its level in each preset | generated |
| Sources: every source, with the rules that cite it | generated |
| Project rules guide | hand |
| Configuration reference, from doc comments on the config types: a file with the top-level defaults, then each key with an example | generated |
| Suppressions and baseline | hand |
| Output formats and exit codes, linking to the output schema | hand |
| CLI reference, from clap: each command's help, with its description and examples, in the terminal palette | generated |
| Contributor guide: the checklist in 12.4 | hand |
| How gdarch works: the pipeline, the domains and their models, with Mermaid diagrams | hand |
| `schema/config-v4.json` and `schema/output-v3.json`, from `schemars` | generated |

A rule page shows the rule's `problem` under its title, then the doc-comment prose, then `## Diagram` with the rule's optional Mermaid diagram (`diagram` in its `Meta`, left out of `gdarch rule <id>`), then `## How to fix` with the `fix` from its `Meta`: prose that names the Godot feature and links its 4.7 docs page, then the files before and after the fix, from the fixture projects `tests/fixtures/<id>-fix/before/` and `tests/fixtures/<id>-fix/after/`. A test checks that the rule flags the first and passes the second. The prose may quote more fixture projects, as `class-ref-cycle` does with `tests/fixtures/class-ref-cycle-value-fix/`, and a test checks those too. Then comes `## Why` with the `why` from its `Meta` (also in `gdarch rule <id>`), the settings with defaults, the presets and level, the baseline key, and each source as a line like `Verified: KidsCanCode, node communication 4.x`, followed by its note. Each source names its publisher apart from its title. The sources page has one section per publisher and one subsection per title, and lists the rules that cite each one.

The CLI reference shows each help screen as a plain `text` block. The pages hold no raw HTML: a rule level in the rules, family and presets tables is a Lucide icon with a `level-*` class before the level's name, and a domain on the `how-it-works/` pages is an icon with a `domain-*` class. `docs/src/gdarch.css` holds every color of the site, for the light and dark palettes: the domain colors, the diagram colors and the level icons. A diagram names classes and defines none. A node takes its file type with `:::script`, `:::scene` or `:::resource`, and a file under `addons/` also takes `addon`. A link keeps its mechanism label and names its group at the start of its id, since Mermaid 11.6 drops a link's classes: `inheritance` (`extends`), `compile` (`class-ref`, `preload`), `runtime` (`load`, `autoload`) or `wiring` (`attaches`, `instances`, `resource-ref`), as in `a compile1@-->|class-ref| b`.

The editor plugin's page ships in the release that holds the first plugin version. It is tagged `How-to guide` with the icon `lucide/plug`, and its nav entry goes in `src/docs/nav.rs`. It links to the pages on presets, the baseline and `gdarch.toml`, and repeats nothing from them. Its sections:

1. What the plugin does, and that it changes no file of the project.
2. `Install the plugin`. Both Godot versions have an "Asset Store" tab, whose "Import..." button opens a zip and whose "Plugins..." button opens the page that turns a plugin on (`editor/asset_library/asset_library_editor_plugin.cpp`, 4.7-stable, lines 2147 and 2152; 4.8-stable, lines 2254 and 2259). The page uses these buttons, because the path in the Project Settings differs between the two versions. The first version of the page gives only the zip, `releases/latest/download/gdarch-editor-plugin.zip`, since the site deploys before the upload to the store.
3. `Get gdarch`: the download and its SHA-256 check, the order of 18.3, and the folder of the downloaded copies, which the plugin never deletes: `~/.local/share/godot/gdarch/<version>/` on Linux, or under `$XDG_DATA_HOME` when it is set, `%APPDATA%\Godot\gdarch\<version>\` on Windows, `~/Library/Application Support/Godot/gdarch/<version>/` on macOS, and under `editor_data` next to a self-contained editor (`editor/file_system/editor_paths.cpp`, 4.7-stable, lines 134-175; 4.8-stable, lines 144-185).
4. `Read the dock`, `When a check runs` and `Settings`: what 18.5 and 18.6 say.
5. `When gdarch doesn't start`: one short part per system, worded as a possibility, then `cargo install gdarch`, which builds on the user's machine, then the link to open an issue with the text of "Copy details". The page never suggests turning a protection off.
6. `Platforms`: a `[!NOTE]` callout says macOS was tested in CI only and asks for reports, until someone confirms. One sentence covers Snap, Flatpak and Steam, which should work and weren't tested, and another the Android and web editors, which can't run gdarch.

It shows the three screenshots of the store page (18.9), with alt text, and reads without them. Getting started links to it with one sentence at the top of `Install`, the home page with one line in "Where to go next", and the README with a short section `## Use in the Godot editor` and one screenshot.

### 15.3 Generation and versions

- Generated files are committed, and `cargo test` is the drift check (14). No `xtask` binary.
- The `nav` in `docs/zensical.toml` is generated too, between two marker comments, so a new rule needs no hand edit. A new hand page goes in `nav()` or `NAV_TAIL` in `src/docs/nav.rs`. The nav has one tab per top-level entry: gdarch, the home page, then User guide, Rules, Internals and Sources. The home page's title is the banner image, so the page shows no title text. The rest of the file is hand-written.
- There are no versioned docs. The site shows the latest release.
- Each schema file has its version in its name and stays in the repo, so old schema URLs keep working when a deploy replaces the site.
- An added config key edits the current config schema in place. A removed or renamed key starts a new number, and the old file stays unchanged, read by no test, as `output-v1.json` does (10.3). `config-v2.json` started when `pattern`, `scan`, `match`, `no_match` and `[vars]` went (6), so an editor pointing at `config-v1.json` still accepts a config that uses none of them. `config-v3.json` started when `overloaded-script` replaced `fan-in` and `fan-out` (5.3). `config-v4.json` started when `[[companion]]` took over the fields of `[[require]]` (6.8).

### 15.4 Deploy

- Every PR runs `just site` (a strict Zensical build, which checks page links and anchors) inside `just check`.
- `links.yml` checks external links weekly (16.7).
- A reusable `docs.yml` (`workflow_call` with an optional `plan` string input, plus `workflow_dispatch`) runs `astral-sh/setup-uv@v10`, then `just site`, `actions/upload-pages-artifact` and `actions/deploy-pages`. dist calls it through `post-announce-jobs` after the Release exists. `on: release` and `on: push: tags` won't work, because dist creates the tag and Release with `GITHUB_TOKEN`, and GitHub starts no workflow from events that token creates. A manual run redeploys a typo fix between releases. Before building, it fails when no GitHub Release `vX.Y.Z` in `TeKrop/gdarch` matches the version in `Cargo.toml`. Getting started pins that version's installer, so a manual run between the release PR merge and the release would otherwise publish an installer URL that returns 404.
- `docs.yml` skips when the repo is private (`if: ${{ !github.event.repository.private }}`), because Pages on a private repo needs a paid plan.

## 16. CI, versioning and release

### 16.1 PR checks (`ci.yml`, `pr-title.yml`)

Runs on `pull_request` and on `push` to `main`. A `concurrency` group per ref cancels older runs on the same PR. The PR title has its own workflow, so editing a title or a description doesn't run the tests again.

| Job | Runner | Runs |
|---|---|---|
| `check` | `ubuntu-24.04` | `cargo bin --install`, then `just check` |
| `test` | `windows-2025` | `cargo bin --install`, then `just test` |
| PR title | `ubuntu-24.04` | `amannn/action-semantic-pull-request@v6` in `pr-title.yml`, on `pull_request` (types `opened`, `edited`, `synchronize`, `reopened`), not `pull_request_target` |
| dist `plan` | from dist | `pr-run-mode = "plan"` |
| editor plugin | `ubuntu-24.04` with Godot 4.7 and 4.8, `windows-2025` and `macos-15` (arm64) with Godot 4.8 | `just plugin-test`, and `just plugin-lint` on Linux |

- A push to `main` runs every job. On a PR, the `changes` job reads the list of changed files and skips what they can't break:
  - `test` when every file is Markdown or in `docs/` or `editor/`. `check` runs the same tests on Linux.
  - The editor plugin on Linux when every file is Markdown or in `docs/` or `tests/`.
  - The editor plugin on Windows and macOS unless a file is in `editor/`, or is the `justfile` or `ci.yml`. No other PR job builds on macOS, so a build that breaks only there shows up on `main`.
  - All three on the release PR, which changes only the version and the docs.
- The Windows job exists because gdarch prints `/`-separated paths, and Windows is where path bugs show up.
- `just` comes from `extractions/setup-just@v3`, and `cargo-run-bin` from `taiki-e/install-action`.
- The `check` job installs uv with `astral-sh/setup-uv@v10` (`enable-cache: true`), because `just site` runs Zensical through `uv run` (15.1). uv fetches Python 3.15 itself. The Windows job builds no site and skips it.
- `Swatinem/rust-cache@v2` caches `target/` and `~/.cargo`. An `actions/cache` step caches `.bin/`, keyed on the hash of `Cargo.toml`.
- rustup reads `rust-toolchain.toml` itself, so there's no toolchain action.
- `ci.yml` sets `CARGO_PROFILE_DEV_DEBUG=line-tables-only`, so the test build is faster and backtraces keep their line numbers.
- Actions are pinned to major tags.
- The user adds the `editor-plugin` check to the required checks of the `main` ruleset (16.8). That job fails when a plugin job fails, and passes when they are skipped.

### 16.2 Versioning

- PR titles are Conventional Commits. Allowed types: `feat fix perf refactor docs test build ci chore revert`. Scopes are optional and free. A breaking change uses `!`.
- A PR that changes only the editor plugin takes the scope `editor-plugin`, such as `fix(editor-plugin): Keep the dock's position`. Its changelog line then starts with `*(editor-plugin)*`. A PR that also changes the CLI doesn't take it. CI doesn't check this.
- Repo settings: squash-only merges, squash title `PR_TITLE`, squash message `BLANK`.
- `release-plz.toml`: `git_only = true`, `semver_check = false`, `features_always_increment_minor = false`, the default. In 0.x, `feat` and `fix` bump the patch version and a breaking change bumps the minor.
- The first release is v0.1, version `0.1.0`. Features after it ship as 0.1.x. v0.2 is the next major step, and so on through 0.x.
- v1.0 comes when gdarch is stable, useful to the Godot community, and complete in both the CLI and a Godot editor plugin.

### 16.3 Release PR (`release-plz.yml`)

Runs `release-plz release-pr` on every push to `main`, which bumps `Cargo.toml` and writes `CHANGELOG.md` from PR titles. It never runs `release-plz release`, because dist tags and publishes (16.4). It uses a GitHub App token (Contents and Pull requests read and write) minted with `actions/create-github-app-token` from two secrets, so CI runs on the release PR. The repo setting "Allow GitHub Actions to create and approve pull requests" is on.

release-plz counts a commit only when it changes a file that `cargo package` lists (`crates/release_plz_core/src/command/update/updater.rs`, `release-plz-v0.5.1`, lines 1011-1036). Any other commit opens no release PR and gets no changelog line. That is why the crate holds the editor plugin's code (18.1): a fix of the plugin alone opens the release PR like a fix of the CLI. The plugin and the CLI share one version, so that release also publishes a CLI that didn't change. The user chooses when to merge it.

After `release-pr`, when release-plz opened or updated a release PR, the job checks out its branch and runs the drift tests of Getting started and `llms-full.txt` with `GDARCH_UPDATE_DOCS` set. The GitHub Actions workflow on Getting started installs the release in `GDARCH_VERSION`, and a test fails until that line names the version in `Cargo.toml`. It also runs the test that writes the version into the editor plugin's `plugin.cfg` (14). When these files change, the job commits them as the app's bot user and pushes with the app token, so CI runs again. release-plz closes a release PR that has a commit by an author whose login doesn't end in `[bot]`, so a commit by any other author would close the PR. CI fails on release-plz's own commit and passes once the docs commit lands.

A second job, `release`, starts the release when the release PR merges. On each push it reads the package `version` from `Cargo.toml` in the pushed commit and its parent. When the version changed and the tag `vX.Y.Z` doesn't exist yet, it runs `gh workflow run release.yml --ref main -f tag=vX.Y.Z`. It fails without dispatching when the version isn't plain SemVer, because `release.yml` puts the tag into a shell command, or when the tag lookup fails. Only the release PR changes the package version, so no other merge releases anything. The job dispatches with `GITHUB_TOKEN` and `actions: write`. GitHub starts no workflow from that token's events, except `workflow_dispatch` and `repository_dispatch`, which always create runs. The `release-plz` concurrency group sits on the `release-pr` job only, because GitHub cancels a queued run when a newer one joins the group, and a cancelled release push would release nothing. A dispatch takes a branch, not a commit, so if another PR merges before the job runs, `Release` builds that newer `main`.

### 16.4 Release (`release.yml`, generated by dist)

```toml
dispatch-releases = true
targets = [
  "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu",
  "x86_64-apple-darwin", "aarch64-apple-darwin",
  "x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc",
]
installers = ["shell", "powershell"]
github-attestations = true   # false while the repo is private
unix-archive = ".tar.gz"
github-release = "announce"
global-artifacts-jobs = ["./editor-plugin"]
publish-jobs = ["./publish-crates"]
post-announce-jobs = ["./docs", "./itch"]
github-custom-job-permissions = { "docs" = { contents = "read", pages = "write", id-token = "write" }, "itch" = { contents = "read" }, "publish-crates" = { contents = "read", id-token = "write" } }
```

- `Cargo.toml` has a `[profile.dist]` that inherits `release` with thin LTO, which dist builds with and fails without.
- `unix-archive` makes the Linux and macOS archives `.tar.gz` instead of dist's default `.tar.xz`, because GDScript can't extract xz (18.4). Windows keeps `.zip`. The two formats are never published side by side. An archive grows by 47 to 60 %, about 1 MB.
- `checksum` keeps its `sha256` default. Every target builds on dist's default native runner, except `aarch64-apple-darwin`: dist 0.33.1 picks `macos-14`, which GitHub retired on 2026-11-02, so `github-custom-runners` sets `macos-15`. arm64 standard runners work in private repos on Free, so releases from the private repo build all six.
- Merging the release PR runs `Release` with `tag = vX.Y.Z` (16.3). A manual run from the Actions tab does the same, and `tag = dry-run` builds without releasing. If the run after a merge fails, fix the cause and run `Release` by hand with the tag, since the version is already bumped. dist checks the tag against `Cargo.toml`, then creates the tag and the GitHub Release with that version's `CHANGELOG.md` section.
- `github-release = "announce"` creates the Release only after the publish job succeeds.
- After the Release, the post-announce jobs deploy the docs and push to itch.io (16.6).
- `contents = "read"` is listed for `docs`, `itch` and `publish-crates` because a job-level `permissions` block drops every scope it doesn't list, and a called workflow can't ask for more than its caller grants.
- `editor-plugin.yml` is the `global-artifacts-jobs` entry. It runs after the six builds and before publishing, so a failure stops the release, and it also runs with `tag = dry-run`. It calls `just plugin-zip` on the built archives (18.8) and uploads the zip under an `artifacts-*` name, which dist's `announce` job attaches to the GitHub Release.

### 16.5 crates.io (`publish-crates.yml`)

- A `workflow_call` with a `plan` string input. It gets a token from `rust-lang/crates-io-auth-action` (trusted publishing) and runs `cargo publish --locked`. dist gives publish jobs `id-token: write` and `packages: write` by default, so `github-custom-job-permissions` sets `contents: read` and `id-token: write` for it (16.4).
- It skips when the repo is private, so nothing publishes before v0.1.
- It asks the crates.io API whether the version exists and skips if it does, which makes reruns safe and covers the hand-published 0.1.0.
- The crates.io trusted publisher names `release.yml`, because crates.io checks the caller's workflow filename.

### 16.6 itch.io (`itch.yml`)

- A `workflow_call` with a `plan` string input. It reads the tag from the plan's `announcement_tag` and downloads the six `gdarch-*.tar.gz` and `gdarch-*-windows-msvc.zip` archives from the Release with `gh release download`.
- It extracts each archive into a folder and runs `butler push <folder> "$ITCH_GAME:<channel>" --userversion X.Y.Z`.
- The installers aren't pushed, because they fetch the archives from the GitHub Release. The pattern of the Windows archives leaves out `gdarch-editor-plugin.zip`, which has no channel here and would fail the job.
- Channels are `linux-x86_64`, `linux-arm64`, `osx-x86_64`, `osx-arm64`, `windows-x86_64` and `windows-arm64`. itch.io tags each channel's platform from its name.
- It installs butler 15.32.0 from `broth.itch.zone` and checks the archive's SHA-256 before unpacking it. Bumping butler means updating the version and the hash.
- It needs the secret `BUTLER_API_KEY` and the variable `ITCH_GAME` (`user/project`).
- It skips when the repo is private, when `ITCH_GAME` is unset, or for a prerelease. It pushes on every release, even when the binary didn't change, so itch.io shows the same version as crates.io. butler uploads only the diff.
- `itch-plugin.yml` pushes the editor plugin's zip to the `editor-plugin` channel of the same project. The user starts it from the Actions tab with the release's tag, after the manual test (18.9), and no release starts it. It is a separate workflow because a called workflow sees its caller's event, and `release.yml` already runs on `workflow_dispatch`, so `itch.yml` couldn't tell the two apart.

### 16.7 Other workflows

- `links.yml` runs every Monday plus `workflow_dispatch`, with `just site-links`, after `astral-sh/setup-uv@v10`. On failure, `gh issue create` opens an issue labelled `broken-links`, or comments on the open one. It needs `issues: write`.
- `bench.yml` runs `just bench` on a `push` to `main` that changes the code, the dependencies or the recipes, and on `workflow_dispatch`, never on a PR, and is no required check. The job has `continue-on-error`, and the `--export-markdown` table goes to `$GITHUB_STEP_SUMMARY`. hyperfine comes from `[package.metadata.bin]`.
- Dependabot runs weekly for `cargo` (one grouped PR) and `github-actions`, with the commit prefix `chore(deps)`. Tools in `[package.metadata.bin]`, Zensical in `uv.lock` and butler in `itch.yml` and `itch-plugin.yml` are bumped by hand.

### 16.8 Setup and the v0.1 checklist

When implementation starts: the merge settings, the Actions PR setting, the GitHub App and its secrets, all the workflows above, Dependabot, a placeholder `Cargo.toml` and README, and `RELEASING.md`, which describes a normal release. The repo stays private, so nothing enforces PR-only changes. That stays a habit until v0.1.

The day v0.1 ships:

1. One PR fills in the `Cargo.toml` metadata (`description`, `repository`, `homepage`, `keywords`, `categories`, `readme`) and finishes the README.
2. Check that the open release PR's version is `0.1.0`, edit it if not, then merge it.
3. Make the repo public. Then one PR sets `github-attestations = true` in `dist-workspace.toml` and runs `dist generate`, because `actions/attest` fails in a private repo and dist adds no condition for it.
4. Create the `main` ruleset: restrict deletions, block force pushes, require linear history, require a PR with 0 approvals and squash only, and require the `check`, `test`, PR title and dist `plan` checks. The bypass list stays empty.
5. Set Pages to the "GitHub Actions" source.
6. Run `cargo publish --locked` locally with a crates.io token scoped to publishing new crates, then revoke the token.
7. Add the crates.io trusted publisher: `TeKrop/gdarch`, workflow `release.yml`.
8. Run `Release` with `tag = v0.1.0`. The publish job skips because 0.1.0 already exists, then the Release is created and the docs deploy.

The maintainer released v0.1 by hand this way. Later releases start when the release PR merges (16.3).

To publish on itch.io (16.6), create a project of kind "Tools" with a description, screenshots, links to the docs and the repo, and tags. Then add an itch.io API key as the `BUTLER_API_KEY` secret and the project as the `ITCH_GAME` variable. The next release pushes to it.

## 17. Build order

1. Package skeleton, `model`, and a `check` that returns an empty outcome. Toolchain files, lint table, `clippy.toml`, `deny.toml`, justfile and dev tool table.
2. `strata.toml` and the `arch` recipe.
3. `discover`, `script`, `scene` and `project`, with facts snapshot-tested on a fixture.
4. `graph`: resolution, dependencies, unresolved counts, tangles.
5. `rules/mod.rs` with the trait, `declare_rule!`, the registry and its tests, then `dependency-cycle`.
6. `config`: the file, presets, merge order, errors and warnings.
7. `output` with the four formats, and exit codes in `main.rs`.
8. The remaining built-ins by the checklist in 12.4, then `forbid/`.
9. `suppress`.
10. `baseline`: add `key` to `Violation`, read and write the file, match after suppressions, report `key`, `baselined` and `stale`, then `update_baseline` and `gdarch baseline [--add]`.
11. The CLI's `init` and `rule`, and the focus.
12. Docs generation, the drift test and the hand-written pages.
13. CI, release-plz, dist, publish and docs workflows.

## 18. The editor plugin

The editor plugin is a Godot addon, written in GDScript, with a dock that lists the violations, explains each rule in plain words and opens the file. It runs the `gdarch` binary and reads `check --format json`. The CLI computes every fact and holds every rule text.

It serves a developer who works with a coding agent and a beginner who uses no AI, with one display for both. It supports the Godot versions of section 1. Its interface is in English.

The first version changes no file of the project. Later work has its own issues: [acting on the project from the dock](https://github.com/TeKrop/gdarch/issues/411), planned for the next version, [translations](https://github.com/TeKrop/gdarch/issues/412), and [Godot's Android editor](https://github.com/TeKrop/gdarch/issues/414). The folder map, the comparison of two git states and markers in the script editor are out too.

### 18.1 Files

| Path | Holds |
|---|---|
| `editor/addons/gdarch/` | the plugin, with its `plugin.cfg` |
| `editor/tests/` | its tests (18.7) |
| `editor/project.godot` | makes `editor/` a project Godot opens, and turns GDScript warnings into errors |
| `editor/STORE.md` | the text of the store page (18.9) |

- `exclude` in `Cargo.toml` gets `"/editor/*"`, then `"!/editor/addons/"`. The crate holds the plugin's code, so release-plz counts its commits (16.3), and leaves out the rest of `editor/`. The prototype's 23 KB of code added 1.1% to the `.crate` file.
- The plugin's scripts name each other with relative `preload` paths, because `just plugin-lint` copies them out of `addons/` (18.7).
- `plugin.cfg` has the version of `Cargo.toml` (16.3).

### 18.2 Running gdarch

One script runs the binary. It takes a list of arguments and returns the exit code, stdout and stderr. It knows neither `check` nor the JSON, and runs one command at a time, so a later version can run `init` and `baseline` with it.

- It calls `OS.execute_with_pipe(path, arguments, false)` with an absolute path, which doesn't block the editor. It reads both pipes while the process runs, because a full pipe blocks gdarch for good.
- It never calls `OS.execute`. On Linux and macOS that builds a shell command and puts each argument in double quotes without escaping it (`drivers/unix/os_unix.cpp`, 4.7-stable, lines 888-898; 4.8-stable, lines 848-858), so a project folder with backticks in its name would run the command between them.
- On Linux, a missing binary still gives a process, which ends with code 9. So any exit code other than 0, 1 and 2 means gdarch didn't run properly.

A check runs `check --format json --quiet -o <file> <project root>`. The file is outside the project, in the system's temporary folder, and its name holds the editor's process ID, so two editors don't share it. The plugin deletes it after reading it.

### 18.3 Finding the binary

A binary is usable when `gdarch --schema-version` exits with 0 and prints a version the plugin reads. Each plugin version lists those versions, `[3]` at first. It doesn't try a newer one, since any change of shape bumps the version (10.3). The plugin runs the first usable binary of this list:

1. The `gdarch/binary_path` editor setting. When it is set and its binary isn't usable, the dock shows an error and looks no further.
2. `$CARGO_HOME/bin` when the variable is set, else `~/.cargo/bin`.
3. Each folder of `PATH`. An editor started from a desktop launcher can have a shorter `PATH` than a terminal, which is why step 2 exists.
4. The copy the plugin downloaded, in the pinned version only (18.4).

- Every path is absolute. An installed gdarch comes before the download, so the dock and the terminal give the same results.
- A binary of steps 2 and 3 that is too old, too recent or doesn't start is skipped.
- The plugin keeps the path it found. It looks again at startup, when the setting changes, when a check can't start the binary, and when the JSON has a `schema_version` it doesn't read. While no binary is usable, it also looks at each trigger of a check (18.6).

Without a usable binary, the dock shows one of these texts in place of the list:

| Case | Text |
|---|---|
| Nothing found | `This plugin needs gdarch, a command-line tool that checks your project.` |
| Too old | `gdarch 0.5.0 in ~/.cargo/bin is too old for this plugin.` |
| Too recent | `gdarch 0.9.0 in ~/.cargo/bin is newer than this plugin. Update the plugin, or download the version it was made for.` |
| Bad setting | `The gdarch set in the Editor Settings doesn't work:`, then the path and the reason |
| Doesn't start | `gdarch was found but didn't start`, then the path, the exit code, stderr and a `Copy details` button |
| No build for the platform | `There is no gdarch download for FreeBSD x86_64.` |
| Android or web editor | `gdarch doesn't run in this editor.`, with no action |

- The actions are `Download gdarch 0.6.0 (3 MB)`, `Choose a file...`, which fills the setting, and a link to the install page. A bad setting gets `Clear the setting` instead of the download. A platform with no build gets no download button, and its link goes to `cargo install`.
- `Doesn't start` adds a hint, worded as a possibility. Windows: `Smart App Control or an antivirus may have blocked it.` macOS: `macOS may have blocked it. The download was tested in CI only, never on a user's Mac.`, with a link to open an issue. Linux: `Your system may be too old for this build.`
- The plugin never suggests turning a protection off.

### 18.4 Downloading the binary

The plugin downloads one pinned version, the release it ships with, and only after a click. It uses the network for nothing else, so it never says that a newer version exists.

- **What it expects.** `download.cfg`, in the plugin's folder, holds the version, the URL, and the name, SHA-256 and size of each archive. The release writes it into the zip (18.8). In the repository the file doesn't exist, and the download is off.
- **The request.** The button becomes a progress bar with `Cancel`. `HTTPRequest` doesn't read the editor's proxy setting, so the plugin passes it, as Godot's own asset library does (`editor/asset_library/asset_library_editor_plugin.cpp`, 4.7-stable, lines 60-63; 4.8-stable, lines 62-65).
- **The steps.** Check the SHA-256, extract into a temporary folder next to the final one, make the file executable, run `--schema-version`, then rename the folder. The first check starts after that.
- **The SHA-256 comes before the extraction.** `PackedByteArray.decompress_dynamic` never returns when bytes follow the end of the gzip stream, because its inner loop doesn't stop on `Z_STREAM_END` (`core/io/compression.cpp`, 4.7-stable, lines 331-349; 4.8-stable, lines 349-367). The editor would freeze.
- **The extraction** is pure GDScript: `decompress_dynamic` and a tar reader for `.tar.gz`, `ZIPReader` for `.zip`. It takes about 50 ms, and runs on a `Thread`.
- **The folder** is `EditorPaths.get_data_dir()/gdarch/<version>/`. The plugin never deletes an old version, because another project on the machine may pin it. After an update of the plugin, the new pinned version needs a click again, unless an installed gdarch is usable.
- **A wrong SHA-256.** The plugin deletes the file, runs nothing and says `The download doesn't match the expected file`, with `Try again` and no way around it.
- **Any other failure.** `Couldn't download gdarch`, the reason in one line, `Try again` and a link to the install page. The plugin doesn't retry by itself. It gives up after 30 s without a byte, and the total time has no limit.

### 18.5 The dock

[A rough violations dock](https://github.com/TeKrop/gdarch/issues/405) has screenshots of the prototype this section describes.

**The slot and the tab.** The dock is an `EditorDock`, added with `EditorPlugin.add_dock`. Godot marks the class experimental (`doc/classes/EditorDock.xml`, 4.7-stable and 4.8-stable, line 2), so check it at each new Godot version. It sits at the bottom, and the user can drag it to a side, where the list and the places stack. Its title is `gdarch (3)`, with the number of violations the baseline doesn't accept, `gdarch` with none, and `gdarch (?)` when the results are out of date. Its `layout_key` is always `gdarch`: without one, Godot stores the dock's position under its title (`editor/docks/editor_dock.cpp`, 4.7-stable, lines 264-266; 4.8-stable, lines 283-285), which changes here. The dock never opens by itself and shows no popup.

**The top line** holds the `Check` button, the `Show accepted` box and the counts.

**The rules, on the left.** One row per rule, the rule with the most violations first, with its level icon, its count and its `title` (10.3). The dock picks the first rule.

**The picked rule, on the right.** Its explanation shows once, above its places: the `title`, the rule ID, the `problem`, the `help` and a link to `docs_url`. `help` and `docs_url` are the same in every violation of a rule, so the dock reads them from the first one. A project rule has neither, so its explanation shows no fix and no link. The dock renders the backticks of these texts.

**A place** is one row with the file name, the line number and the line of code. Its tooltip holds the full path and the `message`. The plugin reads the line of code from the file, at the `line` of the JSON, so it can be wrong until the next check when the file changed since.

**A tangle** is one row with the number of its members and of its `pairs`.

- Below it, the loop of `cycle` comes first, as numbered steps such as `1. DrawingAlgos.gd needs Global.gd, 17 places`. Each step is two neighbors of the list.
- The other pairs follow in a folded row, the pair with the fewest places first.
- A step or a pair unfolds into its places.
- The dock creates the rows of a pair when it unfolds. Pixelorama has a tangle with 4,713 `related` entries.

**Opening.** A single click on a place opens it:

| Place | Opens |
|---|---|
| a script | at its line |
| a `.tscn` | the scene, with `node` selected. It selects nothing when `node` is missing or the open scene has no such node, as with `dropped-scene-child`. |
| a `.tres` | in the Inspector |
| a folder | selected in the FileSystem dock |
| a tangle of files | its first file, at the top |

Only a real click opens something. When the dock restores the selection after a check, nothing opens, so it can't open from `Tree.item_selected` alone, as the prototype does.

**Other rows.** `stale`, `parse_warnings` and `warnings` each get a row below the rules when they aren't empty, with an explanation and their places on the right. Stale entries fail a run without any violation, which is why the dock shows them. The plugin holds these three texts, since they belong to no rule. `unresolved` isn't shown.

**Accepted violations** are hidden until the user ticks `Show accepted`.

**Nothing to report.** A green check icon and a green `No violations`, then the number of files checked and the gdarch version. When the baseline accepts violations, a last line says how many. This needs no violation outside the baseline, and `stale`, `parse_warnings` and `warnings` empty.

**The quiet line at the bottom** shows the version in use, `gdarch 0.6.0`, from the JSON's `version`, with the binary's full path as its tooltip. Without a `gdarch.toml` it adds `No gdarch.toml, using the recommended rules`, with a link to the configuration docs. There is no welcome screen.

**Ready for actions.** Each row keeps the whole JSON object it comes from, so a later action finds the rule, the path, the line and the baseline `keys`.

### 18.6 When a check runs

A check runs when the editor starts, after a save, when the editor window gets the focus back, and on the `Check` button.

- An automatic check waits 0.5 s after the last trigger. The button doesn't wait.
- One check runs at a time, with the button disabled. If a file changes meanwhile, one more check follows.
- `EditorFileSystem.filesystem_changed` covers saves, `gdarch.toml` included.
- The focus is a trigger of its own, for the files a coding agent writes outside the editor. Godot scans when it gets the focus back (`editor/editor_node.cpp`, 4.7-stable, lines 1049-1056; 4.8-stable, lines 1124-1131), but for a modified file it hasn't loaded, the scan doesn't emit `filesystem_changed` (`editor/file_system/editor_file_system.cpp`, 4.7-stable, lines 1018-1026 and 1081; 4.8-stable, lines 1015-1023 and 1079).
- The plugin doesn't watch files while the editor is in the background. The button covers that case.

**When new results replace the old ones**, the dock keeps the picked rule, the unfolded rows, the scroll position and `Show accepted`. If the picked rule has no violation left, it picks the first rule. Nothing is kept when the editor restarts.

**A check that fails** shows an error banner at the top:

| Case | Banner |
|---|---|
| Exit code 2 | gdarch's message as it is. Saving the fixed file runs the check again. |
| Any other code than 0 and 1, or output the plugin can't read | `gdarch failed`, the exit code, `Copy details` and a link to open an issue |
| No end after 60 s | The plugin stops the process, then shows the banner above |

A check that can't start the binary, or whose `schema_version` the plugin doesn't read, first looks for a binary again (18.3).

**Results that are out of date** turn gray and stay clickable. After a failure, the banner adds `Showing the results of the last check that worked`. With automatic checks off and a changed file, a line next to the button says `Files changed since the last check`. A normal check turns nothing gray.

**Settings.** Both are in the Editor Settings, since the Project Settings would write to `project.godot`. The 0.5 s and the 60 s are fixed, and rules are configured in `gdarch.toml` only.

| Setting | Default | Does |
|---|---|---|
| `gdarch/check_automatically` | on | Off, only the button runs a check |
| `gdarch/binary_path` | empty | Names the binary to run (18.3) |

### 18.7 Tests

The tests are a plain GDScript script with no test addon, run with `godot --headless --editor --script`. It loads every script of the plugin, runs the `test_*` functions and exits with 1 on a failure. Move to GdUnit4 if the tests become hard to write.

- `--editor` is required, because `EditorDock` can't be created without it. `--import` can't serve as a check, because it exits with 0 on a broken script.
- They cover a real `gdarch` and its JSON, the choice of the binary, the dock filled from fixed JSON, with a tangle and a clean project among the cases, and the download from a local server. The download uses a zip made by `just plugin-zip`, and covers the normal case, a wrong SHA-256 and a cancel.
- 16.1 lists the systems and Godot versions they run on.

`just plugin-lint` checks the plugin's own code:

- It copies the plugin's folder to the root of a temporary project, because gdarch flags nothing under `addons/` (2.3). There it runs the repository's gdarch with `preset = "strict"` and `--error all`, since strict puts its extra rules at `warn`, which doesn't fail a run. There is no baseline. A legitimate case gets a `# gdarch:allow` with its reason.
- It runs GDQuest's `gdscript-formatter --check`, at a pinned version.

**By hand, before each upload** (18.9): the rendering, a click with a real mouse on a script, a scene and a resource, the focus coming back after a file changed outside the editor, and a dock dragged to a side and back.

### 18.8 The zip

`just plugin-zip <folder of the archives>` writes `download.cfg`, adds `LICENSE` and makes `gdarch-editor-plugin.zip`, which holds `addons/gdarch/`. It fails when one of the six archives is missing. The file has no version in its name, so its `releases/latest/download/` link never changes. 16.4 says how a release builds and attaches it.

Every release builds the zip. The user uploads it only when the plugin's folder changed since the last upload, or when the pinned gdarch brings something to the dock.

A change under `editor/addons/` opens the release PR and gets a changelog line (16.3). A change to the tests, `project.godot` or `STORE.md` alone doesn't, and ships nothing to users.

### 18.9 The store, itch.io and publishing

The user uploads the zip to the [Godot Asset Store](https://store.godotengine.org/) by hand. `editor/STORE.md` holds the page's text, in English:

| Field | Value |
|---|---|
| Name, type, license | `gdarch`, "Addon", MIT |
| Godot versions | minimum 4.7, maximum `4.8.x` |
| Summary, 500 characters at most | `Find scripts and scenes that depend on each other too much, and learn how to fix them.` |
| Description, 20,000 characters at most, in Markdown | what the dock shows, that the plugin changes no file, the download on a click with its SHA-256 check, what CI doesn't cover on macOS (18.10), and links to the docs and the issues |
| Source code and documentation URLs | both filled in |
| Tags | 1 to 10, of which users see 5. A tag can't be the asset's name, and reuses the form of an existing tag, singular or plural. Pick them when writing `STORE.md`. |
| "This asset uses AI generated assets and/or code" | It asks how the plugin was made. Ticked if an AI agent wrote some of its code, which "AI Usage Explanation" then says. The explanation can add that the plugin calls no model. |
| Thumbnail | 16:9, cropped to the dock, recognizable at a small size and not mostly text |
| Screenshots | the list of rules, a tangle and a clean project, from an open source project, not teklondike |
| Left out | video, featured image, donation. Reviews stay on. |

Images are `.webp`, 1920x1080 recommended, 1280x720 at least, 600 KB at most. The screenshots live in `docs/src/assets/`, and `STORE.md` points to them, since the docs page shows the same ones.

`RELEASING.md` gets these steps, for a version to publish:

1. Download the zip from the GitHub Release.
2. Install it in a new project, on 4.7 and on 4.8.
3. Click `Download gdarch`, then open a violation in a script and one in a scene. Go through the manual checklist of 18.7.
4. If something fails, stop. Merge the fix with the scope `editor-plugin` (16.2), then merge the release PR it opens, and start again with that release.
5. Upload the zip to the store, with the version and the changelog lines that start with `*(editor-plugin)*`, from every release since the last upload. Add the CLI's lines that change what the dock shows.
6. Run `itch-plugin.yml` with the same tag (16.6).
7. Update `STORE.md` and the screenshots if the dock changed.

It also gets these notes:

- Leave "Stable" unticked until someone confirms the plugin on a real Mac and a real Windows PC. The store then warns users before the download.
- Setting the asset to "public" sends it to a manual review by moderators, which can take some time. Keep it a draft until the plugin works, because the store rejects an asset that doesn't.
- Update the maximum Godot version when gdarch supports a new one.
- Once, after the store page is online: put its link first on the docs page, then run `docs.yml` by hand.
- The butler version and hash are in two files, `itch.yml` and `itch-plugin.yml`.

The form and the [guidelines](https://store.godotengine.org/guidelines/) were read on 2027-01-01.

### 18.10 What nobody tested

- **macOS.** No Mac is available for manual tests. CI runs the tests on a macOS arm64 runner, which shows that the extraction and the launch work there. It doesn't show that Gatekeeper stays silent on a user's Mac, that the dock looks right, or that an Intel Mac works. From the sources, Gatekeeper should not block the download: Godot sets no quarantine attribute, and the arm64 binary has the ad hoc signature Apple silicon requires. A copy downloaded with a browser is quarantined. Look for a volunteer before the first version, without waiting for one. The download stays on, and the dock, the docs page and the store page say it was tested in CI only.
- **Windows.** CI runs the tests there too, but nobody tried the plugin on a user's PC. Godot writes no Mark of the Web, so SmartScreen should not appear. Smart App Control can still block the binary, which isn't signed. Reopen the question of signing if users report blocks.
- **Snap, Flatpak and Steam.** They should work and have no special code. Inside the Snap, only a downloaded copy can run. Flatpak needs an absolute path, which the plugin always uses.
- **The tests themselves.** They pass on the Linux, Windows and macOS runners. The `--import` behavior was seen on Godot 4.8 only, the triggers of 18.6 and the selection of a `[connection]`'s `from` node come from the engine source, and the download was never tried over a real `HTTPRequest`.

### 18.11 Build order

1. `schema_version` 3 and `output-v3.json`: `rules`, `cycle`, `pairs` and `node` (10.3), with the 29 `problem` texts and the rewritten `summary` and `help` (12.3).
2. `.tar.gz` archives (16.4), released before the first plugin version, with a line in the release notes. Try a real download from Godot with that release.
3. `editor/` with its project, the script that runs gdarch (18.2), the search for a binary (18.3), the tests and their CI job.
4. The dock (18.5), then its triggers, failures and settings (18.6).
5. The download (18.4), `just plugin-zip`, `editor-plugin.yml` and the version in `plugin.cfg`.
6. The docs page (15.2), `STORE.md`, `itch-plugin.yml` and `RELEASING.md`, in the release that holds the first plugin version.

## Reading notes

Places where the tickets left a gap or disagreed, and the reading this spec takes.

- **25 rules, not 22.** [Rules for the gaps in the teklondike audit](https://github.com/TeKrop/gdarch/issues/17) counted "18 to 22, strict adds 12" without `folder-cycle`, which [Folder-level dependency cycles](https://github.com/TeKrop/gdarch/issues/16) had added. [Which import-linter contracts gdarch offers](https://github.com/TeKrop/gdarch/issues/109) added `protected-use`. Every amendment together gives 11 in `recommended`, 13 more in `strict`, and `allowed-autoloads`. [Split class-ref cycles out of dependency-cycle into a strict rule](https://github.com/TeKrop/gdarch/issues/190) added `class-ref-cycle`. `folder-cycle` moved from `strict` to `recommended` because its sources are verified, as `dependency-cycle`'s are. [Revisit the forbidden contract for "A may not use X"](https://github.com/TeKrop/gdarch/issues/297) added `forbidden-use`, which #109 had rejected: a layer stack puts each file in one layer of one order, so banning A from B and C from D also bans A from D and C from B, and `protected-use` warns on every folder its `allow` lists only to leave one out.
- **The `std::fs` ban** was handed to [Speed targets and a cache-ready pipeline](https://github.com/TeKrop/gdarch/issues/27) after it closed, and nobody decided it. The user decided it while this spec was written: ban, with `discover`, `config` and `baseline` exempt (12.7, 13.4).
- **Threshold key names.** Config uses `max` for every single-threshold rule, following an example and the "named after the threshold" rule in [Config format and preset selection](https://github.com/TeKrop/gdarch/issues/7).
- **Cycle baseline entries.** "Keyed by rule ID, from-file and to-file" maps to the entry shape as `path` = from-file and `key` = to-file.
- **Per-rule baseline keys** for rules the baseline ticket didn't name one by one follow its categories: node path rules key on the path or call as written, `editable-children` on the subscene path, `static-var` on the variable name, depth rules on `depth`.
- **Tangle fields in JSON.** The tickets say `json` "lists the member files and every dependency" without naming fields. This spec adds `members` and puts dependencies in `related` with target and mechanism.
- **`--schema-version`.** [Output formats and exit codes](https://github.com/TeKrop/gdarch/issues/9) decided it, and the flag table in [The command-line interface](https://github.com/TeKrop/gdarch/issues/38) doesn't list it without removing it. This spec puts it on the top-level command next to `--version`.
- **`thiserror`.** [Code layers and use cases](https://github.com/TeKrop/gdarch/issues/23) handed the question to the toolchain ticket, which didn't answer it. The `Error` enum stays hand-written, as the code layers ticket proposed.
- **Four `pub` functions.** The CLI ticket added `init_config` and `rule_docs` to `check` and `update_baseline`. `missing_docs` covers all four, and has been on since the #43 follow-ups.
- **Fixture rules.** [Code layers and use cases](https://github.com/TeKrop/gdarch/issues/23) lists ten graph rules. `signal-bubbling`, `allowed-autoloads` and `missing-resource-path` also need more than one file, so they get fixtures too.
- **`folder-cycle` history.** Its `folders` setting, its pair unit and its "smaller direction" output were all replaced. Only the final model is in 5.3.
- **`editable-children` exceptions.** Its ticket says exceptions go through "a suppression with a reason", but `.tscn` files can't hold suppressions ([Suppressions and config-side ignores](https://github.com/TeKrop/gdarch/issues/35)). Exceptions use `exclude` or the baseline.
- **`dropped-scene-child` split from `editable-children`.** [A rule for subscene children Godot drops on save](https://github.com/TeKrop/gdarch/issues/199) moved the no-tag case out of `editable-children` into its own rule in boundaries, next to `missing-resource-path`, in `recommended` at `error`. Its source is the engine code at the `4.7-stable` tag, a verified source. The baseline key stays the subscene path.
- **Families of the abmarnie rules.** [Scene-structure rules from abmarnie's advice](https://github.com/TeKrop/gdarch/issues/15) gave no family. `scene-inheritance-depth` goes in coupling, next to `script-inheritance-depth`, and `editable-children` in node access.
- **Config warnings in JSON** have `path` and `message`. The tickets name the `warnings` list but not its fields.
- **Build order.** The code layers ticket's eight steps stop at the baseline. Steps 6, 11, 12 and 13 here add config, the other commands, docs and CI in pipeline order.
- **`hyperfine`** is named for `just bench` but had no pin. It goes in `[package.metadata.bin]` with the version picked at implementation.
- **Engine names.** gdarch embeds names from the `extension_api.json` of each supported version, plus the constants and functions of `@GDScript` from `godot --doctool`, which the extension API leaves out. How the embedded list is generated is an implementation detail. The class list also holds the builtin types, the global enums and `Variant`, so `var e: Error` is no unresolved name.
- **Unresolved names** (4.4). "A target name" is read as any bare name: one in type position (an `extends` target, a type hint, the type after `is` or `as`) and one used as a value (`Rocket.new()`, `position`). In type position, an ancestor's inner class, enum or constant resolves it. As a value, any ancestor member does. A name inside an inner class walks that class's `extends` chain, then each enclosing class's, then the file's. A class with no `extends` inherits `RefCounted`. When the walk meets a script that failed to parse, the file itself included, or a base it can't follow (a missing class, a file that isn't a project script, a sibling inner class, a class `extension-classes` lists), the name counts as nothing, since that class may declare it. A name naming an autoload whose file is missing counts as a missing path. Two readings differ from Godot 4.7, which #93 probed. An enclosing class's `var`, `func`, `signal`, `static var`, `static func` and engine members resolve inside an inner class, though Godot rejects them there. A sibling inner class as a base stops the walk, so names inside the subclass count as nothing. Both only change the result on code that Godot refuses to parse, and the editor already reports it. #94 would have matched Godot, and the user closed it: on seven real projects it changed no output. The user picked the value reading in #48, and #91 added the inheritance walk.
- **Unresolved paths** (4.4). "A path names a missing file" is read as a file that isn't on disk. A file on disk that isn't a project file (`icon.png`, an excluded script) resolves to nothing, and so does a folder. An unknown `uid://` counts as unresolved, since gdarch reads the uids of imported files from their `.import` files. An `ext_resource` with a known uid of such a file resolves to nothing whatever its `path` says.
- **Unresolved in the output** (4.4). "Unresolved items stay in the output" is read as the `json` `unresolved` list (10.3). The user picked this in #48.
- **`.gdignore` targets** (4.4). A path into a `.gdignore` or dot folder counts as unresolved even when the file is on disk, since Godot doesn't import it and an export leaves it out. The user picked this in #48. `missing-resource-path` reads "names no file or folder" literally instead (#191): a path below a `.gdignore` folder is on disk, so it isn't reported. A dot folder is still reported.
- **Constant `load` paths** (4.4). "A `load` path that is a literal" is read to include a constant that one string literal sets. A `load` or `preload` of `Class.NAME`, where `Class` is a project class or a singleton autoload, or of a bare `NAME` that no parameter or local hides, follows the constant. The search starts at `Class`'s script, or for a bare name at the class the call sits in and then each class around it, and walks up the `extends` chain to the first class that declares `NAME`. When that declaration is such a `const`, its string resolves like the same literal written at the call, so a relative `preload` path starts at the calling script's folder, as `GDScriptAnalyzer::reduce_preload` joins it to the preloading script's folder (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 4723-4745; 4.8-stable, lines 4790-4812). Any other declaration, or none, leaves the call unresolved, and so does any other argument, such as `A if c else B`. When the walk meets a script that failed to parse, at the declaring class or before it, the call resolves to nothing, as for names, since that class may declare `NAME`. Only a `const` counts, since GDScript rejects an assignment to one. #215 added it.
- **Unparsed scenes.** A syntax error in a `.tscn` or `.tres` file is a parse warning and counts as `unparsed`, like a script's. So is an `ext_resource` entry without `path`, `type` or `id`, with Godot's message, such as `Missing 'type' in external resource tag`. Godot rejects the whole file with `ERR_FILE_CORRUPT` (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 466-485; 4.8-stable, lines 457-473). gdarch still reads the rest of the file, and an entry with an `id` and a `path`. So is a `SubResource("...")` whose id no `[sub_resource]` entry above it declares, with the message `Unknown sub-resource id: <id>`. This holds in a section header too, since Godot parses the headers after the first section with its resource parser (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 287, 380, 403, 532 and 646; 4.8-stable, lines 289, 381, 399, 519 and 626). It reads the first section's header before that parser knows sub-resources, and fails to load the id as a path instead (4.7-stable, lines 1194 and 1203-1205; 4.8-stable, lines 1164 and 1173-1175), with `Can't load resource at path` (`core/variant/variant_parser.cpp`, 4.7-stable, lines 1116 and 1124-1173; 4.8-stable, lines 1047 and 1052-1101). gdarch reports `Unknown sub-resource id: <id>` there too. An entry's properties may use its own id, but its header may not. Godot fails without a message (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 114 and 630; 4.8-stable, lines 115 and 610). gdarch reads on. So is a `[node]` without a `name` at Godot 4.8, with Godot's message `Missing 'name' field from node tag`: `_parse_node_tag` fails with `ERR_FILE_CORRUPT` (`scene/resources/resource_format_text.cpp`, 4.8-stable, lines 201-207). At 4.7 it skips the missing name and reads on, so gdarch reports nothing (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 202-204; 4.8-stable, lines 201-207). gdarch skips the nameless node and reads the rest at both versions. So is a `[connection]` without `from`, `to`, `signal` or `method`, with Godot's 4.7 message for the first one missing in that order, such as `missing 'method' field from connection tag`. Godot rejects the whole scene with `ERR_FILE_CORRUPT` (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 312-334; 4.8-stable, lines 313-335, where the message starts with `Missing`). gdarch skips the connection and reads the rest. A `^"..."` literal is a syntax error, since Godot's scene format has none. A 3.x `@"..."` StringName still reads (`core/variant/variant_parser.cpp`, 4.7-stable, lines 263-266 and 509; 4.8-stable, lines 264-267 and 510). The warning names the first error in the file. One in `project.godot` stays silent.
- **`[[forbid]]` keys after the regex.** [The baseline key of a project rule violation](https://github.com/TeKrop/gdarch/issues/325) changed the key text of one rule kind and kept `baseline_version` at 1, since the file format doesn't change. A baseline written with regex keys (`print(`) gets stale entries (9.4) once its rules are rewritten, and `gdarch baseline --add` records the new keys. A version bump would have made every older baseline an error, even one with no `[[forbid]]` entry.
- **Glob matching.** Only `ignore` is named, for the walk and gitignore patterns. Matching the other config globs is an implementation detail.
- **Quotes** in every source still need checking against the `/en/4.8/` pages before a rule page cites them. The abmarnie quotes were checked on 2026-11-15.
- **Editor plugin.** [How the editor plugin gets its binary](https://github.com/TeKrop/gdarch/issues/406) says macOS was not tested, and [Testing, packaging and listing the editor plugin](https://github.com/TeKrop/gdarch/issues/409) changed that to "in CI only", so 18.3 rewrites the hint the dock shows. The second ticket also left all of `editor/` out of the crate, and [How a change to the editor plugin alone gets released](https://github.com/TeKrop/gdarch/issues/432) put `editor/addons/` back in (18.1). The tickets leave three details open, which this spec fills in: the temporary file's name follows the prototype (18.2), the plugin holds the texts of the rows for stale entries and warnings (18.5), and `just plugin-lint` runs in the Linux CI job (16.1).

## Decision index

| Ticket | Covers |
|---|---|
| [Which GDScript parser to use from Rust](https://github.com/TeKrop/gdarch/issues/2) | gdsyntax, the adapter |
| [What counts as a dependency edge](https://github.com/TeKrop/gdarch/issues/3) | vertices, mechanisms, signal flows |
| [How .tscn, .tres and project.godot encode architecture](https://github.com/TeKrop/gdarch/issues/4) | scene format facts |
| [Catalog of statically checkable Godot practices](https://github.com/TeKrop/gdarch/issues/5) | the 61 practices |
| [How other architecture linters model rules and config](https://github.com/TeKrop/gdarch/issues/6) | rule model prior art |
| [Config format and preset selection](https://github.com/TeKrop/gdarch/issues/7) | `gdarch.toml` |
| [The v0.1 rule list](https://github.com/TeKrop/gdarch/issues/8) | rules and sources |
| [Output formats and exit codes](https://github.com/TeKrop/gdarch/issues/9) | formats, JSON, exit codes |
| [Measure parser false errors on Godot's test scripts](https://github.com/TeKrop/gdarch/issues/10) | parser measurement |
| [The shape of project rules](https://github.com/TeKrop/gdarch/issues/11) | `[[forbid]]`, its regex replaced by #310 |
| [What to learn from broquel](https://github.com/TeKrop/gdarch/issues/12) | prior art |
| [What to learn from gdhealth](https://github.com/TeKrop/gdarch/issues/13) | prior art, discovery |
| [Scene-structure rules from abmarnie's advice](https://github.com/TeKrop/gdarch/issues/15) | scene inheritance, editable children |
| [Folder-level dependency cycles](https://github.com/TeKrop/gdarch/issues/16) | `folder-cycle` |
| [Rules for the gaps in the teklondike audit](https://github.com/TeKrop/gdarch/issues/17) | four more rules |
| [How Rust linters build their documentation sites](https://github.com/TeKrop/gdarch/issues/18) | docs prior art |
| [The documentation site](https://github.com/TeKrop/gdarch/issues/19) | mdBook site |
| [How Rust linters lay out their code](https://github.com/TeKrop/gdarch/issues/20) | layout prior art |
| [Rust toolchain, lints and dev tools for a new CLI](https://github.com/TeKrop/gdarch/issues/21) | tooling prior art |
| [How to release a Rust CLI from PRs](https://github.com/TeKrop/gdarch/issues/22) | release prior art |
| [Code layers and use cases](https://github.com/TeKrop/gdarch/issues/23) | modules, `Rule`, contributor workflow |
| [Toolchain, lint levels and justfile recipes](https://github.com/TeKrop/gdarch/issues/24) | toolchain, lints, justfile |
| [CI checks, versioning and the release workflow](https://github.com/TeKrop/gdarch/issues/25) | CI, release, crates.io |
| [How fast Rust analyzers avoid repeated work](https://github.com/TeKrop/gdarch/issues/26) | cache prior art |
| [Speed targets and a cache-ready pipeline](https://github.com/TeKrop/gdarch/issues/27) | speed, determinism, purity |
| [Clippy and architecture-lint advice for Rust projects](https://github.com/TeKrop/gdarch/issues/28) | lint prior art |
| [Extra clippy lints and module-direction checks](https://github.com/TeKrop/gdarch/issues/29) | extra lints, cargo-strata |
| [Suppressions and config-side ignores](https://github.com/TeKrop/gdarch/issues/35) | allows, `exclude` |
| [The baseline file and how a run uses it](https://github.com/TeKrop/gdarch/issues/36) | baseline |
| [What one dependency-cycle violation covers](https://github.com/TeKrop/gdarch/issues/37) | tangles |
| [The command-line interface](https://github.com/TeKrop/gdarch/issues/38) | commands, focus |
| [Folder cycles as tangles](https://github.com/TeKrop/gdarch/issues/39) | folder tangles |
| [What folder-cycle compares by default](https://github.com/TeKrop/gdarch/issues/40) | siblings at every depth |
| [Which import-linter contracts gdarch offers](https://github.com/TeKrop/gdarch/issues/109) | independent layers, `protected-use` |
| [Revisit the forbidden contract for "A may not use X"](https://github.com/TeKrop/gdarch/issues/297) | `forbidden-use` |
| [Chart project rules that match the syntax tree](https://github.com/TeKrop/gdarch/issues/310) | matchers replace the `[[forbid]]` regex |
| [The set of project rule matchers](https://github.com/TeKrop/gdarch/issues/315) | the first four matchers, what stays out |
| [The shape of a project rule table without regex](https://github.com/TeKrop/gdarch/issues/316) | `[[forbid]]` fields, violations |
| [How a pattern names the callee and its receivers](https://github.com/TeKrop/gdarch/issues/317) | `call` and `emit` entries |
| [What a config that keeps the regex fields gets](https://github.com/TeKrop/gdarch/issues/318) | removed keys, `config-v2.json` |
| [The baseline key of a project rule violation](https://github.com/TeKrop/gdarch/issues/325) | `[[forbid]]` keys |
| [How a class or scene_property entry is written](https://github.com/TeKrop/gdarch/issues/326) | `class` and `scene_property` entries, `*` |
| [Does a class declaration match the class matcher](https://github.com/TeKrop/gdarch/issues/327) | declarations never match |
| [A [[forbid]] matcher for the node types of a scene](https://github.com/TeKrop/gdarch/issues/371) | `class` reads node types |
| [Specify the write, func, var and load matchers of [[forbid]]](https://github.com/TeKrop/gdarch/issues/418) | `write`, `func`, `var` and `load` |
| [[[require]]: a script that declares or calls X must also call Y](https://github.com/TeKrop/gdarch/issues/395) | `[[require]]` asks for a call, `[[companion]]` takes its old form |
| [Replace fan-in and fan-out with overloaded-script, for large scripts with many dependencies](https://github.com/TeKrop/gdarch/issues/374) | `overloaded-script` |
| [Do not flag a private static var](https://github.com/TeKrop/gdarch/issues/375) | `static-var` passes private names |
| [Extracting a gdarch archive inside Godot](https://github.com/TeKrop/gdarch/issues/403) | `.tar.gz` and `.zip` in GDScript |
| [Running a gdarch binary from the editor](https://github.com/TeKrop/gdarch/issues/404) | `execute_with_pipe`, `PATH`, Gatekeeper, SmartScreen |
| [A rough violations dock](https://github.com/TeKrop/gdarch/issues/405) | the dock's layout |
| [How the editor plugin gets its binary](https://github.com/TeKrop/gdarch/issues/406) | search order, download, archive format |
| [Plain-language explanations of the rules](https://github.com/TeKrop/gdarch/issues/407) | `rules` in the JSON, `problem`, plain words |
| [How the dock behaves](https://github.com/TeKrop/gdarch/issues/408) | triggers, failures, settings |
| [Testing, packaging and listing the editor plugin](https://github.com/TeKrop/gdarch/issues/409) | `editor/`, tests, zip, store, itch.io |
| [How a change to the editor plugin alone gets released](https://github.com/TeKrop/gdarch/issues/432) | `editor/addons/` in the crate, the `editor-plugin` scope |
| [What the JSON adds for the dock](https://github.com/TeKrop/gdarch/issues/413) | `cycle`, `pairs`, `node`, `output-v3.json` |
| [The editor plugin's page on the docs site](https://github.com/TeKrop/gdarch/issues/415) | `editor-plugin.md` |
