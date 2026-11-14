# Catalog of statically checkable Godot practices

Research for [issue #5](https://github.com/TeKrop/gdarch/issues/5). Read on 2026-11-14. This file catalogs practices. It does not pick v1 rules.

## Summary

The catalog below has 61 rows. 44 come from 20 public sources, each fetched and read for this ticket. 17 come from the user's own Godot project, teklondike, which already runs about 30 architecture rules and a coupling tool. Of the 61, 23 can be checked statically, 33 partly, and 5 not at all.

- **Node access** has the strongest Godot sources and the most "yes" checks. The official docs, GDQuest and KidsCanCode agree on the same points. Avoid `get_parent()` and `..` paths. Avoid paths from `/root`. Do not reach into siblings. Pass dependencies in from the parent. Literal paths in GDScript and `.tscn` files are enough to detect all of these.
- **Signals** have good Godot sources (GDQuest, KidsCanCode, the official docs). Most checks come out "partly", because a signal's emitter and its listener often meet through a reference that only exists at runtime. Connections declared in `.tscn` files and `x.sig.connect(...)` calls on typed or literal targets are the parts a static check can resolve.
- **Coupling** (fan-in, fan-out, cycles) has no Godot-specific source beyond "keep coupling loose" and "design scenes with no dependencies" in the official docs. The metrics come from general software engineering, mainly Robert C. Martin's package metrics and the acyclic dependencies principle. They are deterministic once gdarch builds a dependency graph. The open question is which edges count (see the coupling section).
- **Boundaries** has no published Godot layering rule. I found none in the official docs, GDQuest or KidsCanCode. The basis is Martin's Dependency Rule, with import-linter (Python) as prior art for user-declared layer contracts. The closest Godot guidance is feature folders in the project organization page, and the owner-scene scope of `%` unique names.
- **teklondike** fills the gaps the public sources leave. It shows working forms of layer allow-lists, ports and adapters, single-owner state, an autoload allow-list, Callable over method-name strings, Editable Children, fan-in and fan-out with a base-layer exemption, and signal chain length. About half of its rules need user-supplied paths and names (see "Which teklondike practices need user configuration").
- **broquel**, an existing Rust linter for Godot 4, already implements layers, forbidden names, cycles, upward-path limits and exported NodePath checks, with tags, suppressions and a baseline. It has no signal rules in its README. See "Prior art: broquel".
- GDScript is dynamic. `get_node(variable)`, `load(variable)`, `call("name")`, untyped member access and `has_method()` duck typing all escape a static check. Every "partly" below names what it misses.

## Sources

Short names used in the tables. All Godot docs links point at `/en/stable/`, which showed the Godot 4.7 docs on 2026-11-14.

| Key | Source |
| --- | --- |
| broquel | [gd-broquel on Codeberg](https://codeberg.org/Hebranauta_Floss/gd-broquel), a Godot 4 architecture linter in Rust (prior art) |
| docs-scene-org | Godot docs, [Scene organization](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) |
| docs-autoloads | Godot docs, [Autoloads versus regular nodes](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html) |
| docs-interfaces | Godot docs, [Godot interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html) |
| docs-project-org | Godot docs, [Project organization](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html) |
| docs-unique | Godot docs, [Scene unique nodes](https://docs.godotengine.org/en/stable/tutorials/scripting/scene_unique_nodes.html) |
| docs-instancing | Godot docs, [Instancing with signals](https://docs.godotengine.org/en/stable/tutorials/scripting/instancing_with_signals.html) |
| docs-groups | Godot docs, [Groups](https://docs.godotengine.org/en/stable/tutorials/scripting/groups.html) |
| docs-signals | Godot docs, [Using signals](https://docs.godotengine.org/en/stable/getting_started/step_by_step/signals.html) |
| docs-style | Godot docs, [GDScript style guide](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html) |
| gdq-signals | Nathan Lovato, GDQuest, [Best practices with Godot signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) (2021) |
| gdq-bus | Nathan Lovato, GDQuest, [The Events bus singleton](https://www.gdquest.com/tutorial/godot/design-patterns/event-bus-singleton/) (2021) |
| gdq-di | GDQuest glossary, [Dependency injection](https://www.gdquest.com/library/glossary/dependency_injection) |
| gdq-arch | GDQuest glossary, [Software architecture](https://www.gdquest.com/library/glossary/architecture) |
| kcn-comm | KidsCanCode Godot Recipes (4.x), [Node communication (the right way)](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/) |
| gpp-singleton | Robert Nystrom, Game Programming Patterns, [Singleton](https://gameprogrammingpatterns.com/singleton.html) |
| martin-clean | Robert C. Martin, [The Clean Architecture](https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html) (2012) |
| martin-metrics | Wikipedia, [Software package metrics](https://en.wikipedia.org/wiki/Software_package_metrics) (Martin, 2002 book) |
| martin-adp | Wikipedia, [Acyclic dependencies principle](https://en.wikipedia.org/wiki/Acyclic_dependencies_principle) |
| import-linter | [Import Linter docs](https://import-linter.readthedocs.io/en/stable/) (prior art, Python) |
| teklondike | User's project teklondike (local, private, no URL): its `scripts/archlint.toml` rules, its `tools/codemap/` coupling tool, and its `CLAUDE.md` conventions. Paraphrased, not copied. |

## Inputs a check can read

The "information the check needs" column refers to these inputs.

- `.tscn` and `.tres`: `[ext_resource]` paths, the node tree with `parent=`, `instance=` (which marks where an instanced scene starts), `unique_name_in_owner = true`, `groups = [...]`, exported properties holding `NodePath(...)` values, and `[connection signal= from= to= method=]` sections.
- `project.godot`: the `[autoload]` section (name to script or scene path) and `[global_group]`.
- GDScript: `extends`, `class_name`, type hints, `preload()` and `load()` string literals, `get_node()`, `$` and `%` path literals, `get_parent()`, `owner`, `get_tree().root`, signal declarations, `.connect()` and `.emit()` calls, references to autoload names, `@export` and `@tool` annotations, `get_nodes_in_group()` and `call_group()` literals.
- User config: layer or module declarations (path globs to names) and thresholds.

## Coupling

Candidate dependency edges between files: `extends` (path or class name), use of a `class_name` in a type hint or call, `preload`/`load` literals, `[ext_resource]` in scenes and resources, references to an autoload name, and `.tscn` signal connections. Whether each edge kind counts is a decision for the spec.

| Practice | Source | Statically checkable | Information the check needs |
| --- | --- | --- | --- |
| Keep each module's outgoing dependencies (efferent coupling, fan-out) low. | [martin-metrics](https://en.wikipedia.org/wiki/Software_package_metrics); the loose-coupling goal in [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Partly. The count is exact on the static graph. It misses `load(variable)` and untyped duck-typed calls. | Dependency edges per file or folder, a unit definition (file, scene, folder), a threshold. |
| Track incoming dependencies (afferent coupling, fan-in) and instability, I = Ce / (Ce + Ca). | [martin-metrics](https://en.wikipedia.org/wiki/Software_package_metrics) | Partly. Same gaps as fan-out. | The same graph, both directions. |
| The dependency graph of modules has no cycles. | [martin-adp](https://en.wikipedia.org/wiki/Acyclic_dependencies_principle); acyclic siblings contract in [import-linter](https://import-linter.readthedocs.io/en/stable/) | Partly. Cycles in the static graph are found exactly, cycles through dynamic edges are not. | The same graph, plus a choice of unit (file or folder) and of edge kinds. |
| Design scenes with no external dependencies where possible. Keep data inside the scene. | [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Partly. Outward reaches are visible, runtime injection is not. | Per scene: scripts attached to its nodes, their upward and absolute paths, autoload references, group lookups. |
| Avoid autoloads for global state, global access or shared resource pools. Prefer per-scene state. | [docs-autoloads](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html) | Partly. Counting references to each autoload is exact. Telling "global state" from a legitimate service is judgment. | `[autoload]` names from `project.godot`, identifier references to them in scripts, `/root/Name` paths. |
| Use an autoload only for a wide-scope system that manages its own data and does not touch other objects' data (a quest or dialogue system). | [docs-autoloads](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html) | Partly. A check can flag an autoload script that writes properties on objects it receives or looks up. Whether that is "invading" is judgment. | Autoload scripts, member writes on non-self objects, `get_node` calls inside autoloads. |
| Share helpers with `class_name` plus `static func`, shared variables with `static var` (4.1+), shared data with a custom Resource, instead of an autoload. | [docs-autoloads](https://docs.godotengine.org/en/stable/tutorials/best_practices/autoloads_versus_regular_nodes.html) | Partly. An autoload with no instance state, no signals and no `_process` could be a static class. Flagging it is exact; whether to convert is a choice. | Autoload scripts: member variables, signal declarations, overridden virtuals. |
| Avoid global access. Pass dependencies in instead of reaching out for them. | [gpp-singleton](https://gameprogrammingpatterns.com/singleton.html) | Partly. Same data as the autoload rows. | Autoload references, `get_tree().root` lookups. |
| Avoid indirection that makes a reader jump across many files. | [gdq-arch](https://www.gdquest.com/library/glossary/architecture) | No. Usefulness of an indirection is judgment. | None. |
| Flag a class with 10 or more distinct targets (fan-out) or 8 or more distinct sources (fan-in). Targets in a declared base layer do not count toward fan-out, and base-layer classes are exempt from fan-in. | teklondike (codemap) | Partly. Same gaps as the fan rows above. The codemap probe resolved 225 of 368 `connect()` receivers to a project class and 106 more to engine signals; the rest stayed unresolved. | Class-level graph with four edge kinds: signal (declarer to handler owner), parent/child (`.tscn` instance or `add_child`), port/adapter (`@abstract` base to subclass), uses (any other call or type reference). Thresholds and base-layer paths are user config. |
| Flag a class whose graph community differs from the majority community of its folder (Louvain with a fixed seed, over signal, parent and adapter edges). | teklondike (codemap) | Partly. Deterministic only with a fixed seed and a fixed algorithm version. It is a hint that a file sits in the wrong folder, not a violation. | Same graph, the folder of each class, a seed. |
| Allow only the autoloads on a list (teklondike allows one). | teklondike (archlint, `CLAUDE.md`) | Yes. | `[autoload]` in `project.godot`, a user allow-list. |
| Do not add an event bus, a manager class or a wrapper for one connection that a direct signal covers. | teklondike (`CLAUDE.md`) | Partly. A bus signal with a single emitter and a single listener is exact. "Manager for one connection" is judgment. | Bus detection as in the signals table, emit and connect sites. |
| Report orphan scripts, fan-in hotspots and per-autoload coupling as a zero-config overview. | [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) (prior art) | Yes, on the static graph. | Same graph as the fan rows, the `[autoload]` section. |
| Report unresolved edges such as `load(variable)` as findings, at a severity the user picks, inside chosen folders. | [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) (prior art) | Yes. This turns the dynamic-GDScript gap into a visible count. | Every `load`, `get_node` and `call` site whose argument is not a literal. |

## Boundaries

No public Godot source defines layers. These rows come from general architecture sources, the Godot pages closest to the idea, and teklondike.

| Practice | Source | Statically checkable | Information the check needs |
| --- | --- | --- | --- |
| Source code dependencies point only inward. Inner layers never name anything declared in an outer layer. | [martin-clean](https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html) | Partly. Exact on static edges once the user declares layers. Misses dynamic edges. | User layer declarations (path globs, order), the coupling graph. |
| Declared contracts between modules: layers, forbidden imports, independent modules, protected modules. | [import-linter](https://import-linter.readthedocs.io/en/stable/) (prior art) | Partly. Same as above. | User contract config, the coupling graph. |
| Group files by what they belong to (characters, enemies, levels) and keep assets close to the scenes that use them. | [docs-project-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html) | Partly. A check can flag a resource used by one scene that lives in another feature folder. The page gives no rule against cross-folder references. | `res://` paths of `[ext_resource]` and `preload` targets, the folder tree. |
| Put third-party code in a top-level `addons/` folder. Third-party art for one character can sit with that character. | [docs-project-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html) | Partly. A `plugin.cfg` outside `addons/` is detectable. Whether other code is third-party is not. | Paths of `plugin.cfg` files and the `[editor_plugins]` section of `project.godot`. |
| A folder with `.gdignore` is excluded from import, so `load()` and `preload()` into it fail. | [docs-project-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html) | Yes, for literal paths. | Locations of `.gdignore` files, `load`/`preload`/`ext_resource` path literals. |
| Files inside an addon reference nothing outside that addon. A tagged area depends on nothing outside an `except` list. | [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) (prior art) | Yes, for static edges. | Addon folders, user tags, the coupling graph. |
| Treat a scene as an encapsulation unit. A `%` unique name resolves only inside its owner scene. To reach one in an instanced scene, go through the instance node first. | [docs-unique](https://docs.godotengine.org/en/stable/tutorials/scripting/scene_unique_nodes.html) | Yes, for literal paths in a script attached to a known scene. | Script-to-scene attachment, `unique_name_in_owner` flags per scene, `instance=` boundaries, `%` path literals. |
| Siblings know only their own hierarchy. The common ancestor manages the relationships between objects it owns. | [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Yes, for literal paths (see node access). | Path literals that start with `..` and then descend. |
| A file in a layer may name only classes declared in its own layer and in the layers it is allowed to use. Extra forbidden names (such as an autoload) can be added. A base layer names nothing outside itself. | teklondike (archlint `[[layer]]`) | Yes, for `class_name` identifiers in code (comments and strings excluded). Misses `load()` of a path and untyped access. | `class_name` declarations and their files, identifiers per file, user layer paths and allow lists. |
| One feature knows nothing of another (the game folder never names online play; the versus folder never names the network peer class or the network autoload). | teklondike (archlint) | Yes, for identifiers. teklondike also matches plain words, which catches comments and names; a built-in rule would match class and autoload names only. | User config: source paths, forbidden class or autoload names, exceptions. |
| Views stay pure. View folders (HUD, menu) never name model or controller classes. | teklondike (archlint) | Yes, for identifiers. This is one instance of the layer rule above. | User config: which paths are views, which names are forbidden. |
| Ports and adapters. Outside an adapter file, code names only the abstract port type. The concrete adapter appears only in a `.new()` call. | teklondike (archlint, codemap) | Partly. The port is detectable as an `@abstract` base and adapters as its subclasses. Exempting construction sites needs a pattern or config. | `@abstract` annotations, `extends` chains, identifier uses outside adapter files, `.new()` calls. |
| One owner writes a given piece of state. Other files read it but never mutate it (only the board class writes piles and stock). | teklondike (archlint, `CLAUDE.md`) | Partly. Writes through typed receivers are exact. Aliases and untyped receivers escape. | User config: field names, owner files. Assignments and mutating calls (`append`, `erase`, ...) on those fields. |
| Never read a private (underscore-prefixed) field of another class. Add a method or a signal instead. | teklondike (archlint); the underscore convention is in [docs-style](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html) | Partly. `x._name` on a receiver other than `self` is exact. Calls to engine virtuals such as `_ready` on another node need an exception. | Member access expressions and their receivers. |
| Only named files may call a given engine API (only the main script swaps screens with `change_scene_to_*`; one folder reads no clock and starts no `Timer`; one folder uses no group queries; no physics nodes for hit tests). | teklondike (archlint) | Yes, for direct calls and type names. | User config: API names, allowed or forbidden paths. |

## Node access and dependency injection

| Practice | Source | Statically checkable | Information the check needs |
| --- | --- | --- | --- |
| Avoid `get_parent()` and `get_node("..")`. A node manages its children, not its parent. | [kcn-comm](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/) | Yes, for direct calls and literal paths. | `get_parent()` calls, `..` segments in `get_node`, `$` and `NodePath` literals. |
| Referring to a parent ties a node to one place in the tree and breaks running the scene alone. | [docs-instancing](https://docs.godotengine.org/en/stable/tutorials/scripting/instancing_with_signals.html) | Yes, same check as above. | Same as above. |
| Avoid long paths from the root such as `get_tree().get_root().get_node(...)`. They break easily. | [kcn-comm](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/) | Yes, for literals. Paths built at runtime are missed. | `get_tree().root` / `get_root()` chains, `/root/` path literals (excluding autoload names, as a config choice). |
| Siblings talk through their common parent, which makes the connection. | [kcn-comm](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/); [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Yes, for literal paths of the form `../Sibling`. | Path literals, the script's attached node. |
| Call down: a parent may call into its children through `get_node` or `$`. | [kcn-comm](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/) | Yes. This is the allowed case; a check verifies a path only descends. | Path literals, the scene tree of the attached scene. |
| When a scene needs external context, the parent injects it. The docs list five ways, from safest: signal connection, method call, Callable property, node or object reference, NodePath property. | [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Partly. Injection points (`@export var x: Node`, `@export var p: NodePath`, a `setup()` method) are visible. Proving every dependency is injected is not. | `@export` declarations and their types, NodePath values assigned in `.tscn`, setup methods called by the parent. |
| An object receives what it needs through `_init()` or a `setup()` method, and does not search for it with `find_children()`, a singleton, groups or a hardcoded path. | [gdq-di](https://www.gdquest.com/library/glossary/dependency_injection) | Partly. Searches are visible. The page says a solo project can skip this, so it is a preference. | `find_child`/`find_children` calls, autoload references, group lookups, path literals. |
| A node that depends on injected data reports missing dependencies through `_get_configuration_warnings()` in a `@tool` script. | [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | Partly. Presence of the method is exact. Whether it covers each dependency is not. | `@tool` annotation, presence of `_get_configuration_warnings`, exported dependency properties. |
| Prefer exported node references, or `@onready` with `$`, over repeated `get_node()` lookups. An exported reference survives moving the node in the Scene dock. | [docs-interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html) | Partly. `get_node` inside `_process` or `_physics_process` is exact. "Repeated" elsewhere needs call-frequency knowledge. | `get_node`/`$` calls and the enclosing function. |
| Reference nodes by `%` unique name rather than by full path, so a move does not break the script. | [docs-unique](https://docs.godotengine.org/en/stable/tutorials/scripting/scene_unique_nodes.html) | Yes, for literal paths over a depth threshold. | Path literal segment count, threshold. |
| Limit how many levels a script climbs in a node path, and forbid absolute and computed paths in node lookups. | [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) (prior art, SCENE001 and SCENE002) | Yes, for literals; computed paths are reported as such. | Path literals, `..` count, non-literal `get_node` arguments, a threshold. |
| An exported `NodePath` set in a `.tscn` points inside its own scene. | [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) (prior art, SCENE003) | Yes. | Exported properties holding `NodePath(...)` values in `.tscn`, the scene tree and its `instance=` boundaries. |
| Validate a reference the parent assigned before using it. | [docs-interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html) | No. Needs data flow and the null state at runtime. | None. |
| The main scene adds spawned nodes (bullets) to its own tree after the spawner emits a signal. The spawner does not add them to its parent. | [docs-instancing](https://docs.godotengine.org/en/stable/tutorials/scripting/instancing_with_signals.html) | Partly. `get_parent().add_child(...)` and `get_tree().root.add_child(...)` are exact. Other routes to an ancestor are missed. | Call chains ending in `add_child`, with an upward or root receiver. |
| A child never calls `get_parent()` or a `../` path to drive its owner. Reach nodes through `%UniqueName` or a short `$Child` path, never a long `$A/B/C` path. | teklondike (`CLAUDE.md`) | Yes, for literals. Same checks as the KidsCanCode and unique-name rows. | Path literals and their segment count, `get_parent()` calls. |
| A `.tscn` that adds or overrides a node under a child of an instanced scene marks that instance with Editable Children. | teklondike (archlint `editable-children`) | Yes. | `.tscn` `instance=` nodes, `[editable path=...]` entries, `parent=` paths of later nodes. |
| Declare fixed nodes in the `.tscn`. Create nodes in code only when the count or type is known at run time. | teklondike (`CLAUDE.md`) | Partly. `add_child(X.new())` in `_ready()` outside a loop is a candidate. Whether the count is fixed is judgment. | `add_child` calls, `.new()` and `instantiate()` arguments, enclosing function and loops. |
| Groups reach many nodes by name without holding references. A group can act as an interface, which needs documentation to stay reliable. | [docs-groups](https://docs.godotengine.org/en/stable/tutorials/scripting/groups.html); [docs-interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html) | Partly. A group name used in code but never assigned in a scene, in `add_to_group` or in `[global_group]` is exact for literals. Whether members implement the expected method is not. | Group literals in `get_nodes_in_group`, `call_group`, `is_in_group`, `add_to_group`; `groups=` in `.tscn`; `[global_group]` in `project.godot`. |

## Signals

| Practice | Source | Statically checkable | Information the check needs |
| --- | --- | --- | --- |
| Do not bubble signals, meaning a parent or owner re-emitting a child's signal. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Partly. Exact for `child.sig.connect(sig.emit)` and for a handler whose body only emits. Missed when the re-emit sits among other code. | Connections in `.tscn` and code, handler bodies, `emit` calls. |
| Do not use a signal if connecting source to target takes more than two or three steps. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Partly. A check can count how many scripts pass a node reference before the `.connect()` call, when the reference flows through typed parameters. | Call graph of setup methods, parameter types, `.connect()` call sites. |
| Pass a reference once to set up a connection, and do not store it. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/); [gdq-di](https://www.gdquest.com/library/glossary/dependency_injection) | Partly. A setup method that assigns its parameter to a member variable is exact. Which methods are "setup" needs a naming convention or config. | Setup method bodies, member assignments. |
| Keep signals inside the scene that owns them, and expose few signals to the outside. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Partly. Connections whose two ends live in different scene files, and the number of signals on a scene root script, are exact counts. Code connections on untyped receivers are missed. | `.tscn` connection sections, `instance=` boundaries, signals declared on root scripts, code `.connect()` with typed receivers. |
| A UI node should not store a reference to a game-world node and read its properties. It should listen to signals. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Partly. Needs the user to say which folders or scenes are UI. A typed member of a world class inside a UI script is then exact. | User declaration of UI and world paths, member variable types, `class_name` locations. |
| Use the Events bus (an autoload that only declares and emits signals) for global events between distant or runtime-created nodes. Do not use it everywhere. Prefer groups or a direct connection when they are simpler. | [gdq-bus](https://www.gdquest.com/tutorial/godot/design-patterns/event-bus-singleton/); [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Partly. A bus is detectable (autoload with only signal declarations). A bus signal whose emitters and listeners all sit in one scene is exact. "Simpler alternative" is judgment. | `[autoload]`, bus script contents, `Bus.sig.emit` and `Bus.sig.connect` sites mapped to scenes. |
| Call down, signal up. A child that needs to tell its parent something emits a signal instead of calling a parent method. | [kcn-comm](https://kidscancode.org/godot_recipes/4.x/basics/node_communication/); [docs-instancing](https://docs.godotengine.org/en/stable/tutorials/scripting/instancing_with_signals.html) | Yes, for `get_parent().method()` and `$"..".method()` forms. | Upward receivers followed by a method call. |
| Signals let one object react to another without either holding a reference, so they limit coupling. | [docs-signals](https://docs.godotengine.org/en/stable/getting_started/step_by_step/signals.html) | No. This is a rationale, not a check. It supports counting signal edges apart from hard edges in the coupling graph. | None. |
| Connect and call through a `Callable`, not a method-name string: `sig.connect(_on_x)`, not `connect("sig", ...)`; `sig.emit()`, not `emit_signal("sig")`; no `call("m")` or `call_deferred("m")`. The string forms skip the parser's checks. | teklondike (archlint, `CLAUDE.md`) | Yes. | Calls to `connect`, `emit_signal`, `call`, `callv`, `call_deferred` with a string literal first argument. |
| Flag signal chains of 4 or more hops, where a hop is a handler that emits another signal in its own body. A loop counts as infinite length. | teklondike (codemap) | Partly. Exact on resolved signal edges. Unresolved receivers break chains. This is a different measure from GDQuest's "steps to connect" (setup distance), and it covers the circular-connection concern. | Signal edges (declarer, signal, handler owner, handler), the `emit` calls inside each handler body, a threshold. |
| Never emit an engine signal by hand (teklondike: never emit a tween's `finished`). | teklondike (archlint, `CLAUDE.md`) | Partly. `x.finished.emit()` on a typed engine receiver is exact. Generalizing needs the engine's signal list per class. | `.emit()` calls, receiver types, engine class signal metadata. |
| Use a signal to respond to behavior, not to start it. | [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html) | No. Intent of an emit is not visible in the code. | None. |
| Find connections by searching both scripts and `.tscn` files, since editor connections live in scenes. No tool lists every connection. | [gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/) | Not a practice to enforce. A listing of the connection graph would answer this gap directly. | `.tscn` connections plus code `.connect()` sites. |

## Prior art: broquel

[broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) is an existing Rust linter for Godot 4 architecture, version 0.1.0 on crates.io, last updated 2026-07-24. Its README is in Spanish. It reads `.gd` with tree-sitter, plus `.tscn`, `.tres`, `.uid` files and `project.godot`. Its edges are literal `preload` and `load`, `extends`, `class_name` uses, autoload uses, `ext_resource` and `uid://` references; unresolved edges stay in the graph, marked. Its config is a `.broquel.yml` with tags as path globs.

Its rules map onto this catalog as follows. ARCH001 forbids names such as engine calls inside a tag, like teklondike's "only named files call an API". ARCH002 enforces inward layer order across tags, including chains through untagged files, which is the Dependency Rule. ARCH003 forbids dependencies out of a tagged area. ARCH004 forbids vocabulary in identifiers and strings. ARCH005 reports cycles at file or folder level. SCENE001 to SCENE003 cover upward traversal, absolute or dynamic paths and exported NodePaths. It also has always-on checks: addon isolation, dangling `uid://` and missing-file references, duplicate `class_name`, a `class_name` that shadows an autoload, suppressions that need a reason, unused suppressions, and a baseline. It has no signal rules that the README lists.

## Which teklondike practices need user configuration

teklondike's rules split into two kinds.

- Usable as fixed built-in rules with only a threshold or allow-list: Callable over method-name strings, Editable Children on edited instances, no private-field reads across classes, short paths and no `get_parent()`, autoload allow-list, fan-in and fan-out, signal chain length and signal loops, folder versus community mismatch.
- Project-specific, so a built-in rule can only supply the mechanism and the user supplies paths and names: layer allow-lists and the base layer, "feature X knows nothing of Y", views stay pure, port-only use outside adapters, single owner of a field, and "only these files call this API". teklondike writes most of these as regular expressions over raw lines. A gdarch version would match parsed identifiers instead, which drops false hits from comments and strings.

## Found but out of scope

Style and naming (gdlint covers these, and the map lists them as out of scope):

- Signal names in past tense ([docs-style](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html), [docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html)).
- `snake_case` file and folder names, PascalCase classes, `CONSTANT_CASE`, underscore prefix for private members ([docs-style](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html), [docs-project-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html)).
- Code order inside a script, and static typing advice ([docs-style](https://docs.godotengine.org/en/stable/tutorials/scripting/gdscript/gdscript_styleguide.html)).

Runtime-only or performance:

- Emitting a signal every frame is fine in moderation. Use `set_process(false)` or visibility enablers for off-screen nodes ([gdq-signals](https://www.gdquest.com/tutorial/godot/best-practices/signals/)).
- `preload` for constants known at compile time, `load` for runtime choices. `load` returns a cached instance, so call `duplicate()` for a fresh copy ([docs-interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html)).
- Duck typing with `has_method()` and asserts on missing members ([docs-interfaces](https://docs.godotengine.org/en/stable/tutorials/best_practices/godot_interfaces.html)).
- Bullets as children of the player follow its rotation ([docs-instancing](https://docs.godotengine.org/en/stable/tutorials/scripting/instancing_with_signals.html)).

Judgment calls with no deterministic check:

- Apply SOLID, DRY, KISS and YAGNI. Parent-child links only when the child is part of the parent. Think of the tree as relational, not spatial. Use RemoteTransform for positioning across branches ([docs-scene-org](https://docs.godotengine.org/en/stable/tutorials/best_practices/scene_organization.html)).
- Do not treat patterns as dogma, and avoid importing outside architectures such as ECS that conflict with the engine ([gdq-arch](https://www.gdquest.com/library/glossary/architecture)).

From teklondike, out of scope as style, runtime behavior or repository layout:

- Every `print()` goes through one log class, no U+2212 minus sign in UI text, no hardcoded `pivot_offset` in `.tscn` files (style or project-specific).
- Function and file size limits, cognitive and cyclomatic complexity (style; gdlint covers some).
- Prefer typed structures to plain dictionaries, typed collections, no `Variant` to dodge a type error (static typing; the engine's `untyped_declaration` and `unsafe_*` warnings cover much of this).
- Await the signal that ends an event, never a `create_timer()` guess. Prefer a signal to polling in `_process()`. Bind tweens with `create_tween()` (runtime behavior).
- `tests/` mirrors `app/`, one test suite per script, test-only code banned from `app/` (repository layout and testing, outside the four families).
- Never branch on one spell id (a domain rule of that game).

Claims from the `godot-master` skill that I could not trace to a public source, so they are not in the tables: keep inheritance to three levels or fewer, the four-layer "layer cake" with signals going up, and "local to scene" on exported resources. Circular signal connections have no public source either, but teklondike's signal-loop check covers the same concern.

## Open risks

- The tables rest on WebFetch summaries of each page, not raw page text. Practices are paraphrased, not quoted. Before a rule cites a source in the spec, someone should re-read the exact paragraph.
- `/en/stable/` links drift with each Godot release. They showed 4.7 on 2026-11-14. The spec could pin `/en/4.7/` URLs.
- Both GDQuest signal articles date from 2021 and use Godot 3 connection syntax. Their advice still applies, but their code examples do not.
- The GDQuest glossary pages show a created date (2026/10/21) later than their updated date (2026/05/31). Authorship is the GDQuest founder, with no byline on the page.
- KidsCanCode's page has no named author on the page.
- I found no talk or book specific to Godot architecture. Coupling and boundaries rest on general software engineering (Martin, Nystrom, import-linter), not on Godot sources.
- Sources disagree in places. The autoloads page suggests storing shared data on the scene root through `owner`, which is an upward reference that "avoid get_parent" rules would flag. GDQuest's DI page says a solo project may skip injection. GDQuest backs an Events bus while the autoloads page warns about global access. Rule defaults will need to pick a side or stay configurable.
- Static analysis misses dynamic GDScript: computed paths, `load(variable)`, `call()`, untyped access. Every "partly" row has false negatives, and a check that infers types will have edge cases with untyped code.
- Scripts can attach to several scenes, and scenes can be instanced in several parents. Checks that need "the attached scene" must handle many-to-many attachment.
- broquel already covers much of the coupling, boundaries and node-path ground, in Rust, with tags, suppressions and a baseline. It lists no signal rules. The spec should decide how gdarch relates to it. Its rule list here comes from a summary of its README, not its code.
- An autoload is also reachable as a node under `/root/`. A root-path rule will hit those paths, so it needs a decision on whether they count.
- The teklondike rows cite a private local project, not a public source. They show what one real project needed, but a rule in the spec should also cite a public source where one exists. teklondike's thresholds (fan-out 10, fan-in 8, chain 4 hops) come from one project of one size, and its own spec says they may need tuning.
- Community detection (Louvain) depends on the seed and the library's version. Matching teklondike's output from Rust would need a pinned algorithm, or the rule should report a hint, not a violation.
