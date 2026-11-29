# Sources for v1 rule candidates, round 2

Date checked: 2026-11-14.

Godot docs quotes come from the rst sources on the godot-docs `4.7` branch at commit `9adca4c1c72917bfe1b7be3108abed5ce26696a6`. The links point to the published `/en/4.7/` pages built from those files. Engine source links are pinned to the `4.7.2-stable` tag (`ed1daf0bf`). Quotes drop rst markup and keep the wording.

Verdict scale: **verified** means the source says the thing directly. **Loose** means it supports the idea but not the exact claim. **Not found** means I looked and found nothing.

## 1. `literal-resource-path`

The candidate rule flags a literal `res://` or `uid://` path in `load()` or `preload()` inside a `.gd` file, and asks for an exported property set in the scene instead.

In short, the Godot docs recommend preloaded constants as the normal way to import a script or scene. No published source found here says to avoid literal resource paths in general. One fact holds up, and it is narrow. The editor does not rewrite `res://` paths in scripts when you move a file. That supports flagging `res://` literals on fragility grounds. A `uid://` literal survives moves, so flagging it needs the dependency-injection argument alone, and no source makes that argument for file paths.

### 1a. GDQuest dependency injection glossary: not found (loose for the general idea)

Page: https://www.gdquest.com/library/glossary/dependency_injection/ (shows Updated 2026/05/31).

The page lists the lookups to avoid, and all of them are node lookups:

> "you could also find the player node by saving a reference in a singleton, using node groups, or using get_node() with a hardcoded path."

The page never mentions `load`, `preload`, `res://` or file paths. It does list resources among dependencies in its definition, which is general support at best:

> "game entities often need to reference other objects, resources, or signals. Rather than having each object find or create what it needs, you pass references around."

### 1b. Godot docs "Godot interfaces": loose, and partly against the rule

Page: https://docs.godotengine.org/en/4.7/tutorials/best_practices/godot_interfaces.html

The page presents `load`, `preload` and `@export var x: Script` side by side as equal options and gives no advice against literal paths. Its code example treats preloaded constants as the convention:

> "Note that users load scenes and scripts, by convention, with PascalCase names (like typenames), often into constants."

followed by `const MyScene = preload("my_scene.tscn") # Static load`.

It mentions passing resources by reference, without preferring it:

> "When designing how objects will access data, don't forget that one can pass resources around as references as well."

The "doesn't break if moved" comment on the same page is about nodes, not files:

> "Fastest. Doesn't break if node is moved in the Scene tree dock. Node must be selected in the inspector as it's an exported property."

### 1c. Other Godot 4.7 docs pages: not found, and one page contradicts the rule

No page in `tutorials/best_practices/`, `tutorials/scripting/resources.rst` or `getting_started/` recommends exporting resources over hard-coding their paths. I grepped the 4.7 tutorials for "hard-cod" and "hardcod". The only hits about paths concern node paths (`scene_unique_nodes.rst`).

