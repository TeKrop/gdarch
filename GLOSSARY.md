# Glossary

**Rule**
One architectural check with a stable ID. Given the same project, it always reports the same violations. A rule is either a built-in rule or a project rule.

**Source**
The published reference a built-in rule is based on, such as a GDQuest guide or a page of the official Godot docs.

**Strength**
How strongly a source backs a rule. A verified source states the practice the rule checks. A loose source only points in its direction, for example without giving a number.

**Family**
The group a built-in rule belongs to: coupling, boundaries, node access or signals. It changes no result of a check. The docs group the rules index and the sidebar by family, and `check --statistics` counts the violations by family. There a project rule's violations count under `project rules`, and stale baseline entries under `baseline`.

**Preset**
A named bundle of rules, with default settings, that a user can enable in one line.

**Level**
How much a rule's violations count: off, warn or error. Only violations at error fail a check.
_Avoid_: severity

**Threshold**
A number a rule compares against, such as a maximum number of dependencies. Each rule has a default and the user can override it.

**Violation**
One place in the project where a rule's check fails: a line, a file, or a tangle.

**Suppression**
A note in a script, next to a violation, that tells the tool to ignore that one violation of the rules it names. It must give a reason.

**Exclusion**
A list of files in the config on which one rule reports no violations. The rule still sees the files and counts their dependencies.
_Avoid_: ignore, exemption

**Exempt file**
A file that matches a rule's `exempt` globs. On a cycle rule, the rule drops the file's dependencies, so the file is in no tangle, and on `overloaded-script` the file isn't counted as a target.

**Focus**
The files and folders named on the command line for one check. A focused check still analyzes the whole project, and reports only the violations that touch the focus.
_Avoid_: filter, scope, target

**Baseline**
A recorded snapshot of a project's existing violations. Each entry names a rule, a project file and what the violations are about, with no line, and says how many of them it accepts. A check accepts the violations in the baseline and reports new ones.

**Stale entry**
A baseline entry that accepts more violations than the project now has, or that matches none. A stale entry fails a check, so the baseline only shrinks as violations get fixed.

**Built-in rule**
A rule that ships with the tool and cites at least one source.

**Project rule**
A rule a user writes for their own project, as a `[[forbid]]`, a `[[require]]` or a `[[companion]]` table. A forbid rule names code its files must not hold, through one or more matchers. A require rule names a call that each script which declares a method or makes another call must also make. A companion rule gives each source file a companion file or folder, such as a test suite. A project rule cites no source.

