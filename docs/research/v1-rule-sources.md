# Sources for the v1 candidate rules

Checked on 2026-11-14. This file checks the citations in `research/practice-catalog.md` (branch `research/practice-catalog`) against the text of each source. It does not choose rules.

## How the sources were read

- **Godot docs.** I read the RST source on the `4.7` branch of `godotengine/godot-docs` (commit `9adca4c`). I quote that text and drop the RST escapes (`\_` becomes `_`). Cloudflare blocks curl on docs.godotengine.org, so I opened each of the 14 `/en/4.7/` pages cited below with a fetch tool. Every one showed "Godot Engine 4.7 documentation in English" and the same sentence I quote. Class reference anchors follow the form `#class-editorproperty-method-emit-changed`, which the fetched EditorProperty page confirmed. Section anchors (`#same-scene-limitation` and the like) are Sphinx heading slugs. I did not see them in the HTML.
- **KidsCanCode and GDQuest.** I downloaded the HTML with curl and extracted the text. Quotes use straight quotes in place of the pages' curly ones. Nothing else is changed.
- **Robert C. Martin.** I read the two C++ Report columns from the Object Mentor PDFs on the Wayback Machine.
- **import-linter.** I read the docs source in `seddonym/import-linter` (version 2.16) and fetched the four rendered contract pages cited below. Each one loaded and showed the sentence I quote.
- **Godot behavior.** I ran Godot `4.7.2.stable.official.ed1daf0bf` headless on throwaway projects.
- **GitHub.** I read issues through the GitHub API. Author roles are the `author_association` values the API returned.

Verdicts:

- **Verified.** The paragraph states the rule as phrased.
- **Loose.** The paragraph supports the idea, but the rule as phrased is stricter, wider or narrower than the source.
- **Contradicted in part.** The same source, or another official source, shows the flagged pattern as correct.

## Summary

| # | Rule | Verdict |
| --- | --- | --- |
| 1 | dependency-cycle | Verified for packages (Martin, import-linter). Applying it to files is an extension. Godot's own cyclic-preload bugs give file-level support. |
| 2 | fan-out / fan-in thresholds | Loose. Martin defines Ca and Ce but gives no thresholds, and he says high fan-in is fine. |
| 3 | layer dependency | Verified (import-linter layers and independence contracts). Martin's Dependency Rule backs a fixed inward direction, not a user allow-list. |
| 4 | upward node access | Verified for `get_parent()` and `get_node("..")` in the child. Contradicted in part for a bare `".."` literal. |
| 5 | root node access | Loose, and contradicted in part for `/root/<Autoload>`. |
| 6 | long node paths, prefer `%Name` | Loose. The docs call hard-coded paths fragile but set no length limit. |
| 7 | reaching into an instanced scene; `%` scoped to owner | `%` scoping verified. "Don't reach in" is loose, and the same page shows reaching in as supported. |
| 8 | private member access `x._field` | Loose. The style guide sets a naming convention only. KidsCanCode calls `owner._on_button_pressed`. |
| 9 | autoload allow-list / avoid global state | Verified for "avoid autoloads for global state". Loose for an allow-list. |
| 10 | signal bubbling | Verified with a qualifier. GDQuest says "too many times", so one re-emit is not condemned. |
| 11 | event bus used for a local event | Loose. GDQuest says to prefer simpler options but does not mention "local to one scene". |
| 12 | `find_child` / `find_children` lookups | Verified (GDQuest DI glossary, plus the docs on speed). |

