# What GitHub Next's Projections offers the gdarch report

Research for [issue #344](https://github.com/TeKrop/gdarch/issues/344), done on 2026-12-26, for the map [Chart the way to a gdarch report spec](https://github.com/TeKrop/gdarch/issues/30). It feeds [The report fact list](https://github.com/TeKrop/gdarch/issues/33) and [A rough report page on teklondike data](https://github.com/TeKrop/gdarch/issues/34). It doesn't pick the fact list.

Projections was read at commit [`a95d467`](https://github.com/githubnext/projections/tree/a95d4670d3b8a0cc0df4b2745beb88089a9f30d3), four days after v0.12.0. File and line references point at that commit. Bundle sizes come from the v0.12.0 release files. The code is MIT.

## Answer

Borrow ideas and no code. Projections doesn't change the choice of Cytoscape.js with cytoscape-dagre.

- It draws with its own SVG code and ELK. The graph renderer alone is 2,705 KiB, against 477 KiB for gdarch's choice.
- `projections show --html` writes one page that opens from `file://` with no network, about 4 MB. The page is built to give the same bytes for the same document.
- Its general graph has no folders. Its `architecture` view does fold groups, and it starts folding above 60 cards. That number supports the map's plan to start at folder groups.
- Its viewer shows rule violations on the graph. This is the part closest to what the report needs.

### Borrow

| Idea | Why | For |
|---|---|---|
| Each violation carries the IDs of the files and dependencies it names | The page can then mark them, and list the violations that belong to no single file, such as a tangle, on their own | #34 and the spec |
| A violation count that filters the graph to the items that break a rule, with baselined violations muted | One control links the list and the picture | #34 |
| Fold a folder group into one card with its file count, and join its arrows into one per pair of cards | It keeps the drill-down in one picture. The reader opens a group in place | #34 |
| A folding threshold near 60 cards | Its authors chose it from layout time. The map has no number yet | #34 |
| A file goes in a box only when a single box claims it. Otherwise it stays outside | It is a simple answer to "which box does a file go in" when layers cut across folders | The spec |
| `+3 dependents` on a card whose arrows aren't all drawn | The reader knows when the picture leaves something out | #34 |
| Text never opens smaller than 8 px. The page scrolls instead | A graph shrunk to fit the window can't be read | #34 |
| A content security policy in the page that allows no connection, with a nonce made from a hash of the content | The browser enforces "no network", and the bytes stay the same on each run | The spec |
| Entry points of a file, and the shortest path from one | New to #31's list, and gdarch can derive both | #33 |

### Ignore

| Part | Why |
|---|---|
| The renderer kit and ELK | Size, and the kit is a private package tied to React and to comparisons |
| The page made by `--html` | About 4 MB, and its docs say it isn't a template |
| The extraction JSON as a format | gdarch would need an adapter, and the data is generic where gdarch's is typed |
| The comparator, the animated, swipe and diff views | They compare two snapshots, which the map rules out |
| Generated values | They exist for text written by an LLM |
| Rules in CEL | gdarch's rules are typed. A general expression language is a different product |
| Package versions, registries and hashes | A Godot project has no lockfile |
| Gzipped data inside the page | It makes the page hard to inspect, and compressed bytes can change with the compressor's version |

## Extractor model

An extraction is one JSON object (`docs/contracts/extractions.md`):

```json
{
  "protocolVersion": 0,
  "schema": "graph/v0",
  "entities": [
    {"id": "file:src%2Fapi.ts", "kind": "file", "label": "src/api.ts", "data": {}}
  ],
  "relationships": [
    {"id": "…", "kind": "references", "from": "file:…", "to": "file:…", "data": {"references": 4}}
  ]
}
```

| Question | Projections | gdarch's JSON (SPEC 10.3) |
|---|---|---|
| What it holds | The whole graph | Violations and unresolved references. It has no dependency graph |
| Nodes | `entities`, with an ID, a kind and a label | Paths, inside violations |
| Edges | `relationships`, with an ID of their own | `related` entries of a violation, with `target` and `mechanism` |
| Groups | No field. A group is an entity with `contains` relationships | None |
| Version | `protocolVersion` for the envelope, plus a name and version per domain (`graph/v0`) | One `schema_version`, now 2 |
| Unknown fields | Rejected | Rejected by the JSON Schema |
| Source position | In `evidence`, apart from `data` | `line` and `column` on each record |
| Certainty | `authoritative`, `derived` or `inferred` | Certain or inferred in the model, not written to the JSON |
| Order | Sorted by ID, then RFC 8785 canonical JSON | Violations sorted by a total key |

Two points are worth copying into the report's embedded data:

1. **An ID on each dependency**, so a violation can point at an edge and not only at a file.
2. **Position kept apart from facts.** Several occurrences can then share one edge.

The rest isn't worth copying. The report's data is read only by the page it sits in, so it needs no protocol version unless gdarch decides to publish it.

## Renderer

| Question | Answer |
|---|---|
| Graph library | None. `packages/renderers/kit` draws SVG with React and its own edge routing |
| Layout | ELK's layered algorithm through elkjs 0.12.1 (`packages/renderers/kit/src/layout/placement.ts:45`) |
| Licenses | Projections is MIT. elkjs is `EPL-2.0 OR GPL-3.0-or-later` |
| Opens from `file://` | Yes, by its docs (`docs/runner/html-pages.md`) and a browser test (`packages/cli/browser/html-export.spec.ts:67`) that fails if the page fetches anything |

| File | Raw | Gzip |
|---|---|---|
| Graph renderer, one HTML file | 2,705 KiB | 876 KiB |
| of which the ELK worker | 1,594 KiB | 461 KiB |
| File-packing renderer, one HTML file | 723 KiB | 276 KiB |
| Whole page from `--html` | about 4 MB, by its docs | not measured |
| Cytoscape.js with cytoscape-dagre, from #32 | 477 KiB | 150 KiB |

The whole page also holds the viewer and a WebAssembly engine.

**What this changes in #32.** Nothing in the choice. It adds two facts about ELK, which is #32's fallback:

- ELK works in a real offline page with boxes inside boxes and a fixed seed, so the fallback is sound.
- ELK's output wasn't enough on its own. The kit adds a column grid, edge routing and extra layout passes. A comment in the code gives 0.8 s in Node for one layout of 70 components and 180 relationships (`packages/renderers/graph/src/constants.ts:8`). If #34 finds dagre too weak, switching to ELK won't give this quality for free.

## Large graphs and grouping

"The dependency projection" is three things in Projections, and each one scales in its own way.

| View | Nodes | Groups | On a large graph |
|---|---|---|---|
| `dependencies` | Packages from a lockfile | None. It folds by reachability | Shows roots and direct dependencies. The rest folds into cards such as "12 more packages", one level per click |
| `graph`, used for file references | Files | None | Draws at most 500 files, the most connected first, and says what it left out |
| `architecture` | Components inside modules | Boxes, from `contains` relationships | Above 60 components, each module folds into one card with its count |

How `architecture` folds (`packages/renderers/graph/src/architecture/collapse.ts:65`):

- A folded module is one card, such as `extractors`, `Module · 31 components`. The arrows into and out of it become one arrow per pair of cards.
- A click opens it in place. "Every component" opens them all.
- Nested modules fold into the outermost one that can fold.
- A module that holds the selected item stays open. Selecting a hidden file in the table opens its module.
- A component that two modules claim stays outside both (line 87).

The 500 limit also holds here (`packages/renderers/kit/src/constants/react.ts:159`).

**Compared with the map's plan.** The plan starts at folder groups or layers and drills down. The `architecture` view confirms it, because it reaches the same first view as soon as the graph passes 60 cards. teklondike has about 450 files, so it would fold. Two details add to the plan. The group opens in place, so the reader keeps the context. Selecting a file from a list opens its group.

Leaving out files past a limit suits gdarch less. The most connected files stay, and the ones the reader is looking for may be gone.

**File packing.** This view draws each file as a circle inside its folder's circle, up to 6,000 circles (`packages/renderers/file-packing/src/constants.ts:88`). It uses d3-hierarchy and shows no dependencies. It is a third candidate for the overview, next to the Archify ring and Graphify's packed squares. Squares need no library, so circles add little. Its **Size by** lines option is the useful part: gdarch could size each file by lines of code.

## Facts

"Tool only" means that no published source defines the fact, as in [What architecture reports show](https://github.com/TeKrop/gdarch/issues/31). The first group comes from the `dependencies` view, the second from the file reference extractor, the third from the `architecture` view and the repository map.

| Fact | Source and strength | gdarch model | In #31's list |
|---|---|---|---|
| Direct or transitive | Tool only | Derivable | Partly, as focus and reach |
| Shortest path from a root to a package | Tool only | Derivable, from `Project.reach` | No |
| Number of dependents and dependencies of the selected item | Martin, loose per file | Derivable | Yes, as fan-in and fan-out |
| Packages that a package pulls in, counted | Tool only | Derivable | No. Close to "sub-part" in the notes on #33 |
| Dependency kind: normal, dev, peer, optional | Tool only | Held, as the mechanism | Yes |
| Declared range and resolved version | Tool only | No equivalent | No |
| Registry, source and integrity hash | Tool only | No equivalent | No |
| Declarations with no resolved version | Tool only | Held, as unresolved references | Yes |
| References between two files, counted | Tool only | Held. Every occurrence is kept | Partly. #31 weighs an edge in file pairs |
| Names used between two files, first 50 | Tool only | New extraction for members. Class names are held | No |
| **Runs in**: the nearest entry point that reaches a component, and how many more do | Tool only | Derivable, from `Project.reach` | No |
| **Reaches**: outside systems within 5 calls | Tool only | Derivable for `addons/` files only | Partly, as external file use |
| **Flags**: the feature flags that gate a component | Tool only | New extraction, and Godot has no standard for it | No |
| File size in bytes | Tool only | New extraction | No |
| Lines per file | Tool only | Held for scripts, as lines of code | No. #31 has only complexity |

No fact in the table has a published source, except the dependent counts.

**Two new candidates for #33:**

1. **Entry points of a file.** Which of the main scene and the autoloads load this file, directly or not. `unused-file` already walks from those roots, so the data is there. It tells a newcomer when a file comes into play.
2. **Shortest path from an entry point.** One chain that explains why a file is loaded, such as `main.tscn`, `game.gd`, `hud.tscn`.

Both miss what `load()` reaches through a computed path, as `unused-file` does. `Project.reach.roots` also holds external files and every path that `project.godot` or an `.import` file writes. The report should start only from the main scene and the autoloads.

**A correction for the map.** A comment on the map says gdarch doesn't keep file length, which the Henry and Kafura hotspot ranking needs. It now does for scripts: `overloaded-script` reads `Comments::code_lines`. Scenes still have no length.

## Determinism

| Part | Deterministic? |
|---|---|
| Built-in dependency extractors | Yes by design. They read files and sort. `projections check` runs an extractor twice and names the fields that differ |
| Extractors that run a toolchain or measure something | Only as far as the tool is. They declare `environmental` or `observed` |
| Comparators | Yes. They run in a sandbox with no clock, no randomness and no files |
| Graph layout | Yes. ELK's seed is fixed to 1 (`placement.ts:61`) and items are sorted by ID |
| The `--html` page | Meant to be. The nonce is a hash of the content, "so the same document exports the same file" (`packages/cli/src/html_export.rs:368`) |

**What can be generative.** Only a field inside an item's `data`, written by an extractor that calls a model. IDs, kinds, labels and links can't be. The extractor must declare the field as generated and store the hashes of what the model read. No built-in extractor I searched does this. The one example is `examples/extractors/class-summaries`, which uses a fake model. This part is out for gdarch.

**Same input, same bytes?** For the extraction, yes with a built-in that only reads files. For the page, the code aims at it, but the page includes the saved document. I found no test that compares two exports.

**For gdarch.** The page's `<script>` data has every `<` escaped as `\u003c` (`html_export.rs:237`), which confirms the rule the map already has. The nonce made from a hash solves a problem the map hasn't listed: a random nonce would break byte-identical output.

## Rules

`check` and `enforce` read `rules.yaml` and judge one extraction, never a change. There are six rule bodies (`docs/contracts/structural-rules.md`).

| Projections | Meaning | gdarch |
|---|---|---|
| `never`, `reach: direct` | No dependency from A to B | `forbidden-use`, `protected-use`, `port-only-use` |
| `never`, `reach: transitive` | No path from A to B, with the shortest one as proof | None. These rules check direct dependencies only |
| `only`, with a table | Each part may use only what its row lists | `layer-dependency`, which orders layers instead of listing pairs |
| `no-cycles` | No cycle among the selected links | `dependency-cycle`, `folder-cycle`, `class-ref-cycle` |
| `values` | A list field holds only, or none of, some values | `allowed-autoloads`, for one case |
| `must` | A CEL expression holds for each item | None |
| `same-value` | The selected items agree on a field | None |
| None | Code a file must not contain | `[[forbid]]` |
| None | A companion file must exist | `[[require]]` |

- **Known violations.** Projections lists exceptions under each rule, each with a reason. gdarch uses a baseline file. In both, an entry that matches nothing fails the run.
- **Rules that match nothing.** Projections reports the globs that matched no item. gdarch makes a `paths` entry that matches nothing a config error.
- **Tests.** Projections has a test format for rules. gdarch has none for project rules. That is outside this map.

**Can a report show a rule next to the part of the graph it covers?** Yes. Projections does it in its viewer for a violation, not for the rule's whole scope (`docs/guides/structural-verification.md`, "See it in the viewer"):

- Each violation carries `evidence`, the IDs of the entities and relationships it names (`packages/host/core/src/verification.ts:29`).
- A marker sits on each of those items. It is muted when an exception accepts the violation.
- The summary bar counts the violations and filters the graph to them.
- Selecting an item lists the rules it breaks.
- Violations that belong to no single item, such as a cycle, get a list of their own.

I found nothing in the `--html` export code that passes rule results to the page, so this looks limited to the live viewer.

gdarch already has the data for this:

| Violation | What the graph marks |
|---|---|
| Has `related` entries with a `target` | The dependency and its two files |
| `dependency-cycle`, `class-ref-cycle` | Every member file and the dependencies between them |
| `folder-cycle` | The folder group cards and the arrows between them |
| Has only a file and a line | The file |

A report could also show a rule's scope, which Projections doesn't draw. Layers, `[[forbid]]` paths and `forbidden-use` entries all name files, so selecting a rule could highlight the files it covers. That is new design work for #34, not something to borrow.

## Parts left out

- **VS Code extension.** It lists rule violations in the Problems panel. The planned Godot editor plugin could do the same.
- **GitHub Action.** It stores the extraction as a CI artifact. A CI recipe for `gdarch report` could store the page the same way.
- **MCP server.** It caps each answer at 24 KB of names and counts. The report has no use for it.
- **Pull request review.** It compares two snapshots, which the map rules out.

## Not checked

- I ran none of Projections' code. Its behavior comes from its source, tests, docs and two committed images.
- I didn't build an `--html` page, so its 4 MB and its identical bytes rest on the docs and the code.
- Sizes come from v0.12.0, and the source from a commit four days later.
- I didn't check that Cytoscape.js runs under a strict content security policy.
- The 60 card threshold is for wide cards with text. Cytoscape's boxes may allow more.