**Matcher**
A kind of code a project rule can name. A forbid rule has eight: a call, a class name (in code or as a node's type), a signal emit, a scene property, a field write, a declared method, a declared member variable or a loaded file. The `when` of a require rule takes a declared method (`func`) or a call. Each matcher takes a list of names as the code writes them, such as `Time.get_*` or `*.finished`, except the loaded file, which takes path globs. A matcher reads facts, never the text of a line, so a string or comment never matches, and a call split over two lines matches once.

**Project file**
A `.gd`, `.tscn` or `.tres` file the tool analyzes. It is one vertex of the dependency graph.
_Avoid_: node, module, unit

**External file**
A project file under `addons/`. Rules can count dependencies into it but never flag code inside it, and gdarch doesn't count its unresolved references.

**Test file**
A project file that the config lists in `test-files`: a test suite, a test scene or a helper they use. It stays in the dependency graph, but `unused-file` doesn't count it as a user, a few rules never flag it, and `member-by-name` flags only public names in it.

**Reference**
One place where a script, scene or resource names another file or class, as the file writes it. A reference that resolves to a project file becomes a dependency.

**Dependency**
One place where a project file uses another, with its mechanism and confidence.
_Avoid_: edge, link, reference

**Tangle**
A set of two or more project files, or of two or more folder groups, in which every member reaches every other through dependencies. Every dependency between two of its members lies on a cycle.
_Avoid_: cycle, cluster, strongly connected component

**Signal flow**
The link from the project file that declares a signal to the project file that handles it. It is not a dependency.

**Receiver**
The object a signal belongs to in a connection or emit, `$Player` in `$Player.died.connect(h)`, or the object a `call()`, `set()` or `get()` runs on. It is `self` when none is written. gdarch infers what it is from the script, a type hint, a value, a node lookup or an engine getter, then each member read on it, and for a `call()`, `set()` or `get()` each element too. A connection whose receiver gdarch can't infer is unresolved.

**Node access**
One node lookup in a script: `$Path`, `%Name`, `get_node()`, `get_node_or_null()`, `has_node()`, `get_parent()`, `find_child()`, `find_children()` or `get_tree().root`, with the expression it is called on, the path as written, and how the script uses the node it returns: as a value, only tested for null or compared, or by reading a member on it, with the call that ends that member chain. A lookup called on an expression other than `self` is a foreign lookup.

**Layer**
A named group of project files, declared by the user as one entry in an ordered stack. Its files may depend on files in the layers below it, never on a layer above it. In an ordinary layer they may also depend on each other. An independent layer splits into layer items, which must not depend on each other. A file in no layer is unrestricted.
_Avoid_: tag, module, package

**Layer item**
One part of an independent layer: a folder or file the layer lists, or each folder or file that a listed pattern matches. A layer item must not depend on another item of the same layer.
_Avoid_: module, member, sibling

**Protected files**
Project files that only the files allowed to use them, and the protected files themselves, may depend on.
_Avoid_: private module, internal files

**Port**
A script that says what the game needs, such as saving a score, declared in `port-only-use`. Code names the port, never the adapter behind it.

**Adapter**
A script that `extends` a port, directly or through another adapter, and does the work with one technology.

**Wiring script**
A script that chooses adapters: it creates them and hands them to the code that uses them, which is dependency injection. Seemann calls such a place the composition root. Scenes and autoloads also choose adapters.
_Avoid_: factory

**Folder group**
One of the parts of a folder that are compared with each other: a subfolder together with every project file below it, or the project files sitting directly in the folder. Every folder, the project root included, splits into folder groups this way. External files are in no folder group.
_Avoid_: group, package, module

**Two-way link**
Two folder groups of the same folder that depend directly on each other. Its small side is the direction with fewer file pairs. The two are always in the same tangle, but a tangle can hold no two-way link.
_Avoid_: mutual dependency, bidirectional dependency

**Instability**
How much a folder group depends on other files rather than being depended on, from 0 to 1. It is the number of its files that depend on files outside it, divided by that number plus the number of files outside that depend on it. The definition is Robert C. Martin's, for packages.
_Avoid_: coupling score

**Event bus**
An autoload whose script declares only signals, so distant nodes can emit and connect without holding references to each other.
_Avoid_: signal bus, Events singleton

**Subscene**
A scene instanced as a node inside another scene. Its own children belong to it, not to the scene that instances it.
_Avoid_: child scene, nested scene, prefab

**Inherited scene**
A scene whose root node is an instance of another scene, the base scene, so it starts as a copy of the base and overrides it. The base may be another scene or an imported model.
_Avoid_: derived scene, scene subclass

**Composed tree**
A scene's nodes as Godot builds them at run time: the nodes the scene writes, its base scene's composed tree under its root, and each subscene's composed tree at its instance. gdarch resolves node lookups against it.
_Avoid_: flattened tree, full tree

**Report**
An HTML page the tool writes about one project. It shows facts about the project's architecture next to its violations. The plain-text and JSON outputs are not reports.
_Avoid_: dashboard, audit

**Editor plugin**
The Godot addon that runs the tool and shows its violations inside the editor.
_Avoid_: addon and extension, except for its folder and its package

**Fact**
Something the report states about the project that is not a rule's verdict, such as how many files use a project file or the number of event buses.
_Avoid_: insight, finding, metric

**Facts document**
The JSON document that holds every fact and every violation of one project. The report shows it, and other tools can read it.
_Avoid_: dump, data

**Folder map**
The parts of one folder and the dependencies between them, each counted in file pairs. The report shows it as a graph, a matrix, squares or a ring.
_Avoid_: graph, which is one of its four forms

**Entry point**
The main scene or an autoload: a file Godot loads first when the game starts. It is narrower than a root of `unused-file`, which can also be a file under `addons/` or any path that `project.godot` writes.
_Avoid_: root, start file

**Script facts**
What one script declares and the references it writes, before anything is resolved across files. They are not facts in the report's sense.
_Avoid_: facts, on its own

**Scene facts**
What one `.tscn` scene or `.tres` resource holds (its `ext_resource` entries, node tree, connections and node paths) and the references it writes, before anything is resolved across files. They are not facts in the report's sense.
_Avoid_: facts, on its own

**Godot version**
A minor release of Godot, such as 4.7 or 4.8. Patch releases such as 4.7.2 are the same Godot version.
_Avoid_: engine version, patch version

**Target Godot version**
The Godot version a run checks the project against. It can differ from the Godot version the project declares, such as a project made with 4.6 that gdarch checks as 4.7.
_Avoid_: project version, declared version

**Engine behavior**
Something a Godot version does that a rule or the parser depends on, such as where an `.import` file keeps a uid or which nodes a scene drops on save. Each one cites the engine source of the Godot versions it holds for.
_Avoid_: fact, engine fact
