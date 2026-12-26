---
icon: lucide/library
tags:
  - Reference
---

# :lucide-library: Sources

Every published reference a built-in rule rests on, by publisher, with the rules that cite it.

## Alistair Cockburn

### Hexagonal architecture

<https://alistair.cockburn.us/hexagonal-architecture/>

> The application is blissfully ignorant of the nature of the input device.

Verified. Cited by [`port-only-use`](rules/port-only-use.md).

## Bill Venners

### Design Principles from Design Patterns: A Conversation with Erich Gamma

<https://www.artima.com/articles/design-principles-from-design-patterns>

> Favor object composition over class inheritance.

Loose. Cited by [`script-inheritance-depth`](rules/script-inheritance-depth.md).

## GDQuest

### Best practices with Godot signals

<https://www.gdquest.com/library/signals_good_practices/>

> We avoid bubbling signals too many times. That is to say, re-emitting a child's signal from its parent or owner.

> we tend to encapsulate signals inside of scenes, limiting the need to map and track them around the project

Cited by [`local-bus-signal`](rules/local-bus-signal.md) (loose), [`signal-bubbling`](rules/signal-bubbling.md) (verified).

### Composition

<https://www.gdquest.com/library/glossary/composition/>

> Godot is built on composition and promotes it.

Loose. Cited by [`script-inheritance-depth`](rules/script-inheritance-depth.md).

### Dependency injection

<https://www.gdquest.com/library/glossary/dependency_injection/>

> in a team you'll generally want to avoid this pattern to make the UI easier to replace

Verified. Cited by [`node-search`](rules/node-search.md).

### The Events bus singleton

<https://www.gdquest.com/library/pattern_event_bus_singleton/>

> We use it when we don't have an alternative that is simpler to manage, like node groups or a direct signal connection in a small number of steps

Loose. Cited by [`local-bus-signal`](rules/local-bus-signal.md).

## Godot

### Autoloads versus regular nodes

<https://docs.godotengine.org/en/4.8/tutorials/best_practices/autoloads_versus_regular_nodes.html>

> Global access: now that any object can call Sound.play(sound_path) from anywhere, there's no longer an easy way to find the source of a bug.

> Store the data in an object to which each node has access, for example using the owner property to access the scene's root node.

Cited by [`allowed-autoloads`](rules/allowed-autoloads.md) (loose), [`upward-node-access`](rules/upward-node-access.md) (verified).

### Change scenes manually

<https://docs.godotengine.org/en/4.8/tutorials/scripting/change_scenes_manually.html>

> There are also cases where you may wish to have many scenes present at the same time, such as adding your own singleton at runtime, or preserving a scene's data between scene changes (adding the scene to the root node).

Loose. Cited by [`root-attach`](rules/root-attach.md).

### File system

<https://docs.godotengine.org/en/4.8/tutorials/scripting/filesystem.html>

> Never move assets from outside Godot, or dependencies will have to be fixed manually

Verified. Cited by [`missing-resource-path`](rules/missing-resource-path.md).

### GDScript reference, Static variables

<https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#static-variables>

> This means that static variables share values between multiple instances, unlike regular member variables.

Verified. Cited by [`static-var`](rules/static-var.md).

### GDScript style guide

<https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_styleguide.html#functions-and-variables>

> Prepend a single underscore (_) to virtual methods/functions the user must override, private functions, and private variables:

Loose. Cited by [`private-member-access`](rules/private-member-access.md).

### Godot interfaces

<https://docs.godotengine.org/en/4.8/tutorials/best_practices/godot_interfaces.html>

> Fastest. Doesn't break if node is moved in the Scene tree dock.

> In the case of CanvasItem.visible, one can access the methods, set_visible and is_visible like any other method.

Loose. Cited by [`long-node-path`](rules/long-node-path.md), [`member-by-name`](rules/member-by-name.md).

### Import configuration

<https://docs.godotengine.org/en/4.8/tutorials/assets_pipeline/importing_3d_scenes/import_configuration.html>

> However, it is possible to make local modifications by using *scene inheritance*.

Loose. Cited by [`scene-inheritance-depth`](rules/scene-inheritance-depth.md).

### Instancing with signals

<https://docs.godotengine.org/en/4.8/tutorials/scripting/instancing_with_signals.html>

> Referring directly to a node's parent means that you can't easily move that node to another location in the scene tree.

Cited by [`node-path-leaves-scene`](rules/node-path-leaves-scene.md) (loose), [`upward-node-access`](rules/upward-node-access.md) (verified).

### Object.connect

<https://docs.godotengine.org/en/4.8/classes/class_object.html#class-object-method-connect>

> In GDScript, it is generally recommended to connect signals with Signal.connect() instead.

Verified. Cited by [`signal-by-name`](rules/signal-by-name.md).

### Scene organization

<https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html>

> If at all possible, you should design scenes to have no dependencies.

> If at all possible, you should design scenes to have no dependencies. That is, you should create scenes that keep everything they need within themselves.

> Initialize a Callable property. Safer than a method as ownership of the method is unnecessary.

> Nodes which are siblings should only be aware of their own hierarchies while an ancestor mediates their communications and references.

