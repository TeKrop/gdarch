# Sources

Every published reference a built-in rule rests on, with the rules that cite it.

## Godot 4.7 source, the GDScript analyzer

<https://github.com/godotengine/godot/blob/4.7-stable/modules/gdscript/gdscript_analyzer.cpp#L613>

> Cyclic inheritance.

Verified. Cited by [`dependency-cycle`](rules/dependency-cycle.md).

## Godot 4.7 source, the scene tree dock

<https://github.com/godotengine/godot/blob/4.7-stable/editor/docks/scene_tree_dock.cpp#L345>

> Cannot instantiate the scene '%s' because the current scene exists within one of its nodes.

Verified. Cited by [`dependency-cycle`](rules/dependency-cycle.md).

## Robert C. Martin, Granularity, the Acyclic Dependencies Principle

<https://web.archive.org/web/20151130032005/http://www.objectmentor.com/resources/articles/granularity.pdf>

> THE DEPENDENCY STRUCTURE BETWEEN PACKAGES MUST BE A DIRECTED ACYCLIC GRAPH (DAG). THAT IS, THERE MUST BE NO CYCLES IN THE DEPENDENCY STRUCTURE.

Verified. Cited by [`dependency-cycle`](rules/dependency-cycle.md).

## import-linter, Acyclic siblings contract

<https://import-linter.readthedocs.io/en/stable/contract_types/acyclic_siblings/>

> An acyclic siblings contract forbids dependency cycles between siblings.

Verified. Cited by [`dependency-cycle`](rules/dependency-cycle.md).