"Logic preferences" (https://docs.godotengine.org/en/4.7/tutorials/best_practices/logic_preferences.html) recommends the literal preload as the default:

> "If one wishes only to 'import' another class resource (script or scene), then using a preloaded constant is often the best course of action."

It offers `@export` only as the exception:

> "If the 'imported' class is liable to change, then it should be a property instead, initialized either using an @export or a load() (and perhaps not even initialized until later)."

"GDScript exported properties" (https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html) warns that an exported Resource loads eagerly. For large scenes it points to a path export, which ends in a `load()` call anyway:

> "Using @export variables for Resource objects makes them a dependency of the instance, meaning that all the resources referenced by @export variables are loaded when the scene containing the script is loaded."

"Scene organization" (https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html) argues for loose coupling in general, but its examples concern node paths and signals, not files:

> "Reusing the scene in multiple places creates issues because the node paths do not find their targets and signal connections established in the editor break."

KidsCanCode's 4.x recipe on node communication makes the same point about node paths only (https://kidscancode.org/godot_recipes/4.x/basics/node_communication/index.html):

> "The downsides of this approach are that you have to specify the node path, and if that changes later, you'll have to edit the code as well."

### 1d. Behaviour facts

**The editor does not rewrite `res://` literals in `.gd` files when you move a file: verified.**

Godot blog, "UID changes coming to Godot 4.4", Hugo Locurcio (maintainer), 15 January 2025 (https://godotengine.org/article/uid-changes-coming-to-godot-4-4/):

> "Since Godot 3.x, the editor already updates path references if files are moved within the FileSystem dock."

and, on the drawbacks of that system:

> "file paths in scripts are left unchanged"

Proposal godotengine/godot-proposals#531, "Change load() and preload() paths in scripts when moving files in the FileSystem dock", is still open (https://github.com/godotengine/godot-proposals/issues/531). Calinou (member) wrote in 2020:

> "Right now, we don't seem to have anything that performs automatic changes to scripts in the editor, so we'd need to add a system for automatic edits first."

Engine source at `4.7.2-stable` agrees. `FileSystemDock::_update_dependencies_after_move` calls `ResourceLoader::rename_dependencies` for each file that depends on the moved one (https://github.com/godotengine/godot/blob/4.7.2-stable/editor/docks/filesystem_dock.cpp#L1676). The GDScript loader implements `get_dependencies` (https://github.com/godotengine/godot/blob/4.7.2-stable/modules/gdscript/gdscript_resource_format.cpp#L74) but I found no `rename_dependencies` override in any top-level file of `modules/gdscript/`. The base `ResourceFormatLoader::rename_dependencies` only calls a script virtual, so for `.gd` files the move pass changes nothing.

**`uid://` paths in scripts survive a move: verified, with a condition.**

The same blog post:

> "using UIDs means that the paths to other referenced resources can safely change without breaking the script, even if the files are moved outside Godot."

For scripts and shaders, the UID lives in a `.uid` sidecar file, which has to move with the file:

> "when you move a script or shader outside Godot, you should also move the .uid file along with it."

I tested this on Godot 4.7.2.stable.official.ed1daf0bf, headless. A script called `load("uid://vv4m8alwcmv5")` on a `.tres` whose header carries that uid.

1. Before the move, it loaded `res://a/thing.tres`.
2. After `mv a/thing.tres b/` outside the editor and one `godot --headless --editor --quit` rescan, it loaded `res://b/thing.tres`.
3. After a second move with no rescan, it failed with "Cannot open file 'res://b/thing.tres'". The uid cache still pointed at the old path.

So a uid reference survives a move once the editor has rescanned the project. Running from source right after an outside move, before any rescan, fails.

**`@export_file` stores a uid since Godot 4.4: verified.**

"Upgrading from Godot 4.3 to Godot 4.4" (https://docs.godotengine.org/en/4.7/tutorials/migrating/upgrading_to_godot_4.4.html), citing PR godotengine/godot#97912:

> "When assigning a new value from the Inspector, the path is now stored and returned as a uid:// reference instead of the traditional res:// path"

The 4.7 class reference for `@export_file_path`, added in 4.5 (https://docs.godotengine.org/en/4.7/classes/class_@gdscript.html#class-gdscript-annotation-export-file-path):

> "Same as @export_file, except the file will be stored as a raw path. This means that it may become invalid when the file is moved."

The 4.7 `@export_file` entry itself does not mention uids. The hint it uses, `PROPERTY_HINT_FILE`, does (https://docs.godotengine.org/en/4.7/classes/class_@globalscope.html#class-globalscope-constant-property-hint-file):

> "By default the file will be stored as UID whenever available. You can use ResourceUID methods to convert it back to path."

"Whenever available" means a file without a uid keeps its `res://` path.

### What this means for the rule

- Flagging literal `res://` in scripts has a sourced reason: the editor keeps scene and resource references up to date on a move, but not script string literals.
- The docs call `const X = preload("res://...")` the normal way to import a scene or script. A rule that flags it on DI grounds goes against the official best-practices page. Expect projects to need an opt-out.
- A `uid://` literal is not fragile on moves. Flagging it rests only on the coupling argument, and the sources above make that argument for nodes, not files.
- The docs' own alternative for large scenes is `@export_file`, which stores a uid and then calls `load(path)` on a variable, not a literal. The rule would not flag that.

## 2. `inheritance-depth`

### 2a. Chidamber and Kemerer 1994: verified

Source: S. R. Chidamber and C. F. Kemerer, "A Metrics Suite for Object Oriented Design", IEEE TSE 20(6), June 1994, pp. 476-493. I read the copy on Kemerer's University of Pittsburgh page: https://sites.pitt.edu/~ckemerer/CK%20research%20papers/MetricForOOD_ChidamberKemerer94.pdf. It is a scanned PDF with no text layer, so I transcribed from page images. MIT DSpace has an entry under the same title: https://dspace.mit.edu/handle/1721.1/48424.

Definition, p. 483:

> "Depth of inheritance of the class is the DIT metric for the class. In cases involving multiple inheritance, the DIT will be the maximum length from the node to the root of the tree."

Theoretical basis, p. 483:

> "DIT is a measure of how many ancestor classes can potentially affect this class."

The three viewpoints, p. 483:

> "1) The deeper a class is in the hierarchy, the greater the number of methods it is likely to inherit, making it more complex to predict its behavior."

> "2) Deeper trees constitute greater design complexity, since more methods and classes are involved."

> "3) The deeper a particular class is in the hierarchy, the greater the potential reuse of inherited methods."

So CK count deep trees against complexity and in favour of reuse. They do not tie DIT to coupling. Coupling is their separate CBO metric.

Empirical data, p. 484, Table II. Site A (C++) has median DIT 1 and max 8. Site B (Smalltalk) has median 3 and max 10. CK read shallow trees as possible missed reuse, not as good design:

> "At both Site A and Site B, the library appears to be top heavy, suggesting that designers may not be taking advantage of reuse of methods through inheritance."

CK propose no threshold.

### 2b. Godot docs, GDQuest, KidsCanCode on depth or composition

**Godot 4.7 docs: not found** for any advice to limit inheritance depth. I grepped the 4.7 `tutorials/` and `getting_started/` rst for "composition over", "deep inherit", "inheritance tree" and "inheritance hierarch".

The design philosophy page promotes inheritance next to composition (https://docs.godotengine.org/en/4.7/getting_started/introduction/godot_design_philosophy.html):

> "It's different from prefabs you find in several 3D engines, as you can then inherit from and extend those scenes."

"Data preferences" (https://docs.godotengine.org/en/4.7/tutorials/best_practices/data_preferences.html) gives loose support on performance grounds only. It counts engine classes too:

> "the queries are linear-time operations dependent on the Object's inheritance hierarchy size."

"Scene organization" (https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html) is the only page that speaks to composition directly, and it says nothing on inheritance depth. It disagrees with GDQuest's "Godot is built on composition":

> "Godot's node trees form an aggregation relationship, not one of composition."

"Scenes versus scripts" and "Godot interfaces" say nothing about depth.

**GDQuest: loose.** No page gives a depth limit.

Object-oriented programming glossary, shows Updated 2025/10/11 (https://www.gdquest.com/library/glossary/object_oriented_programming/):

> "This problem is so common that the "composition over inheritance" mantra has become a common saying in the programming world."

> "Inheritance is often limited."

Composition glossary, shows Updated 2026/05/31 (https://www.gdquest.com/library/glossary/composition/):

> "Godot is built on composition and promotes it."

Entity-component pattern, created 2021/03/04 and tagged Godot 3.x (https://www.gdquest.com/library/pattern_entity_component/). This is the only text found that names deep trees as a cost:

> "Systems take care of keeping track and updating components, and you do not have to copy-paste code or have deep class inheritance trees."

and

> "Inheritance that merges responsibilities instead of extending them breaks down. Defeating that problem is why composition exists."

The GDQuest inheritance glossary (https://www.gdquest.com/library/glossary/inheritance/) describes the chain neutrally. It says Node "extends RefCounted", which is wrong: `ClassDB.get_parent_class` on Godot 4.7.2 gives Area2D, CollisionObject2D, Node2D, CanvasItem, Node, Object. Do not quote that chain.

**KidsCanCode: not found.** The 4.x recipes sitemap (https://kidscancode.org/godot_recipes/4.x/sitemap.xml) has no inheritance or composition recipe. A web search listed a 3.x inheritance recipe (https://kidscancode.org/godot_recipes/3.x/recipes/godot3_inheritance/). I did not read it, and it targets Godot 3.

### 2c. Published thresholds

| Source | Number | What it counts | Framework or library ancestors |
|---|---|---|---|
| Chidamber and Kemerer 1994 | none | path length to root, root = 0 | not addressed |
| NASA SATC, Rosenberg, STC 1998 | none, "Low (trade-off)" | steps to root, root = 0 | not addressed |
| Lorenz and Kidd 1994 | not found | | |
| .NET CA1501 | 5 | levels of inheritance | `System.*` excluded, always |
| Visual Studio DIT metric page | "6 or greater" (5 without `System.Object`) | levels, `System.Object` counts as 1 | counts `System.Object` |
| SonarQube Java S110 | more than 5 (5 without `java.lang.Object`) | superclass chain length | counts `java.lang.Object`. Stops at Android, Spring, Swing, Eclipse, IntelliJ, JavaFX by default |
| pylint R0901 `max-parents` | 7 | number of distinct ancestors, not depth | ignores a fixed stdlib list. Third-party ancestors count unless listed in `ignored-parents` |
| detekt | no rule | | |

Details and quotes follow.

**NASA SATC.** L. H. Rosenberg, "Applying and Interpreting Object Oriented Metrics", Software Technology Conference, Utah, April 1998. I read the mirror at https://www.cs.purdue.edu/homes/apm/courses/BITSC461-fall03_SoftwareEngineering/metrics-slides/nasa-rosenberg-study.html. It defines DIT as:

> "the maximum number of steps from the class node to the root of the tree and is measured by the number of ancestor classes."

and gives no number, only a trade-off:

> "A high Depth in Tree will increase maintainability complexity but also shows increased reuse."

**Lorenz and Kidd 1994, "Object-Oriented Software Metrics: A Practical Guide" (Prentice Hall): not found.** I could not reach the book or a secondary source that quotes its number, so I report none. M. Cartwright's PhD thesis (Bournemouth, 1998, https://eprints.bournemouth.ac.uk/390/1/Cartwright%2CMichelle_Ph.D._1998.pdf) confirms only that the book gives thresholds, and criticises them:

> "We are presented with suggested thresholds for each measure, again with little or no explanation as to why or how the figures are derived."

**.NET CA1501** (https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1501), default threshold 5:

> "A type is five or more levels deep in its inheritance hierarchy."

> "By default, all types from the System.* namespace are excluded. No matter what value you set, this default value is added."

**Visual Studio DIT metric page** (https://learn.microsoft.com/en-us/visualstudio/code-quality/code-metrics-depth-of-inheritance). Its "6" and CA1501's "5" are the same limit. CA1501 leaves out `System.*`, while this page counts `System.Object` as 1. In CA1501's own example, `FifthDerivedClass` has five ancestors outside `System` and would score 6 here. The page also admits there is no data behind the limit:

> "This rule issues a warning when the depth of inheritance reaches 6 or greater"

> "Although there is no empirical evidence to support it, several resources suggest that a DIT around 5 or 6 should be an upper limit."

> "Since all classes inherit from System.Object, the depth is 1 currently."

**SonarQube Java S110**, `DepthOfInheritanceTreeCheck.java` at sonar-java commit `4ac9d03f` (https://github.com/SonarSource/sonar-java/blob/4ac9d03fe7c36ce93df8637b7852bb2589b2cef6/java-checks/src/main/java/org/sonar/java/checks/DepthOfInheritanceTreeCheck.java). It sets `DEFAULT_MAX_DEPTH = 5` and has a `filteredClasses` property:

> "Classes to be filtered out of the count of inheritance. Ex : java.fwk.AbstractFwkClass, java.fwkPackage.*"

The loop stops counting at the first superclass that matches the built-in framework list (`android.**`, `com.intellij.**`, `com.persistit.**`, `javax.swing.**`, `javafx.scene.**`, `org.eclipse.**`, `org.springframework.**`) or a user pattern. `java.lang.Object` is not on the list, so a plain class scores 1.

**pylint R0901 `too-many-ancestors`**, `design_analysis.py` at commit `8402d01e` (https://github.com/pylint-dev/pylint/blob/8402d01e758f133a84ec446661be579d96793ac9/pylint/checkers/design_analysis.py). The default is `max-parents = 7`. It counts the set of all ancestors, so multiple inheritance adds width as well as depth. `STDLIB_CLASSES_IGNORE_ANCESTOR` skips `builtins.object` and some collections and abc classes. The `ignored-parents` option:

> "List of qualified class names to ignore when counting class parents (see R0901)"

**detekt: not found.** The default config at commit `04baecef` (https://github.com/detekt/detekt/blob/04baecef3a66d7051557d3137f53630f92fc032d/detekt-core/src/main/resources/default-detekt-config.yml) has no inheritance-depth rule. Its only inheritance rule is `UnnecessaryInheritance`.

**Secondary: Aivosto Project Analyzer** (https://www.aivosto.com/project/help/pm-oo-ck.html):

> "A recommended DIT is 5 or less. The Visual Studio .NET documentation recommends that DIT <= 5 because excessively deep class hierarchies are complex to develop. Some sources allow up to 8."

### What this means for the rule

- Every tool above that has the rule leaves out framework or standard-library ancestors by default. That supports counting only project scripts and ignoring the engine chain (Node, CanvasItem and so on).
- Once the root object is excluded, CA1501, the VS page and Sonar all flag a class with five project-level ancestors. That matches a count over project scripts only. Microsoft itself says no empirical evidence backs the number. CK and SATC give no number.
- Conventions differ on where counting starts. CK and SATC put the root at 0. VS and Sonar count the language root object, so a plain class scores 1. gdarch should document which convention it uses.
- The only Godot-ecosystem text that names deep inheritance trees as a cost is a 2021 GDQuest page tagged Godot 3.x. The Godot 4.7 docs promote inheritance and never cap it.