> Whichever object owns the other objects should manage the relationships between them.

Cited by [`foreign-node-access`](rules/foreign-node-access.md) (loose), [`member-by-name`](rules/member-by-name.md) (loose), [`node-path-leaves-scene`](rules/node-path-leaves-scene.md) (verified), [`overloaded-script`](rules/overloaded-script.md) (loose), [`root-attach`](rules/root-attach.md) (loose), [`upward-node-access`](rules/upward-node-access.md) (verified).

### Scene unique nodes

<https://docs.godotengine.org/en/4.8/tutorials/scripting/scene_unique_nodes.html>

> Using `get_node()` to reference nodes from a script can sometimes be fragile.

Loose. Cited by [`foreign-node-access`](rules/foreign-node-access.md), [`long-node-path`](rules/long-node-path.md).

### Singletons (Autoload)

<https://docs.godotengine.org/en/4.8/tutorials/scripting/singletons_autoload.html>

> Note that autoload objects (scripts and/or scenes) are accessed just like any other node in the scene tree.

Loose. Cited by [`root-node-access`](rules/root-node-access.md).

### Source of the GDScript analyzer

<https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_analyzer.cpp#L645>

> Cyclic inheritance.

Verified. Cited by [`class-ref-cycle`](rules/class-ref-cycle.md), [`dependency-cycle`](rules/dependency-cycle.md).

### Source of the GDScript analyzer, preload

<https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_analyzer.cpp#L4822-L4823>

> A comment says the loader for a preload is separate on purpose: the regular resource loader detects and rejects cyclic references.

Verified. Cited by [`class-ref-cycle`](rules/class-ref-cycle.md).

### Source of the GDScript cache

<https://github.com/godotengine/godot/blob/4.8-stable/modules/gdscript/gdscript_cache.h#L47-L53>

> A parsed script goes through three solved stages in turn: inheritance, interface, then fully solved.

Verified. Cited by [`class-ref-cycle`](rules/class-ref-cycle.md).

### Source of the Orphan Resource Explorer

<https://github.com/godotengine/godot/blob/4.8-stable/editor/file_system/dependency_editor.cpp#L1140-L1152>

> The explorer lists every file whose path no file's dependencies hold.

Loose. Cited by [`unused-file`](rules/unused-file.md).

### Source of the scene tree dock

<https://github.com/godotengine/godot/blob/4.8-stable/editor/docks/scene_tree_dock.cpp#L395>

> Cannot instantiate the scene '%s' because the current scene exists within one of its nodes.

Verified. Cited by [`dependency-cycle`](rules/dependency-cycle.md).

### UID changes coming to Godot 4.4

<https://godotengine.org/article/uid-changes-coming-to-godot-4-4/>

> these paths will break if files are moved to a different location in the project

Verified. Cited by [`missing-resource-path`](rules/missing-resource-path.md).

### scene/resources/packed_scene.cpp, 4.8-stable, SceneState::_parse_node

<https://github.com/godotengine/godot/blob/4.8-stable/scene/resources/packed_scene.cpp#L882-L885>

> discard nodes that do not belong to be processed

Verified. Cited by [`dropped-scene-child`](rules/dropped-scene-child.md).

## Karl Lieberherr

### Law of Demeter: General Formulation

<https://www2.ccs.neu.edu/research/demeter/demeter-method/LawOfDemeter/general-formulation.html>

> Each unit should only talk to its friends; Don't talk to strangers.

Verified. Cited by [`foreign-node-access`](rules/foreign-node-access.md).

## KidsCanCode

### Node communication (the right way)

<https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html>

> As a general rule, nodes should manage their children, not the other way around.

> If you do this, you'll soon find that node references like this break easily.

> If you're using `get_parent()` or `get_node("..")`, then you're probably headed for trouble.

Cited by [`foreign-node-access`](rules/foreign-node-access.md) (loose), [`root-attach`](rules/root-attach.md) (loose), [`root-node-access`](rules/root-node-access.md) (loose), [`upward-node-access`](rules/upward-node-access.md) (verified).

## Knip

### How Knip works

<https://knip.dev/explanations/how-knip-works>

> a file is unused when no entry reaches it

Verified. Cited by [`unused-file`](rules/unused-file.md).

## Mark Seemann

### Composition Root

<https://blog.ploeh.dk/2011/07/28/CompositionRoot/>

> A Composition Root is a (preferably) unique location in an application where modules are composed together.

Loose. Cited by [`port-only-use`](rules/port-only-use.md).

## Martin Fowler

### Inversion of Control Containers and the Dependency Injection pattern

<https://martinfowler.com/articles/injection.html>

> The names I'm using for them are Constructor Injection, Setter Injection, and Interface Injection.

Verified. Cited by [`port-only-use`](rules/port-only-use.md).

## Microsoft

### CA1501: Avoid excessive inheritance

<https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1501>

> Deeply nested type hierarchies can be difficult to follow, understand, and maintain.

Loose. Cited by [`script-inheritance-depth`](rules/script-inheritance-depth.md).

## NDepend

### Avoid excessive class coupling

<https://www.ndepend.com/default-rules/NDepend-Rules-Explorer.html>

