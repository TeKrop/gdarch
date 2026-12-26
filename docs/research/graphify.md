# What Graphify's graph report and viewer offer the gdarch report

Research for [issue #343](https://github.com/TeKrop/gdarch/issues/343), done on 2026-12-26, for the map [Chart the way to a gdarch report spec](https://github.com/TeKrop/gdarch/issues/30). It feeds [The report fact list](https://github.com/TeKrop/gdarch/issues/33) and [A rough report page on teklondike data](https://github.com/TeKrop/gdarch/issues/34). It doesn't pick the fact list.

Graphify was read at [v0.9.133](https://github.com/Graphify-Labs/graphify/tree/93060102f482ff4c757344187fe51b0192bdc3ad), commit `9306010`. File and line references below point at that commit.

## Answer

Borrow a few ideas and none of the code. Graphify doesn't change the choice of Cytoscape.js with cytoscape-dagre.

- Its default `graph.html` doesn't work offline. It loads vis-network from unpkg.com.
- Its community view has no way down to the files. The report's plan to start at folder groups and drill down already does more.
- Its clusters come from a fixed seed, but they are unstable. On teklondike, removing one file changed the clusters a lot for 188 of 224 files. A label made from the main folder would mislead for 4 clusters out of 7.
- The most useful idea is a second renderer it uses for large graphs. It computes positions before it writes the page, by packing groups as squares, with no library.

### Borrow

| Idea | Why | For |
|---|---|---|
| Positions computed by gdarch: one square per folder group, files inside it on a spiral | It shows every file of a large project with no layout engine and no seed. It is an alternative to the Archify ring as the overview | #34 |
| Labels that depend on zoom: group names when zoomed out, file names when zoomed in | It keeps an overview of hundreds of files readable | #34 |
| Bridge files, ranked by betweenness | It is new to #31's list, it has a published source, and it finds files that a ranking by number of dependencies misses | #33 |
| Thin links: two folder groups joined by a single file pair | It is new to #31's list and can point at a cheap refactor. The raw list is long, so it needs a filter | #33 |
| Dashed lines for inferred dependencies | gdarch already keeps each dependency's confidence. Dashes don't rely on color | #34 |
| A side panel whose neighbor list is clickable | A reader walks the graph from file to file, without aiming at small dots | #34 |
| Escape every `<` in the embedded JSON, not only `</` | Graphify had a page go blank because `<!--` followed by `<script` got past the smaller escape | The spec |

### Ignore

| Part | Why |
|---|---|
| vis-network | 686 KiB against 477 KiB for the current choice, and no boxes inside boxes |
| The force layout | It needs the browser to run a simulation, and it shows no direction or layers |
| Leiden or Louvain clusters as the first view | They are unstable, and folder groups are names the reader already knows |
| Labels written by an LLM | gdarch uses no LLM |
| "Surprising connections" as a score | The weights are Graphify's own, with no published source. Most of them reward doubtful edges or mixed file types |
| "God nodes" as a name and as a formula | It adds incoming and outgoing edges, which hides which of the two is high |
| Its list of import cycles | It stops at 5 files per cycle and 20 cycles. gdarch's tangles have no such limit |
| The shape of `graph.json` | It is a NetworkX export with no documented schema |
| Suggested questions | They are prompts for an AI assistant |

## Large graphs

Graphify has three ways to draw a graph. The size decides which one it uses (`graphify/exporters/html.py`, `to_html`, from line 675).

| Case | What it draws |
|---|---|
| Up to 5,000 nodes | Every node, with vis-network |
| Above the limit | One dot per community, with vis-network |
| Above 5,000, when the user raises `--node-limit` | Every node, with Graphify's own canvas renderer |

A node is a function, a class or a file, so 5,000 nodes is far fewer files.

**Layout with vis-network.** The page starts the nodes on a spiral, runs a force simulation (`forceAtlas2Based`) for 200 steps, then freezes it. Community sets the color only. The simulation doesn't know about communities, so nothing keeps one together or draws a box around it.

**Community view.** Each community becomes one dot, sized by its number of members. Each line between two dots counts the edges between them. The view stops there. A click shows the member count and the neighboring communities, but not the members. The command prints `Tip: run with --obsidian for full node-level detail`, so the reader has to export again to another tool. The hosted product differs: its docs say the canvas [starts in a code area view until you search for a node](https://docs.graphify.com/cookbooks/read-your-graph.md). That code isn't in the repository.

**Canvas renderer** (`graphify/exporters/html_large.py`, added in 0.9.121). Python computes every position:

1. It sorts communities by size.
2. It gives each one a square whose side grows with the square root of its member count.
3. It places the squares in rows, like books on shelves.
4. It puts the members inside each square on a sunflower spiral.

The browser then only draws. It skips what is off screen, draws a sample of the edges when zoomed out, and shows community names first and node names later. The page has no external script.

**Compared with the map's plan.** The plan starts at folder groups or layers and drills down. It is the better design, because the reader can always reach the files and folder names mean something to them. The canvas layout still helps with one open point. [Embeddable graph libraries for an offline HTML report](https://github.com/TeKrop/gdarch/issues/32) found no Rust crate that lays out boxes inside boxes, and noted that Cytoscape's `preset` layout accepts positions computed elsewhere. Packed squares are a short piece of Rust that would fill that gap for an overview. They don't show direction, so dagre stays for the folder graph.

If gdarch computes positions, round them to whole numbers before writing them. Rust's documentation says the precision of [`f64::sin`](https://doc.rust-lang.org/std/primitive.f64.html#method.sin) can vary by platform and Rust version. Unrounded values could break the byte-identical rule. A grid inside each square avoids the question.

## Report facts

The strength column uses the glossary's terms. "Tool only" means that no published source defines the fact, as in [What architecture reports show](https://github.com/TeKrop/gdarch/issues/31).

| Fact | How Graphify computes it | Source and strength | gdarch model | In #31's list |
|---|---|---|---|---|
| God nodes | The 10 nodes with the most edges, incoming plus outgoing. Leaves out files, methods, docs and common names such as `str` (`analyze.py:123`) | Tool only for the name and the sum. Martin is loose per file for the separate counts, as in #31 | Derivable | Yes, as fan-in and fan-out |
| Subsystems | Leiden, or Louvain when Leiden isn't installed. Splits a community above 25% of the graph, or a loose one above 50 nodes (`cluster.py:567`) | [Traag et al. 2019](https://arxiv.org/abs/1810.08473) and [Blondel et al. 2008](https://arxiv.org/abs/0803.0476), verified for the algorithms. Neither says a cluster is a subsystem of a program. The split thresholds are tool only | Derivable, with new code | Yes, as Louvain clusters |
| Cohesion of a community | Edges inside it, divided by the possible number (`cluster.py:804`) | Tool only. Graphify cites nothing | Derivable, also for a folder group | No |
| Surprising connections | A score per edge, described below. Keeps the top 5 (`analyze.py:179`) | Tool only | Partly derivable | No |
| Bridge nodes | The 3 nodes with the highest betweenness: how often a node is on the shortest path between two others (`analyze.py:730`) | [Freeman 1977](https://doi.org/10.2307/3033543) defines betweenness. I read the record, not the paper, so its strength is to confirm. No source links it to code quality | Derivable | No |
| Links between communities | One example edge per pair of communities, for single-file projects or when no edge scores | Tool only | Derivable between folder groups | No |
| Import cycles | Cycles of up to 5 files, first 20 (`analyze.py:1008`) | Martin, verified, as in #31 | Held as tangles | Yes |
| Isolated nodes | Nodes with at most one edge | Tool only | Derivable | Yes, as orphans and leaves |
| Edges by confidence | Percentage extracted, inferred and ambiguous | Tool only | Held: certain or inferred, plus the unresolved items | Partly, as the unresolved count |

Nothing in the table needs new extraction, except the parts of the surprise score that gdarch has no equivalent for.

**The surprise score.** It adds points when an edge is ambiguous (3) or inferred (2) rather than extracted (1), joins two file types (2), crosses top-level folders (2), crosses communities (1), or joins a node with few edges to one with many (1). In a Godot project, a scene that uses a script always joins two file types. Doubtful edges score highest, so the top of the list shows what the tool is least sure of. Graphify's own [review of its httpx example](https://github.com/Graphify-Labs/graphify/blob/93060102f482ff4c757344187fe51b0192bdc3ad/worked/httpx/review.md) gives this section 4 out of 10 and calls 3 of the 5 results obvious. That review is old and simulated, so it is weak evidence. gdarch has a better answer to "which link shouldn't be here": the project's own `[[forbid]]` rules and layers.

### Facts #31 doesn't list

I computed these on teklondike to see whether they say anything. The method is under [Measurements](#measurements).

- **Bridge files.** Of the 10 files with the highest betweenness, following the direction of dependencies, 5 aren't among the 10 files with the most dependencies: `rule_set.gd`, `spell_button.gd`, `referee_context.gd`, `net.gd` and `match_room.gd`. So the ranking adds information. The values are decimal numbers, so gdarch would need fixed rounding and a tie-break by path.
- **Thin links.** 48 of the 127 links between two folders rest on a single file pair, such as `app/changelog` to `app/magik` through `changelog.gd` and `spell_button.gd`. Some look worth cutting. Others are normal, such as the 5 that start at `debug_overlay.gd`. A plain list is too long, so the fact needs a filter, or it could be a style on the folder graph's arrows.
- **Cohesion of a folder group.** It is easy to compute, but the formula divides by all possible pairs, so a large folder always scores low. I would leave it out.

## Determinism

**Seed.** Graphify fixes it. Both algorithms get seed 42 (`cluster.py:300` and `cluster.py:483`).

**Same communities for the same input.** This is now the goal, and it took several fixes. Python's string hashing changes the order of sets on each run, so a fixed seed wasn't enough. A comment at `cluster.py:358` records 70 communities in one run and 69 in another on the same graph. Graphify now sorts nodes and edges first. Since 0.9.66, `update`, `extract`, `cluster-only` and `label` also restart Python with `PYTHONHASHSEED=0`. Two limits remain. A user who has Leiden gets different clusters from one who has only Louvain. A user who sets their own `PYTHONHASHSEED` keeps it.

**Same bytes.** It depends on the file:

- `graph.json` is sorted and tested for a stable order. It contains the commit and Graphify's version, so it changes with them.
- `graph.html` has no date. A test renders the same small graph twice and compares the pages (`tests/test_html_theme.py:87`).
- `GRAPH_REPORT.md` has today's date in its title (`report.py:160`), so it changes every day.

gdarch wouldn't have the hashing problem if it used sorted collections, as the map already requires.

**A fixed seed isn't stability.** It gives the same clusters for the same graph, but a small change in the graph can move many files. I measured it on teklondike's 224 files. The score compares two groupings: 1 means identical, and 0 means no better than chance.

| Measure | Leiden | Louvain |
|---|---|---|
| Number of clusters over 20 seeds | 6 to 9 | 5 to 8 |
| Average score between two seeds | 0.67 | 0.64 |
| Average score after removing one file, same seed | 0.70 | 0.67 |
| Files whose removal brings the score below 0.8 | 188 of 224 | 212 of 224 |
| Score against teklondike's folders | 0.35 | 0.35 |

A reader who opens the report before and after a small refactor would see different clusters, mostly for reasons unrelated to the refactor. This confirms the limit noted in the comments of [The report fact list](https://github.com/TeKrop/gdarch/issues/33).

**Without LLM labels.** Graphify has a fallback: it names a community after its node with the most edges (`cluster.py:494`). I tried that and the main folder on the 7 clusters that Leiden finds with seed 42:

| Files | Folders | Main folder | Its share | File with the most dependencies |
|---|---|---|---|---|
| 54 | 9 | `app/menu` | 55% | `menu.gd` |
| 47 | 5 | `app/magik` | 80% | `spell.gd` |
| 43 | 8 | `app/game` | 55% | `game.gd` |
| 31 | 14 | `app/leaderboard` | 25% | `deal_layout.gd` |
| 21 | 6 | `app/referee` | 33% | `match_room.gd` |
| 19 | 8 | `app/versus` | 36% | `versus.gd` |
| 9 | 4 | `app/solver` | 33% | `solver_move.gd` |

The folder label works for the first three, where it mostly repeats what the folders already say. For the other four, over 60% of the files come from elsewhere. Naming a cluster after its central file is more honest, because it doesn't claim to describe the whole cluster.

Clusters could still answer one question: which files depend more on another folder than on their own? A direct count answers it without clusters. For each file, compare its dependencies inside its folder group with those to each other group. That count is stable and easy to explain, and gdarch can derive it. This is my suggestion and doesn't come from Graphify.

## `graph.json`

It is NetworkX's node-link format: `directed`, `multigraph`, `graph`, `nodes`, `links`, then `hyperedges` and `built_at_commit`. A node has `id`, `label`, `file_type`, `source_file`, `source_location` and `community`. A link has `source`, `target`, `relation`, `confidence`, `confidence_score` and `weight`.

**`schema_version`.** It arrived in 0.9.78, on 2026-10-06, with the value 1. It is still 1 in 0.9.133. The code says to increase it when the structure "changes incompatibly for consumers" (`export.py:201`). The docs also say that ["fields vary by extractor and release"](https://docs.graphify.com/concepts/outputs.md), and no schema file lists them. So the number tells a consumer little. gdarch's SPEC 10.3 is stricter: any change of shape increases the version, and a schema describes the document.

**Worth copying:** little.

- The file says `"directed": false` while the order of `source` and `target` gives the direction. Their `ARCHITECTURE.md` warns that a plain load loses it. That is a mistake to avoid.
- The canvas page stores each file path once and refers to it by number. This makes the embedded data smaller, and the report can do the same in plain JSON.
- The canvas page packs its data as binary in base64. That suits 20,000 nodes. At gdarch's sizes, readable JSON is easier to test with snapshots.

## Viewer

| | Graphify's default page | gdarch's choice in #32 |
|---|---|---|
| Library | [vis-network](https://github.com/visjs/vis-network) 9.1.6, from March 2023 | Cytoscape.js 3.35.0 with cytoscape-dagre 4.1.0 |
| Size if inlined | 686 KiB, 162 KiB gzipped | 477 KiB, 150 KiB gzipped |
| License | Apache-2.0 or MIT | MIT |
| Works from `file://` with no network | No | Yes |
| Boxes inside boxes | No | Yes |

The page has `<script src="https://unpkg.com/vis-network@9.1.6/...">` with an integrity hash (`html.py:931`). With no network, the script doesn't load and no graph appears. Two open issues ask for an offline option, [#175](https://github.com/Graphify-Labs/graphify/issues/175) since April and [#2527](https://github.com/Graphify-Labs/graphify/issues/2527) since August. The second notes that the tree and call-flow pages load D3 and Mermaid from the network too. Only the canvas page is self-contained.

npm's latest vis-network is 10.3.14, so the pinned version is a major version behind.

**Effect on #32's choice:** none. vis-network is larger and can't draw folder groups as boxes. The canvas page shows that a viewer can do without a library, but the file that produces it is 1,341 lines long, and it has no layered layout.

**Interaction worth trying in #34:**

- Search by name, with a list of matches that moves the view to the chosen file.
- A side panel with the file's facts and a clickable neighbor list.
- A checkbox per group to hide it, with "select all".
- A theme switch with light, dark and system. Graphify starts dark, and the report should start with the system's setting.

**Accessibility.** The graph is a canvas, and neither page has a table view of it. The map already asks for one per graph.

## Measurements

I took teklondike's dependencies from its own `tools/codemap/` extractor, run on the working copy of 2026-12-26, which had uncommitted changes. I kept the `uses`, `connect`, `parent` and `adapter` edges and merged them per file: 224 files, 1,066 file pairs and 25 folders. codemap reads only `app/`, and its edges aren't exactly gdarch's, so the numbers will move a little on gdarch's own graph.

Clusters came from networkx 3.7 for Louvain and graspologic-native 1.3.1 for Leiden, with the same settings as Graphify's code but without its splitting step. The score is the adjusted Rand index. Betweenness came from networkx. Folders are the first two parts of a path, such as `app/game`.

## Not checked

- I didn't run Graphify. What this file says about its determinism comes from its source, tests and changelog.
- I didn't open its pages in a browser. The description of the viewer comes from the code.
- I didn't time anything, so I have no figure for how fast either viewer is.
- I read the abstracts of the Leiden and Louvain papers, and only the bibliographic record of Freeman's.
- The hosted product's viewer isn't in the repository. Its behavior comes from its docs.