| Task | Answer |
| --- | --- |
| B1. Callable over method-name strings | Partly sourced. The 4.7 class reference recommends `Signal.connect()` in GDScript, and a GDScript contributor recommends `Signal.emit()` over `emit_signal()`. I found nothing public for `call`/`call_deferred`. `Object.connect(StringName, Callable)` works in 4.7 and is not deprecated. |
| B2. Signal chain length and loops | No public source found. |
| B3. Never emit an engine signal by hand | Contradicted as a blanket rule. The Timer docs tell you to emit `timeout` by hand. Bans exist only per signal, for example `EditorProperty.property_changed`. |
| B4. Editable Children required for overrides | No published rule found. The editor source and class reference describe what the flag does. |
| C. Self-preloading scene factory | Works in 4.7.2 in my tests. Older versions had bugs (#77436, #81462), and #81462 was closed in Feb 2026 as no longer reproducible. The docs show a related "script as scene namespace" idiom, not the self-attached factory. |

## Task A. Public sources for the candidate rules

### 1. dependency-cycle

**Martin, "Granularity", Engineering Notebook column in The C++ Report, Acyclic Dependencies Principle.**
URL: https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf

> "THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE."

**import-linter, Acyclic siblings contract (added in 2.6, 2025-11-10).**
URL: https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/

> "An *acyclic siblings* contract forbids dependency cycles between siblings."

**Godot-specific support (issues, not docs).** In godotengine/godot#77436 (a script that preloads its own scene), Calinou (MEMBER) wrote: "Use `load()` instead of `preload()`, as cyclic references are not supported with `preload()`." (https://github.com/godotengine/godot/issues/77436#issuecomment-1561098873). Tracker #80877 lists more than 50 cyclic-dependency issues, many still open.

**Verdict: verified, with one scope note.** Martin states the principle for packages, and import-linter applies it to sibling packages. A rule over individual project files extends the principle. The Godot issues show that file-level cycles through `preload` and `PackedScene` references break scenes, which gives a separate, practical reason for the rule. It is better to cite the issues as bug reports than as guidance.

### 2. fan-out / fan-in thresholds

**Martin, "Stability", the sixth Engineering Notebook column in The C++ Report.**
URL: https://web.archive.org/web/20151203170924/http://www.objectmentor.com/resources/articles/stability.pdf

Definitions:

> "Ca : Afferent Couplings : The number of classes outside this package that depend upon classes within this package."

> "I : Instability : (Ce ÷ (Ca+Ce)) : This metric has the range [0,1]. I=0 indicates a maximally stable package. I=1 indicates a maximally instable package."

On high fan-in:

> "I call classes that are heavily depended upon, "Responsible"."

> "PACKAGES THAT ARE MAXIMALLY STABLE SHOULD BE MAXIMALLY ABSTRACT."

> "Such packages are harmless in the (0,0) zone since they are not likely to be changed."

The last quote is about concrete utility packages such as a `string` package.

**Does Martin say high fan-in is bad?** No. High Ca makes a package stable. That is fine when the package is abstract (the Stable Abstractions Principle). It is also fine when the package is concrete but unlikely to change, like a string library. A concrete package that is both heavily depended upon and volatile is the bad case ("rigid", in the (0,0) "zone of exclusion"). High fan-out (Ce) makes a package unstable, and Martin wants unstable, concrete packages at the top of the graph: "Not all packages should be stable."

**What Martin does give as a check.** Martin defines the Stable Dependencies Principle: "A PACKAGE SHOULD ONLY DEPEND UPON PACKAGES THAT ARE MORE STABLE THAT IT IS." (the "THAT" is his typo). That gives a check with no threshold: I should decrease along every dependency edge.

**Verdict: loose.** Martin defines the counts but sets no numeric threshold for Ca or Ce. A fan-in threshold that flags shared base scripts contradicts him unless it exempts stable or abstract files. The teklondike "base-layer exemption" matches this, but the exemption comes from Martin, not from teklondike.

### 3. layer dependency

**import-linter, Layers contract.**
URL: https://import-linter.readthedocs.io/en/stable/contract_types/layers/

> "Layers contracts enforce a 'layered architecture', where higher layers may depend on lower layers, but not the other way around."

**import-linter, Independence contract.**
URL: https://import-linter.readthedocs.io/en/stable/contract_types/independence/

> "Independence contracts check that a set of modules do not depend on each other."

**import-linter, Forbidden contract.**
URL: https://import-linter.readthedocs.io/en/stable/contract_types/forbidden/

> "Forbidden contracts check that one set of modules is not imported by another set of modules."

**Martin, "The Clean Architecture" (2012), the Dependency Rule.**
URL: https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html#the-dependency-rule

> "This rule says that source code dependencies can only point inwards. Nothing in an inner circle can know anything at all about something in an outer circle."

**Verdict: verified.** import-linter is the direct precedent for user-declared contracts: ordered layers, independent sets and forbidden pairs. Martin backs one fixed direction (inward). He does not back arbitrary per-layer allow-lists. Cite import-linter for the configuration model and Martin for the reason. None of these sources is about Godot, and the catalog found no Godot layering rule.

### 4. upward node access

**KidsCanCode, "Node communication (the right way)", Godot 4.x.**
URL: https://kidscancode.org/godot_recipes/4.x/basics/node_communication/#solution

> "As a general rule, nodes should manage their children, not the other way around. If you're using get_parent() or get_node(".."), then you're probably headed for trouble."

> "Generally speaking, a node or scene should be able to be instanced anywhere in your game, and it should make no assumptions about what its parent is going to be."

**Godot docs, Instancing with signals.**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/instancing_with_signals.html

> "One sign that a signal might be called for is when you find yourself using get_parent(). Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree."

**Godot docs, Scene organization.**
URL: https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html#how-to-build-relationships-effectively

> "If at all possible, you should design scenes to have no dependencies."

> "These options hide the points of access from the child node. This in turn keeps the child loosely coupled to its environment."

**Counter-evidence in the same sources.**

- scene_organization's dependency-injection example has the parent write `$Child.target_path = ".."`, and the child then calls `get_node(target_path)`. The `".."` literal sits in the parent and is the recommended pattern.
- instancing_with_signals uses `get_parent().add_child(bullet_instance)` as its first example. It then explains why that breaks, so it is a negative example.

**Verdict: verified, with a narrower scope.** The sources back flagging `get_parent()`, `get_node("..")`, `$".."` and `"../..."` paths used by a node to reach its own ancestors. A rule that flags every `".."` string literal would flag the docs' own dependency-injection example. Exempt `".."` when it is assigned to another node's NodePath property, or limit the rule to path arguments of `get_node`, `$` and `%`.

### 5. root node access

**KidsCanCode, Node communication, "Problem".**
URL: https://kidscancode.org/godot_recipes/4.x/basics/node_communication/#problem

The page lists `get_tree().get_root().get_node("SomeNode/SomeOtherNode")` among three bad examples, then says:

> "If you do this, you'll soon find that node references like this break easily. As soon as you change one thing about your scene tree, none of those references may be valid anymore."

**Counter-evidence.** Godot docs, Autoloads versus regular nodes, the note under "When you should use an Autoload":
URL: https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html#when-you-should-use-an-autoload

> "As a result, you can get the autoloaded node, for example an autoload called Sound, by calling get_node("/root/Sound")."

**Verdict: loose, and contradicted in part.** KidsCanCode shows the pattern as fragile but does not name root access as its own rule. Its example uses `get_tree().get_root()`, not `get_tree().root`. The official docs present `/root/<Autoload>` as the normal way to fetch an autoload. The rule must exempt paths whose first segment after `/root/` is a registered autoload. The general reason (absolute paths depend on the whole tree) comes from the same KidsCanCode paragraph.

### 6. long node paths, prefer `%UniqueName`

**Godot docs, Scene Unique Nodes, Introduction.**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/scene_unique_nodes.html#introduction

> "Using get_node() to reference nodes from a script can sometimes be fragile. If you move a button in a UI scene from one panel to another, the button's node path changes"

> "In situations like this, the node can be turned into a scene unique node to avoid having to update the script every time the node's path is changed."

**KidsCanCode, Node communication, "A better way".**
URL: https://kidscancode.org/godot_recipes/4.x/basics/node_communication/#a-better-way

> "The downsides of this approach are that you have to specify the node path, and if that changes later, you'll have to edit the code as well. Instead, you can use the @export feature to directly select a node."

**Verdict: loose.** Both sources say hard-coded paths break when the tree changes, and both offer an alternative (`%Name` in the docs, `@export` in KidsCanCode). Neither mentions path length or sets a limit. A depth threshold is gdarch's own choice. The docs also list groups, autoloads and `find_child()` as alternatives, so `%Name` is one remedy among several.

### 7. reaching into an instanced scene; `%` names scoped to their owner scene

**Godot docs, Scene Unique Nodes, "Same-scene limitation".**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/scene_unique_nodes.html#same-scene-limitation

> "A scene unique node can only be retrieved by a node inside the same scene."

The page then shows `get_node("%Hilt")` from the Player script returning `null` when Hilt lives in the instanced Sword scene.

**Counter-evidence on the same page:**

> "If a script has access to a node in another scene, it can call get_node() on that node to get scene unique nodes from that node's scene."

The page gives `get_node("Hand/Sword/%Hilt")` and `get_node("%Sword/%Hilt")` as working ways to reach the Hilt node inside the Sword sub-scene.

**Loose support for "don't reach in".** KidsCanCode, Node communication, "Signal example" (https://kidscancode.org/godot_recipes/4.x/basics/node_communication/#signal-example):

> "Note that the UI is an instanced scene, we're just showing the contained nodes. This is where you often see things like get_node("../UI/VBoxContainer/HBoxContainer/Label).text = str(health), which is what we want to avoid."

The fix there is for `World` to call `$UI.update_health`, a method on the instance root, which then sets its own label. GDQuest's signals page also describes Health as "encapsulated" in the Character scene (https://www.gdquest.com/tutorial/godot/best-practices/signals/#1-avoid-bubbling-signals).

**Verdict: split.** The scoping half is verified. A `%Name` lookup that targets a node owned by a different scene returns `null`, so a static check can flag it as a bug. The "don't reach into an instanced scene's internals" half is loose. The official docs show reaching in as supported, and only KidsCanCode's example (which also climbs with `..`) frames it as something to avoid. Present it as an encapsulation warning, not as a docs rule.

### 8. private member access `x._field`

**Godot docs, GDScript style guide, Naming conventions, "Functions and variables".**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_styleguide.html#functions-and-variables

> "Prepend a single underscore (_) to virtual methods functions the user must override, private functions, and private variables:"

(The docs' own wording, "virtual methods functions", is kept.)

**Godot docs, GDScript documentation comments.**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_documentation_comments.html

> "If any member variable or function name starts with an underscore, it will be treated as private."

That sentence is about the generated help pages only.

**Counter-evidence.** KidsCanCode, Node communication, "owner example" connects with `pressed.connect(owner._on_button_pressed.bind(name))`. That reads an underscore method on another object. The same underscore prefix also marks engine virtuals (`_ready`, `_process`), which callers on other objects do use, for example `super._ready()` or tests.

**Verdict: loose.** The style guide defines what the underscore means. It never says other objects must not access underscore members, and GDScript does not enforce it. The rule is a reasonable reading of the convention, but no source states it. Exempt engine virtuals and `self._x`.

### 9. autoload allow-list / avoid autoloads for global state

**Godot docs, Autoloads versus regular nodes, "The cutting audio issue".**
URL: https://docs.godotengine.org/en/4.7/tutorials/best_practices/autoloads_versus_regular_nodes.html#the-cutting-audio-issue

> "Other engines can encourage the use of creating manager classes, singletons that organize a lot of functionality into a globally accessible object. Godot offers many ways to avoid global state thanks to the node tree and signals."

> "Global state: one object is now responsible for all objects' data."

"When you should use an Autoload" (same page):

> "If the autoload is managing its own information and not invading the data of other objects, then it's a great way to create systems that handle broad-scoped tasks."

**Godot docs, Scene organization, "Choosing a node tree structure".**
URL: https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html#choosing-a-node-tree-structure

> "If you have systems that modify other systems' data, you should define those as their own scripts or scenes, rather than autoloads."

**Verdict: verified for "avoid autoloads for global state"; loose for an allow-list.** The docs say when an autoload is appropriate and when it is not. They do not say to keep a list of allowed autoloads. An allow-list is one way to enforce the docs' advice, and the user has to supply the list.

### 10. signal bubbling

**GDQuest, "Best practices with Godot signals" (Nathan Lovato, 2021).**
URL: https://www.gdquest.com/tutorial/godot/best-practices/signals/#when-not-to-use-signals

> "We avoid bubbling signals too many times. That is to say, re-emitting a child's signal from its parent or owner."

Section "1. Avoid bubbling signals" (#1-avoid-bubbling-signals):

> "And you end up having to open three or four files just to follow the connection's path."

> "That's three emissions and connections to track down."

**Verdict: verified, with a qualifier.** The definition of bubbling matches the rule exactly. GDQuest says "too many times", and its example has three emissions, so the source does not condemn one forwarding step. A rule that flags every single re-emit is stricter than the source. A count threshold (flag at two or more forwards) would match the text better. The page is from 2021 and uses Godot 3 terms (it mentions `yield`), but this section does not depend on the engine version.

### 11. event bus used for an event local to one scene

**GDQuest, "The Events bus singleton" (Nathan Lovato, 2021).**
URL: https://www.gdquest.com/tutorial/godot/design-patterns/event-bus-singleton/

> "It allows one node to react to a global event in the game or an event triggered by a node that's very far from it in the node tree."

> "We use it when we don't have an alternative that is simpler to manage, like node groups or a direct signal connection in a small number of steps"

> "You don't want to use this all over the place because you have to search your entire codebase whenever you have to track an event signal."

**Verdict: loose.** GDQuest limits the bus to global or distant events and says to prefer simpler options. It never mentions "an event whose emitters and listeners are all in one scene". The rule is a fair reading, since a direct connection in one scene is "simpler to manage", but gdarch has to state that inference itself. The page uses Godot 3 code (`Events.connect("signal_name", self, "_on_Events_signal_name")`), which is itself the string form that B1 targets.

### 12. `find_child` / `find_children` lookups instead of injection

**GDQuest glossary, "Dependency injection" (page dated 2026/05/31, version "General").**
URL: https://www.gdquest.com/library/glossary/dependency_injection/

> "Instead of having the UI search for the player character in the scene tree, you can inject the player reference into the UI when you set it up."

After the `find_children("*", "Player", true, false)` example:

> "In any case, while this works in smaller games, in a team you'll generally want to avoid this pattern to make the UI easier to replace and the flow of dependencies clearer to your teammates."

**Godot docs, Scene Unique Nodes, "Alternatives".**
URL: https://docs.godotengine.org/en/4.7/tutorials/scripting/scene_unique_nodes.html#alternatives

> "However, this method is slow. Scene unique nodes are cached by Godot and are fast to retrieve, but each time the method is called, find_child() needs to check every descendant"

**Verdict: verified.** One scope note: "this pattern" in GDQuest covers every kind of self-lookup it lists (`find_children`, a singleton reference, groups, a hard-coded `get_node()` path), not only `find_child`. The same page also says injection does not remove the dependency ("It's just obfuscated a bit"), so the source supports the rule but does not oversell it. The docs add a performance reason, not a design reason.

## Task B. Rules that only teklondike backs

### B1. Connect, emit and call through a Callable, not a method-name string

**What the 4.7 class reference says.**

`Object.connect` (https://docs.godotengine.org/en/4.7/classes/class_object.html#class-object-method-connect). The signature is `Error connect(signal: StringName, callable: Callable, flags: int = 0)`, and the method is not marked deprecated. Its note says:

> "Note: In GDScript, it is generally recommended to connect signals with Signal.connect() instead."

`Object.emit_signal`, `Object.call`, `Object.call_deferred` and `Object.callv` have no such note. Their notes about `SignalName` and `MethodName` apply to C# only.

Godot docs, "Using signals" (https://docs.godotengine.org/en/4.7/getting_started/step_by_step/signals.html):

> "Like methods (Callable), signals are a first-class type since Godot 4.0. This means you can pass them around as method arguments directly without having to pass them as strings, which allows for better autocompletion and is less error-prone."

**From a GDScript contributor.** In godotengine/godot#89632, dalexeev (CONTRIBUTOR) wrote: "Note that you can use `Signal.emit()` (instead of `Object.emit_signal()`), which is a more recommended option." (https://github.com/godotengine/godot/issues/89632#issuecomment-2005773024). In the same thread, he answered a request for `call_deferred("emit_signal", ...)` with "You can use `some_signal.emit.call_deferred(some_var)` instead." (#issuecomment-2233421543).

**Does `connect("sig", cb)` still work in 4.7?** Yes. In Godot 4.7.2, `connect("ping", _on_ping)` returned `OK` (0) and the handler ran, and `emit_signal("ping", 1)` worked too. Note that this is already the 4.x form, whose second argument is a Callable. The Godot 3 form, `connect("sig", target, "method")`, no longer exists.

**Do the string forms skip the parser's checks?** Yes, I tested it. `godot --check-only` on a script that contains `emit_signal("nope2")`, `call("missing")`, `call_deferred("missing2")` and `connect("nope3", _ready)` exited 0 with no error. The same check on `nope.emit()` failed with `Parse Error: Identifier "nope" not declared in the current scope.` At runtime, the string forms fail late: `connect` returns error 31, `emit_signal` returns error 2, and `call("missing_method")` raises a script error.

**Verdict: partly sourced.** The class reference backs `connect`. A contributor comment and the "Using signals" page back `emit_signal`. I found no public source that discourages `call("m")` or `call_deferred("m")` by name. The Object.call_deferred entry itself shows `node.call_deferred("rotate", ...)` and links to `Callable.call_deferred()` without preferring either. The parser-check argument is a fact I tested, not a quote from a source.

### B2. Signal chain length and signal loops

**Nothing found.** I searched the 4.7 docs, the GDQuest and KidsCanCode pages already cited, godot-proposals and the Godot forums. Only forum threads mention signal feedback loops ("How to avoid signal loops", forum.godotengine.org), and none comes from a maintainer. The closest official text is a different hazard. `Object.call_deferred` warns that deferring a call to a method from itself "causes infinite recursion the same way as if you had called the method directly". GDQuest's "more than two or three steps" (signals page, #2-avoid-connections-with-many-steps) measures how far a reference travels before `connect()`, not how many handlers emit in sequence. The catalog already notes this difference.

### B3. Never emit an engine-declared signal by hand

**Contradicted as a blanket rule.** Godot docs, Timer.stop() (https://docs.godotengine.org/en/4.7/classes/class_timer.html#class-timer-method-stop):

> "Note: Calling stop() does not emit the timeout signal, as the timer is not considered to have timed out. If this is desired, use $Timer.timeout.emit() after calling stop() to manually emit the signal."

**Per-signal bans exist.** EditorProperty.property_changed (https://docs.godotengine.org/en/4.7/classes/class_editorproperty.html#class-editorproperty-signal-property-changed):

> "Do not emit this manually, use the emit_changed() method instead."

`Resource.changed` comes with an `emit_changed()` helper that the docs recommend calling for custom resources, which is manual emission through a method.

**Tween.finished**, teklondike's case, has no note either way in the 4.7 class reference (https://docs.godotengine.org/en/4.7/classes/class_tween.html#class-tween-signal-finished).

A rule with a source would be a list of specific engine signals that their docs forbid emitting. A blanket ban contradicts the Timer docs.

### B4. Editable Children required when a scene overrides nodes inside an instanced scene

**No published rule found.** The docs describe the feature without requiring it:

- Node.set_editable_instance (https://docs.godotengine.org/en/4.7/classes/class_node.html#class-node-method-set-editable-instance): "Set to true to allow all nodes owned by node to be available, and editable, in the Scene dock, even if their owner is not the scene root."
- The animation track docs (https://docs.godotengine.org/en/4.7/tutorials/animation/animation_track_types.html) say that to reach an instanced scene's AnimationPlayer "you need to enable "Editable Children" in the scene tree".
- The TSCN file format page (`engine_details/file_formats/tscn.rst`) does not mention the `[editable path=...]` entry.

The editor source shows the consequence. `editor/docks/scene_tree_dock.cpp` at tag `4.7.2-stable`, line 1369, shows this dialog when the flag is turned off: "Disabling "Editable Children" will cause all properties of this subscene's descendant nodes to be reverted to their default." That is engine source, not documentation. It supports "the editor discards these overrides without the flag". It does not support "a `.tscn` must carry `[editable]` for an override to load", which I did not test. godot-proposals #3248 and #7649 discuss how hard Editable Children is to use, but neither sets a rule.

## Task C. The "scene factory" idiom in 4.7

The idiom: `x.gd` has `class_name X`, `const SCENE = preload("res://x.tscn")` and `static func create() -> X`, and `x.tscn`'s root has `x.gd` attached.

**Is it documented?** Not in that form. The closest official text is Godot docs, "When to use scenes versus scripts" (https://docs.godotengine.org/en/4.7/tutorials/best_practices/scenes_versus_scripts.html#conclusion):

> "If one would like to give a name to a scene, then they can still sort of do this by declaring a script class and giving it a scene as a constant. The script becomes, in effect, a namespace:"

Its example is a separate `class_name Game extends RefCounted` holding `const MyScene = preload("my_scene.tscn")`, and that script is not the one attached to the scene. I found no GDQuest or KidsCanCode page that uses the self-attached form. The form shows up in forum threads (for example "Instantiate scenes with factory like pattern", forum.godotengine.org/t/41278) and in bug reports. It is community practice, not a documented idiom.

**Does 4.7 allow a script to preload the scene that attaches it?** It worked in my tests on 4.7.2.stable:

1. `X.create()` called from another script returned a working `X` with its child node and script.
2. A `parent.tscn` that instances `x.tscn` as a node with a property override loaded, kept the script and applied the override. That is the case that failed in #77436.
3. `--editor` with the scene opened, and a restart with `.godot/editor` cleared, printed no cyclic-inclusion, parse or corruption error.
4. `--verbose` at exit showed no leaked resource once the test freed its own nodes.

**Known issues, now closed:**

- godotengine/godot#77436 (4.0.3) is exactly this idiom and reported "possible cyclic resource inclusion" and a detached script. It was closed as not planned and as a duplicate of #77090. Calinou (MEMBER) replied that cyclic references are not supported with `preload()`, and AThousandShips (MEMBER) replied "Should probably be documented". The 4.7 docs still do not mention cyclic preloads anywhere under `tutorials/scripting/`.
- godotengine/godot#81462 (4.1.1) used `static var scene: PackedScene = preload("res://example.tscn")` in the script attached to `example.tscn`, and the scene could not be opened after a reload. It was closed on 2026-02-10 by dalexeev (CONTRIBUTOR) with "Indeed, the bug is no longer reproducible. It was likely fixed by #93346 or one of the subsequent PRs." (https://github.com/godotengine/godot/issues/81462#issuecomment-3876826478). PR #93346, "GDScript: Enhance handling of cyclic dependencies", was merged for 4.3.
- Tracker #80877 still lists open cyclic-preload bugs between two different scenes (for example #83803, #85986, #102073). Those are A-preloads-B-preloads-A cases, not the self case.

**Answer.** The idiom works in 4.7.2 and has no warning. It is not an official idiom, it had real bugs through 4.1 and later, and a Godot member said in 2023 that `preload` cycles are unsupported. If gdarch's cycle rule counts `preload` edges, it will see a self-edge from `x.gd` to `x.tscn` and back to `x.gd`. The rule should decide on purpose whether to report that self-cycle.

## Tests run

The two throwaway projects were in the session scratchpad:

- **Self-preload.** `x.gd` with `x.tscn`, `parent.tscn` instancing `x.tscn` with an override, and a `-s` script calling `X.create()`. I ran it headless at runtime, with `--editor`, and with `--verbose`.
- **String forms.** `connect`, `emit_signal`, `call` and `call_deferred` with good and bad names, run with `-s` at runtime and with `--check-only`.