> High coupling suggests too many responsibilities, violating the Single Responsibility Principle

Loose. Cited by [`overloaded-script`](rules/overloaded-script.md).

## PMD

### GodClass

<https://docs.pmd-code.org/latest/pmd_rules_java_design.html#godclass>

> God classes do too many things, are very big and overly complex. They should be split apart to be more object-oriented.

Loose. Cited by [`overloaded-script`](rules/overloaded-script.md).

## Robert C. Martin

### Granularity, the Acyclic Dependencies Principle

<https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf>

> THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

Verified. Cited by [`class-ref-cycle`](rules/class-ref-cycle.md), [`dependency-cycle`](rules/dependency-cycle.md), [`folder-cycle`](rules/folder-cycle.md).

### OO Design Quality Metrics: An Analysis of Dependencies

<https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf>

> Ce : Efferent Couplings : The number of classes inside this category that depend upon classes outside this categories.

Loose. Cited by [`overloaded-script`](rules/overloaded-script.md).

### The Clean Architecture

<https://blog.cleancoder.com/uncle-bob/2012/08/13/the-clean-architecture.html>

> This rule says that source code dependencies can only point inwards.

Loose. Cited by [`layer-dependency`](rules/layer-dependency.md).

## Robert Nystrom

### Game Programming Patterns, Singleton

<https://gameprogrammingpatterns.com/singleton.html>

> One lesson we learned is that global variables are bad for a variety of reasons:

Verified. Cited by [`static-var`](rules/static-var.md).

## Shyam Chidamber and Chris F. Kemerer

### Towards a Metrics Suite for Object Oriented Design

<https://archive.org/stream/towardsmetricssu00chid/towardsmetricssu00chid_djvu.txt>

> DIT is a measure of how many ancestor classes can potentially affect this class.

Verified. Cited by [`script-inheritance-depth`](rules/script-inheritance-depth.md).

## abmarnie

### Game Project Architecture and Organization Advice for Godot 4.0+

<https://github.com/abmarnie/godot-architecture-organization-advice>

> Keep subscene children non-editable for encapsulation. Exceptions can be made (e.g., for editing collision shapes), but a design requiring editable children generally indicates that the scene's root node controller script is insufficiently exposing data or functionality.

> Limit inheritance to one layer if it's too convenient to pass up. It is most useful and necessary when inherting from an imported scene (from a `.blend` or a `.gltf` file).

> Scene controller has a public (non-underscore-prefixed) method for externals to directly call.

> The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected

> The controller script attached to the root node should only directly reference their children (or descendants); otherwise dependencies need to be externally injected (see next tip).

> Use the new scene unique nodes feature to get nodes in a non-fragile way. Using `@export` is fine too.

Loose. Cited by [`editable-children`](rules/editable-children.md), [`foreign-node-access`](rules/foreign-node-access.md), [`long-node-path`](rules/long-node-path.md), [`node-path-leaves-scene`](rules/node-path-leaves-scene.md), [`private-member-access`](rules/private-member-access.md), [`root-node-access`](rules/root-node-access.md), [`scene-inheritance-depth`](rules/scene-inheritance-depth.md), [`upward-node-access`](rules/upward-node-access.md).

## gdtoolkit

### Linter

<https://github.com/Scony/godot-gdscript-toolkit/wiki/3.-Linter>

> `max-public-methods` - validates maximum number of public methods (class-level functions).

Loose. Cited by [`public-interface`](rules/public-interface.md).

## import-linter

### Acyclic siblings contract

<https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/>

> An acyclic siblings contract forbids dependency cycles between siblings.

Verified. Cited by [`class-ref-cycle`](rules/class-ref-cycle.md), [`dependency-cycle`](rules/dependency-cycle.md), [`folder-cycle`](rules/folder-cycle.md).

### Forbidden contract

<https://import-linter.readthedocs.io/en/stable/contract_types/forbidden/>

> Forbidden contracts check that one set of modules is not imported by another set of modules.

Verified. Cited by [`forbidden-use`](rules/forbidden-use.md).

### Independence contract

<https://import-linter.readthedocs.io/en/stable/contract_types/independence/>

> Independence contracts check that a set of modules do not depend on each other.

Verified. Cited by [`layer-dependency`](rules/layer-dependency.md).

### Layers contract

<https://import-linter.readthedocs.io/en/stable/contract_types/layers/>

> Layers contracts enforce a 'layered architecture', where higher layers may depend on lower layers, but not the other way around.

Verified. Cited by [`layer-dependency`](rules/layer-dependency.md).

### Protected contract

<https://import-linter.readthedocs.io/en/stable/contract_types/protected/>

> Protected contracts prevent modules from being directly imported, except by modules in an allow-list.

Verified. Cited by [`protected-use`](rules/protected-use.md).

## pylint

### too-many-public-methods (R0904)

<https://pylint.readthedocs.io/en/stable/user_guide/messages/refactor/too-many-public-methods.html>

> Used when class has too many public methods, try to reduce this to get a simpler (and so easier to use) class.

Loose. Cited by [`public-interface`](rules/public-interface.md).
