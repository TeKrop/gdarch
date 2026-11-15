# What architecture reports show

Research for [issue #31](https://github.com/TeKrop/gdarch/issues/31), done on 2026-11-15, for the map [Chart the way to a gdarch v1.x report spec](https://github.com/TeKrop/gdarch/issues/30). It feeds [The v1.x fact list](https://github.com/TeKrop/gdarch/issues/33), which picks the list. This file doesn't pick.

"The v1 model" below means the decisions in [What counts as a dependency edge](https://github.com/TeKrop/gdarch/issues/3), [The v1 rule list](https://github.com/TeKrop/gdarch/issues/8) and its amendments, [Scene-structure rules](https://github.com/TeKrop/gdarch/issues/15), [Folder-level dependency cycles](https://github.com/TeKrop/gdarch/issues/16) and [Rules for the audit gaps](https://github.com/TeKrop/gdarch/issues/17). Each candidate fact gets one of three statuses:

- **Held.** The model keeps the fact as it is, because a rule already needs it.
- **Derivable.** The report can compute the fact from held data, with no new extraction.
- **New extraction.** The parser or the scene reader must collect something v1 doesn't keep.

Source strength uses the glossary's terms. A verified source defines the fact. A loose source only points at it. "Tool only" means a tool shows the fact but no published reference defines it. [#8](https://github.com/TeKrop/gdarch/issues/8) says teklondike, broquel and agent skills are not sources, so they appear here as prior art only.

## Answer

Every tool in the survey shows the same core: a dependency graph that can be folded to folders, the cycles in it, and per-element coupling counts. Most add one ranked list, such as fan-in, hotspots or violations, and a summary block of counts. The interactive tools all use the same few moves: drill into a folder, focus on one element and its neighbours, filter by edge kind, and search.

The v1 model already holds most of what a Godot report needs. File-level dependencies with mechanism and confidence, signal flows, node accesses, autoloads, `instances` and `extends` edges, the unresolved count and every violation are all kept because rules need them. Folder graphs, fan-in and fan-out, Martin's instability, a dependency structure matrix, file cycles, orphans and the inheritance trees are derivable from them.

The facts that need new extraction or clash with v1 decisions are few, and ticket 33 should weigh them first:

1. **Abstractness and distance from the main sequence.** v1 knows declared ports and their adapters, but doesn't keep `@abstract`.
2. **Scene node trees, node groups, input actions and RPC.** v1's vertices are files, so it keeps no node tree.
3. **Signal chains.** v1 has no published source for them and doesn't extract "a handler that emits".
4. **Longer folder cycles.** v1 reports only mutual pairs, and #16 put longer cycles in the v1.x fog.
5. **Clustering by Louvain.** #8 dropped it because it depends on the seed, which clashes with byte-identical output.
6. **Complexity and git history facts** (hotspots, churn, change coupling). Complexity is out of scope per #17, and git history breaks "one snapshot".

## What each tool shows

| Tool | Facts shown | How it is drawn | Interactive |
|---|---|---|---|
| [dependency-cruiser](https://github.com/sverweij/dependency-cruiser/blob/main/doc/cli.md) | Module graph, the same graph folded to folders (`ddot`, `archi`) or flattened, rule violations with summary counts, a dependency matrix, and a `metrics` table with N, Ca, Ce and I per folder and module. Options focus on a module and its neighbours (`--focus`, `--focus-depth`), show what reaches a module (`--reaches`), or fold to a folder depth (`--collapse`). | Graphviz dot, Mermaid, D2, an HTML table for the matrix, an HTML violation report, text tables | Only `dot-webpage`: it highlights a module's edges on hover and pins them on click |
| [Madge](https://github.com/pahen/madge) | Module graph, circular dependencies, orphans (nothing depends on them), leaves (they depend on nothing), skipped-file warnings | Graphviz image or DOT. Colours: red for a node in a cycle, green for a node with no dependencies, blue for the rest | No |
| [import-linter](https://import-linter.readthedocs.io/en/stable/) | `lint-imports` prints contracts kept and broken. The [`explore` UI](https://import-linter.readthedocs.io/en/stable/ui/) shows the graph of a package's direct children, with import counts on edges, module counts on nodes, and a minimal set of "cycle breakers" drawn dashed. `drawgraph` emits DOT. | Browser UI served from a local web server, plus DOT | Click a package to drill into its children. Sidebar toggles for counts and cycle breakers |
| [NDepend](https://www.ndepend.com/docs/code-metrics) | Per assembly: Ca, Ce, relational cohesion, I, A, D. Per namespace: Ca, Ce, Level. Per type and method: Rank, a PageRank. The [dependency structure matrix](https://www.ndepend.com/docs/dependency-structure-matrix-dsm) shows coupling weights in cells, black cells for mutual use, red squares for cycles. The HTML report has a summary, a build order, an abstractness versus instability chart, a graph, the matrix and a treemap, according to [a 2021 blog](https://likewastoldtome.blogspot.com/2021/08/x-ray-stoneassembliesmassauth-with.html). | Graph, matrix, treemap, scatter chart | The matrix expands rows, triangularizes, and switches to indirect use. The HTML report's interactivity is not checked |
| [Sonargraph](https://www.hello2morrow.com/products/sonargraph/architect9) | Exploration view: a tree with arcs, cycle groups in red. Graph view: a layered graph of any selection. Cycle view: one cycle group with the proposed cuts, for example 10 of 43 edges to break a 13-package cycle. Metrics including cyclicity, ACD and NCCD. Git churn treemaps. | Layered graph, tree with arcs, 2D and 3D treemaps | Drill down, expand incoming and outgoing edges, jump to the source line, simulate a refactoring |
| [Structure101](https://www.sonarsource.com/structure101/docs/java/studio/content/restructure101/uielements) | Levelized structure map, tangles found through a minimum feedback set, "fat" and "tangle" over-complexity percentages ([tangles page](https://www.sonarsource.com/structure101/docs/java/studio/content/restructure101/tangles), [measuring complexity](https://www.sonarsource.com/structure101/docs/java/studio/content/xs/measuring-complexity)) | Levelized map, over-complexity chart | Browse, filter, a dependency breakout panel that lists the code edges behind one arrow |
| [CodeScene](https://codescene.io/docs/guides/technical/hotspots.html) | Hotspots: files with high change frequency and low code health, ranked. Change coupling: files that change together. Code health per file. | Zoomable circle packing, folders as circles holding files, colour by the chosen aspect | Zoom and select. All facts come from git history |
| [Emerge](https://github.com/glato/emerge) | Dependency, inheritance and complete graphs. Fan-in, fan-out, SLOC, Louvain clusters, TF-IDF. Heatmap of SLOC times fan-out. | D3 force layout on a canvas, cluster colours, concave hulls around clusters | Search, select, highlight, zoom, drag, dark mode |
| Godot editor [Dependency Editor and Orphan Resource Explorer](https://github.com/godotengine/godot/blob/master/editor/file_system/dependency_editor.cpp) | For one file: "Dependencies For", "Owners of: %s (Total: %d)", "Fix Broken". Project-wide: resources nothing owns. | Dialog lists | Open, fix a broken path, delete orphans |
| [broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) | Zero-config "architecture portrait": file and folder cycle counts, orphan scripts, top fan-in, autoload coupling ("GameState ← 24 files"), upward traversal mean, max and site count, unresolved edge count. `graph --format json` exports the whole graph. Read at [README lines 53 to 65](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/README.md). | Text block | No |
| [gdhealth](https://github.com/q-rault/gdhealth/tree/92c841a72d5ad61e8689690fd488dea09d2f910b) | `summary.txt`: counts of files, edges, cycles, cross-group dependencies, findings, parser warnings, then top files by hotspot score. The `emerge-html` viewer adds a file graph with Louvain colours, a "change priority" heatmap, a signal flow list, a Godot inventory (autoloads, input actions, group operations, RPC endpoints and calls, exported properties, node bindings, lifecycle callbacks), policy findings, top functions, git churn and duplicates. Read in [`src/output/browser.rs`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/src/output/browser.rs) and [`interpreting-reports.mdx`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/docs/content/docs/interpreting-reports.mdx). | One HTML file. Graph data sits in a `<script type="application/json">` tag, drawn as SVG by a hand-written force layout, no library. Also DOT. | Search, edge-kind filters, community or heatmap mode, click and box select, zoom, resizable side panels, tooltips on every section label |
| [godot-map](https://pypi.org/project/godot-map/) 0.3.0 | `PROJECT_MAP.md`: autoloads and their signals, each signal with its emitters and listeners in code and scenes, each scene with its scripts, instances, connections and node tree, the `class_name` index, unreferenced scripts, groups, broken references. `--who X` prints everything that uses a path, class or signal, as a tree to a depth. `--mermaid` adds a scene-instance graph. | Markdown, JSON, Mermaid | No. Made for coding agents |
| teklondike `tools/codemap/` | Class boxes in folder compounds. Edge kinds signal, connect, parent and child, port and adapter, uses. Four coupling marks: fan-out and fan-in badges, Louvain cluster mismatch with a side list, signal chains of 4 or more hops. | Cytoscape.js with fcose, inlined by `<script>` tags, opened from `file://` | Filter per edge kind and folder, coupling toggle, click a box to dim the rest and list its edges, fan-in and fan-out |

Other Godot addons turned up but show less: [Scene Dependency Viewer](https://store.godotengine.org/asset/mesh-lab/scene-dependency-viewer/) lists files with their dependency count, dependents, broken references and unused files. [SignalVisualizer](https://github.com/Ericdowney/SignalVisualizer) draws the persisted signal connections of the current scene in a `GraphEdit`, and its debugger logs live emits.

## Published sources for report facts

| Fact | Source | Strength | Notes |
|---|---|---|---|
| Afferent and efferent coupling, instability `I = Ce / (Ca + Ce)` | Robert C. Martin, "OO Design Quality Metrics", [comp.object post](https://groups.google.com/g/comp.object/c/yVDx_b3ij8s/m/lsC2gcGvmpgJ) | Verified for categories, loose for files | Martin counts classes outside a category that depend on classes inside it. A category is a package, so the matching gdarch unit is a folder group. Per file, the formula still works but the source doesn't define it. I read Ca, Ce and I in the post. #8 dropped instability as a rule, which says nothing about a report fact. |
| Abstractness `A` and distance from the main sequence `D = abs(A + I - 1)` | Martin, as stated by [NDepend](https://www.ndepend.com/docs/code-metrics), which cites Martin's 2006 book | Verified by a secondary source only | I didn't reach Martin's own text for A and D. The [USP copy of the 1994 paper](https://bccdev.ime.usp.br/tccs/2010/lucianna-joao/arquivos/referencias/oodmetrics.pdf) refused the connection. NDepend calls D above 0.7 "might be problematic". |
| Dependency structure matrix, partitioning into block triangular form | Sangal, Jordan, Sinha and Jackson, [Using Dependency Models to Manage Complex Software Architecture](https://groups.csail.mit.edu/sdg/pubs/2005/oopsla05-dsm.pdf), OOPSLA 2005 | Verified | "A mark in the ith column and jth row when the ith task depends on the jth." No marks on the diagonal. Partitioning groups mutually dependent tasks so all marks fall below the diagonal or inside groups. |
| Acyclic dependencies, cycles | Martin, acyclic dependencies principle; import-linter acyclic siblings | Verified, already cited by `dependency-cycle` in #8 | |
| Level, levelization | John Lakos, *Large-Scale C++ Software Design*, 1996; NDepend's [Level](https://www.ndepend.com/docs/code-metrics) credits Lakos | Loose | Level 0 uses nothing, otherwise 1 plus the highest level used, none for elements in a cycle. I didn't read the book. |
| Cumulative component dependency, ACD, NCCD | Lakos via [third-party notes](https://mitshan1994.github.io/cpp/2023/02/21/Notes-Large-Scale-CPP.html) and [Lattix docs](https://docs.lattix.com/lattix/userGuide/Metrics.html) | Loose | Not checked against the book. |
| Cyclicity | hello2morrow [slide deck](https://res.cloudinary.com/skillsmatter/image/upload/v1634142776/q4cooyjmpmiptnc7wfnq.pdf) | Tool only | A cycle group's cyclicity is its size squared. |
| Minimum feedback set, cycle breakers | Structure101 [tangles](https://www.sonarsource.com/structure101/docs/java/studio/content/restructure101/tangles); import-linter UI | Tool only | The exact problem is NP-hard, so a tool needs a heuristic, and gdarch's would have to give the same bytes every run. |
| Louvain communities | Blondel et al., [Fast unfolding of communities in large networks](https://arxiv.org/abs/0803.0476), 2008 | Verified for the algorithm | The paper's comments say v2 studies "the role played by the ordering of the nodes". That is the seed problem #8 cited when it dropped community mismatch. |
| PageRank as a ranking of types | NDepend [TypeRank](https://www.ndepend.com/docs/code-metrics) | Tool only | |
| Depth of inheritance | Chidamber and Kemerer 1994 | Verified definition, already cited by `script-inheritance-depth` | |
| Hotspots, change coupling | CodeScene [hotspots](https://codescene.io/docs/guides/technical/hotspots.html) | Tool only | Needs git history. |
| Godot facts: autoloads, event bus, signals up, node access, scene inheritance, missing paths | The Godot docs, GDQuest, KidsCanCode and abmarnie pages already cited by the v1 rules in #8, #15 and #17 | Same strength as in those rules | A fact page can reuse its rule's source. |

## Candidate facts

### Graphs

| Fact | Shown by | Source and strength | v1 model status |
|---|---|---|---|
| File dependency graph, each edge with mechanism and confidence | All tools; codemap's uses and connect edges | Martin, verified for the idea of a dependency | Held. #3 keeps every occurrence with file, line, mechanism and confidence. |
| Folder graph, edges counted in distinct file pairs | dependency-cruiser `ddot` and `--collapse`, import-linter UI, Sonargraph | Martin, verified for categories | Derivable from file dependencies and the `folders` globs of #16. The `folders` default of `res://*` gives one folding, and the user's globs override it. |
| Edge weight: dependencies behind one arrow | import-linter "Import totals", Structure101 breakout panel, NDepend cell weights | DSM paper, verified for weighted cells | Held. Counting rules already count distinct pairs. |
| Layer graph with allowed and forbidden arrows | import-linter layers, Sonargraph architecture checks | import-linter, verified | Derivable from layers in `gdarch.toml` and file dependencies. |
| Signal flow graph, declarer to handler | codemap signal edges, godot-map, gdhealth signal list, SignalVisualizer | Godot docs on signals; GDQuest, verified as cited by the signal rules | Held. #3 keeps signal flows apart from dependencies. |
| Scene instancing graph | godot-map `--mermaid`, codemap parent and child edges | Godot docs, instancing | Held as `instances` dependencies. `add_child()` makes no dependency, so dynamic children are missing, unlike codemap. |
| Script inheritance tree | Emerge and gdhealth inheritance graph | Chidamber and Kemerer, verified definition | Held as `extends` dependencies. |
| Inherited scene tree | None of the tools | abmarnie, loose, per #15 | Derivable. `scene-inheritance-depth` already reads the root node's `instance=`. Check that the model keeps it as a separate fact from `instances`. |
| Port and adapter view | codemap pink borders | Cockburn, verified, per #8 | Held for declared ports. `port-only-use` finds adapters through `extends`. |
| Focus and reach: one file, its neighbours to a depth, or everything that reaches it | dependency-cruiser `--focus` and `--reaches`, godot-map `--who --depth`, codemap click, Godot editor "Owners of" | Tool only | Derivable. It is a view on the held graph, not a new fact. |
| Clusters by community detection | codemap, gdhealth, Emerge | Blondel et al., verified algorithm | Derivable, but it clashes with byte-identical output unless the algorithm is fixed and run in Rust with a fixed order. Layout in the browser is allowed by the map; clustering written into the page is not layout. |

### Matrices

| Fact | Shown by | Source and strength | v1 model status |
|---|---|---|---|
| Dependency structure matrix of folders or files, partitioned | NDepend, dependency-cruiser `html` and `csv`, Lattix | Sangal et al., verified | Derivable. Partitioning needs the strongly connected components, which `dependency-cycle` already computes. |
| Mutual pairs marked in the matrix | NDepend black cells | Sangal et al., verified | Held at folder level as `folder-cycle` violations. Derivable at file level. |

### Rankings and metrics

| Fact | Shown by | Source and strength | v1 model status |
|---|---|---|---|
| Fan-in and fan-out per file | dependency-cruiser Ca and Ce, broquel top fan-in, gdhealth, codemap badges | Martin, loose for files per #8 | Held. `fan-in` and `fan-out` count them. |
| Ca, Ce and instability per folder group | dependency-cruiser `metrics`, NDepend | Martin, verified for categories | Derivable from file dependencies and folder groups. |
| Instability per file | dependency-cruiser `metrics` per module | Martin, loose | Derivable. |
| Abstractness and distance from the main sequence | NDepend chart and metrics | Martin through NDepend, primary text not read | New extraction. v1 doesn't keep `@abstract` or count abstract scripts per folder. Declared ports alone would give a partial A. |
| Level per file or folder | NDepend Level, Structure101 levelized map | Lakos, loose | Derivable on the acyclic part. Files in a cycle get no level. |
| Rank, a PageRank of files | NDepend | Tool only | Derivable. Floating point output needs fixed rounding to stay byte-identical. |
| Autoload coupling: files that use each autoload | broquel "GameState ← 24 files", gdhealth autoload accesses | Godot docs on autoloads, verified on avoiding global state per #8 | Held as `autoload` dependencies. |
| Public interface width per class | gdhealth function counts | Basili et al., loose, per #17 | Held. `public-interface` counts methods, properties and signals. |
| Inheritance depth per script and per scene | gdhealth inheritance graph | Chidamber and Kemerer; abmarnie | Held by `script-inheritance-depth` and `scene-inheritance-depth`. |
| Upward node access stats: mean, max, site count | broquel portrait | KidsCanCode, verified per #8 | Held. Node accesses are kept with their paths. |
| Complexity, hotspot score, top functions | gdhealth, Emerge heatmap, CodeScene code health | McCabe; others tool only | New extraction, and #17 puts complexity metrics out of scope. Ticket 33 should note the conflict, not reopen it here. |
| Churn, change coupling, bus factor | CodeScene, Sonargraph, gdhealth | Tool only | Outside the model. Needs git history, which clashes with "one snapshot". |

### Counts and inventories

| Fact | Shown by | Source and strength | v1 model status |
|---|---|---|---|
| Summary counts: files, dependencies, cycles, violations per rule and level | gdhealth `summary.txt`, dependency-cruiser `err-html`, broquel portrait | Tool only | Held. |
| File cycles: strongly connected components with one cycle path | Madge, gdhealth, broquel, Sonargraph cycle groups | Martin, verified | Held by `dependency-cycle`. |
| Folder cycles longer than a pair | Structure101 tangles, Sonargraph | Martin, verified | Derivable from the folder graph, but #16 reports only mutual pairs and put longer cycles in the v1.x fog. |
| Cycle breakers: fewest edges to cut | import-linter, Structure101, Sonargraph cycle view | Tool only | Derivable with a heuristic. It must be deterministic. |
| Orphans: files nothing depends on | Madge, broquel, godot-map, Godot Orphan Resource Explorer, Scene Dependency Viewer | Tool only | Derivable from fan-in 0. The main scene and autoloads from `project.godot` look like orphans, and so do files reached only by a non-literal `load()`. |
| Leaves: files that depend on nothing | Madge | Tool only | Derivable from fan-out 0. |
| Unresolved dependencies and signal flows, per file | broquel, gdhealth parser warnings, codemap status line | Tool only, gdarch's own honesty rule | Held. #3 keeps and counts them. |
| Missing resource paths | broquel universal checks, godot-map `--problems`, Godot "Fix Broken" | Godot docs, verified per #17 | Held by `missing-resource-path`. |
| Violations, linked to their place in a graph | dependency-cruiser `err-html`, gdhealth findings, NDepend rules | Each rule's own source | Held. |
| External file use: dependencies into `addons/` | gdhealth, broquel vendored | Tool only | Held. Rules count them. |

### Godot-specific facts

| Fact | Shown by | Source and strength | v1 model status |
|---|---|---|---|
| Autoload list with each autoload's users | gdhealth, godot-map, broquel | Godot docs, autoloads versus regular nodes | Held. |
| Event buses with their signals, emitters and listeners | godot-map "autoloads and their signals" | GDQuest Events bus, loose per #8 | Derivable. `local-bus-signal` needs bus signals with emit and connect sites. Check that emit sites are kept for every signal, not only bus signals. |
| Signal flows per signal: declarer, connect places, handlers | godot-map, gdhealth, codemap | GDQuest, verified | Held, `[connection]` and code connects both. |
| Signal chains: a handler that emits another signal | codemap chain highlight | None. #8 lists chain length and loops as having no source. | New extraction. `signal-bubbling` only catches a handler whose whole body is one emit. |
| Node accesses per script: `$`, `get_node()`, `%Name`, `get_parent()` | godot-map `--paths`, gdhealth node bindings, broquel traversal | KidsCanCode, Godot docs, verified per #8 and #17 | Held. |
| Subscenes and editable children per scene | None of the tools | abmarnie, loose, per #15 | Held. `instances` plus the `editable-children` reader. |
| Scene node trees | godot-map per-scene trees | Godot docs, scene tree | New extraction. v1's vertices are files and it keeps no node tree. |
| Node groups, input actions, RPC endpoints, exported properties, lifecycle callbacks | gdhealth Godot inventory, godot-map groups | Tool only | New extraction. #3 says group calls make no dependency. |
| `static var` sites, private member access sites | None of the tools | Hevery, Nystrom; Godot style guide, per #8 and #17 | Held by `static-var` and `private-member-access`. |

## How the tools draw it

- **Graph layout.** Graphviz layered layout in dependency-cruiser, Madge and gdhealth's DOT output. Force layouts in Emerge with D3, gdhealth's own SVG code and codemap's fcose. A layered graph in Sonargraph and Structure101, where levels make direction readable without arrows.
- **Folding.** Every tool that scales past a few hundred files folds files into folders and lets the user drill down: import-linter, dependency-cruiser `--collapse`, Sonargraph, Structure101, CodeScene.
- **Colour.** Red marks cycles in Madge, NDepend and Sonargraph. Cluster colours in Emerge, gdhealth and codemap. One colour per edge kind in codemap and gdhealth's filters.
- **Self-contained pages.** gdhealth writes one HTML file with its data in a JSON script tag and no library. codemap inlines Cytoscape.js. dependency-cruiser's `dot-webpage` wraps an SVG. All three open from `file://`. Emerge says its page opens from `file://` but uses Bootstrap and D3, and I didn't check whether it inlines them.
- **Lists next to the picture.** gdhealth and codemap both pair the graph with side lists: findings, clusters, signals, selection details. NDepend and broquel lead with a summary of counts.

## Not checked

- Nothing was installed or run. Every tool claim comes from docs, READMEs or source I read on the web.
- Martin's own text for abstractness and the main sequence. The 1994 paper's USP mirror refused the connection and the Usenet post was cut before those sections. A and D come from NDepend's page.
- NDepend's HTML report. The sample report page loaded only a "Loading" message, so its sections come from a 2021 blog post.
- Structure101's thresholds for fat and tangles, and the exact layout rules of its levelized map. The pages I read don't state them.
- Sonargraph's full metric list and formulas. Cyclicity comes from a vendor slide deck.
- Lakos's book. Level and CCD come from NDepend and third-party notes.
- godot-map, Emerge, Scene Dependency Viewer and SignalVisualizer beyond their READMEs or store pages.
- Whether v1's model keeps scene inheritance and emit sites as separate facts. The rules need them, but the extraction spec isn't written yet.
- The `research` skill named in the ticket isn't installed. The research was done by hand with web search, web fetch and local reading.
