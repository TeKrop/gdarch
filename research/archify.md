# Archify as a source for the report's diagrams

Research for [Archify as a source for the report's diagrams](https://github.com/TeKrop/gdarch/issues/309), done on 2026-12-26, for the map [Chart the way to a gdarch report spec](https://github.com/TeKrop/gdarch/issues/30).

Read at Archify commit [`61a8366`](https://github.com/tt-a1i/archify/tree/61a8366a3cb50b2c6c69a0b9570adce324bcce15) (2026-12-26, just after v3.4.0). File paths below are in that commit. Sizes come from `wc -c` and `gzip -9` on its files. KiB is 1024 bytes.

I ran none of Archify's code. "Read" below means read in the source, and the last section lists what that leaves open.

## Answer

**Borrow from Archify. Don't use it.** Keep Cytoscape.js with cytoscape-dagre from [Embeddable graph libraries for an offline HTML report](https://github.com/TeKrop/gdarch/issues/32).

Three facts rule out direct use:

1. The layout runs in Node, before the HTML exists. The page receives a finished SVG, so gdarch can't write JSON and let the page draw it.
2. The diagrams are made for about a dozen boxes. The largest `*.architecture.json` file in the repository has 15. A Godot project has hundreds of files.
3. One diagram page is 1,188 KiB, against 477 KiB for Cytoscape.js with dagre, and it carries video export, an editor and brand icons that the report has no use for.

Four ideas are worth taking, all written from scratch on gdarch's own data:

1. **The Atlas ring** as a file-level overview: files on a circle grouped by folder group, dependencies as curves bundled through the groups. It needs no layout engine and no library.
2. **Reach**: from one file, light up everything it reaches upstream or downstream, with the counts.
3. **A link to a view** in the URL fragment, such as `#focus=<path>&reach=downstream`.
4. **A side panel that drives the picture**: choosing a violation draws that violation over the graph.

## Can gdarch use it directly?

### License and notices

The code is Apache-2.0, with MIT for what came before commit `82c7e0f` (`NOTICE`). Both are on gdarch's allow list in `deny.toml`. The Code Analysis module, which holds the Atlas, has its own MIT license (`archify/modules/code-analysis/LICENSE`, copyright theshyfan).

A report that embedded Archify's viewer would have to carry the Apache-2.0 text, `NOTICE`, the old MIT text and the third-party notices. Archify's own pages do this with a 22 KB JSON block, `archify-software-notices` (`archify/renderers/shared/software-notices.mjs`). The third-party part covers two embedded fonts under OFL-1.1 and brand icons with mixed licenses. The Vue icon is CC-BY-NC-SA-4.0, which is non-commercial, so gdarch would have to strip the icons.

Borrowing an idea and writing the code from scratch needs no notice. Copying `atlas.js` or part of it would.

### Where the renderer runs

In Node. Each `archify/renderers/<type>/render-<type>.mjs` validates the JSON, places the boxes, routes the arrows and writes an SVG into an HTML template. `archify/package.json` requires Node 18 or later. The scripts in the page (`viewer/*.js`) read the finished SVG's `data-node-id` and `data-edge-from` attributes. They have no layout code.

It can be made to run in a browser. Archify's Mermaid editor does it for three types, workflow, sequence and lifecycle, by replacing the Node modules with stubs (`website/src/lib/archify-browser-engine.mjs` and `archify-shims/`). Architecture, class and tree, the three types gdarch would want, aren't in it. No package publishes that bundle, so gdarch would have to build and maintain it with a JavaScript toolchain.

The Atlas is different. `archify/modules/code-analysis/overlay/client/atlas.js` draws in the browser, on a canvas, from a JSON block of files, modules, edges, functions and findings. It is the only part that matches the shape of gdarch's data. It is also tied to its host page: it reads a second JSON block, a translation function, the pull request view and the source viewer from `window`.

### Size

| Piece | Raw | Gzip |
|---|---|---|
| Cytoscape.js + cytoscape-dagre (#32) | 477 KiB | 150 KiB |
| One Archify page (`docs/gallery/artifacts/web-app.architecture.html`) | 1,188 KiB | 309 KiB |
| of which its main script | 639 KiB | not measured |
| of which its main styles | 302 KiB | not measured |
| of which its fonts block | 127 KiB | not measured |
| of which the diagram itself | 33 KiB | not measured |
| `atlas.js` + `atlas.css` | 134 KiB | 35 KiB |
| `atlas3d.js` + three.js r128 | 645 KiB | 162 KiB |

### Offline

The generated pages make no request. I searched two committed pages (`web-app.architecture.html` and `docs/cases/mco-runtime.architecture.html`) for `fetch(`, `XMLHttpRequest`, `sendBeacon`, `WebSocket`, `EventSource`, `import(` and `<link`, and found none. Fonts are inlined. The URLs in them are licenses, SVG namespaces, source links and a feedback footer.

The network check and the update notice are two separate things:

- **The network check runs on the machine that generates the page.** The CLI may fetch a release manifest. `ARCHIFY_UPDATE_CHECK_DISABLED=1` turns it off (`archify/scripts/check-update.mjs:58`).
- **The update notice does reach the HTML.** When the CLI knows of a newer version, `deliver` injects a dismissible notice into the page (`archify/bin/cli/delivery-command.mjs:607-628`). The notice makes no request. `--no-update-notice` or `ARCHIFY_UPDATE_NOTICE_DISABLED=1` turns it off. `meta.feedback_links: false` removes the footer.

### Determinism

The renderers are meant to be deterministic, and Archify tests it. `test/golden.mjs` compares fresh renders to committed HTML, and `test/replay-corpus.test.mjs:346` checks that an architecture page replays byte for byte. I found no `Math.random` or clock value written into a page by the renderers.

`deliver` is the exception. The update notice depends on a cached release check, so the same input can give different bytes on two days unless it is turned off.

### Scale

The layout accepts large inputs. One test renders 12,000 unconnected components (`test/spread-regression.test.mjs:66`) and another places a 5,000-node cycle (`test/architecture-automatic-placement.test.mjs:87`). They check that nothing crashes, not that the picture is readable.

The quality work stops far below that. The steps that improve placement and routes switch off past 12 to 40 components and 18 to 64 connections, depending on the step (`architecture-placement.mjs:263`, `architecture-repairs.mjs:14-15`). The browser editor refuses more than 200 nodes or 500 edges (`website/src/lib/mermaid-to-archify.mjs:13-14`).

The architecture type has boxes around components, called `boundaries`. They list their members and can nest, so folder groups would fit. The reader can't fold or unfold them, because the SVG is fixed.

### Schema stability and pace

Eight of the ten diagram types are still at `schema_version` 1. `archify/schemas/README.md` promises that valid files stay valid "throughout the 2.x release line", and Archify is now at 3.4. Lifecycle shows the risk: 3.0.0 (2026-09-28) said version 1 inputs "remain supported", and the README now says Lifecycle "accepts only version 3".

GitHub lists 28 releases of the main package between 2026-04-15 and 2026-12-18, seven of them since 2026-11-22. The packaged skill grew from 13 KB to 6.7 MB. It isn't published as a library, so vendoring means copying source files and reviewing each diff by hand.

## What to borrow

### What gdarch's model holds now

[What architecture reports show](https://github.com/TeKrop/gdarch/issues/31) listed facts that needed new extraction. The code has moved since, in ways that matter here:

- **File tangles are always computed.** `Project.tangles` is filled whichever rules run (`src/model/analysis.rs`). Folder tangles still come from inside the `folder-cycle` rule, which now finds tangles of any size, not only pairs.
- **Signal chains have a base.** `SignalFlow.relay` names the signal a handler re-emits, so the report can follow a chain hop by hop.
- **Scene nodes are held** in `Project.scenes`.
- `@abstract` and function complexity are still not extracted.

### Interactions

| Idea | In Archify | Needs from the model | Verdict |
|---|---|---|---|
| Reach, upstream or downstream | Breadth-first search in the page (`viewer/focus.js:88`) | Held: `dependencies` | Take it. It answers "what breaks if I change this file?" |
| Link to a view | `#focus=`, `&reach=`, `#route=a~b`, `#lens=` (`viewer/focus.js:2043`) | Held: project paths are stable IDs | Take `focus` and `reach` |
| Details panel on click | "Semantic Passport": kind, incoming, outgoing, reach counts | Held | Take it, and add autoload use, signals and violations |
| Finder | Search over labels and IDs | Held | Take it. Every surveyed tool has one |
| Route between two nodes | `viewer/route-probe.js` | Held. `shortest_cycle` already does the related search | Maybe later. It answers "why does A depend on B?" |
| Lens on kinds | `viewer/semantic-lens.js` | Held: mechanism and confidence | Take it as plain filters |
| Unresolved count next to the graph | Atlas side panel | Held: `unresolved` | Take it. A missing curve doesn't prove there is no dependency |
| Export to image, video, slides, Excalidraw; editing; 8 presets | `viewer/export.js`, `direct-edit.js` | None | Skip |

Archify's own rule on wording is good: call it reach, not "impact" or "blast radius", because the graph is static.

### Diagram types

| Type | Fits which fact | Verdict |
|---|---|---|
| Architecture | Folder groups and layers | Cytoscape.js with dagre covers it, with folding |
| Tree | `extends` tree, scene inheritance | Fits. dagre draws it |
| Class | Ports and adapters, public members | Weak. One script's members fit a table better |
| Data flow | Signal flows from emitter to handler | Fits as a filter on the same graph, drawn from declarer to handler |
| Sequence, workflow, lifecycle | Order in time, which static analysis doesn't know | Skip |
| ERD, timeline, waterfall | Nothing gdarch extracts | Skip |

### The Atlas ring

Folder groups are arcs, files are ticks inside them, and each dependency is a cubic curve pulled toward the middle of both groups' arcs. Strong coupling between two groups shows as a thick strand. The geometry is short: angles come from sorted order (`atlas.js:230`), and one function gives the four points of a curve (`atlas.js:307`).

Why it suits gdarch:

- **It shows every file at once.** #32 found that no file-level node-link layout stays readable at a few thousand dependencies. The ring avoids layout: the position of a file depends only on sort order.
- **It is deterministic** with no seed, and folder groups are always separate.
- **It costs a few KiB** of our own script, not a library.

What it does badly:

- It doesn't show which way a dependency points. Archify colors a curve by its importing module.
- It doesn't show layers or order, which dagre does.
- One hue per module can't be told apart past about eight. gdarch should draw curves in one neutral color and spend color on the selection and on violations.
- File names only appear on hover, and a canvas is invisible to screen readers, so it needs the table view the map already asks for.
- Archify's ring "reads best on dark colours" and switches the page to dark (`atlas.js:1196`). gdarch's page follows the system theme, so the prototype has to check light.

Archify's outer spikes are function complexity, which gdarch doesn't measure. The outer ring could show violations per file instead.

So the ring completes the folder graph and doesn't replace it. The folder graph answers "what depends on what, in which direction". The ring answers "where is the coupling".

### Atlas 3D

Skip it. It adds 645 KiB, and by its own panel it leaves 219 of 387 dependencies undrawn. Its one useful idea is height as dependency level, and dagre's ranks already show that in two dimensions.

### The findings panel

Take the behavior. The panel lists findings by rule, and choosing one draws it over the graph: a cycle's path, a boundary's crossing imports, one file's dependencies. gdarch has what this needs, since a violation carries `related` locations and a tangle its members and inner dependencies. This answers the open question in [A rough report page on teklondike data](https://github.com/TeKrop/gdarch/issues/34) of how a violation leads to its place in a diagram.

Its overview also shows a short "Look at these first" list. That suits the reader who wants to choose the next refactor. Which facts rank it is for [The report fact list](https://github.com/TeKrop/gdarch/issues/33).

### Story mode and Architecture Delta

Neither fits. A story is text that an agent or a person writes scene by scene (`archify/references/story-authoring.md`), and gdarch uses no LLM. A delta compares two snapshots, which the map puts out of scope. Using project paths as IDs in the report's data keeps a comparison possible later at no cost now.

## What this changes

- **The library choice in #32:** nothing. Cytoscape.js with cytoscape-dagre stays, for the folder graph, layers and one file's neighbors.
- **The prototype in #34:** build four more things. The ring as a second overview next to the folder graph, so the two can be compared on teklondike's 450 files. Reach from a selected file. The `#focus=` link. A violation list that draws the chosen violation.

If the ring doesn't help on teklondike, drop it. The other three don't depend on it.

## Not checked

- I ran none of Archify's code. Determinism and scale come from its source and tests, not from my own runs, and I have no render time for a few hundred files.
- I didn't open the online gallery in a browser. I read the committed HTML pages as text and looked at four committed screenshots: the Atlas, Atlas 3D, reach and delta.
- Whether `history.replaceState` with a fragment works from `file://` in each browser. Archify wraps it in a `try`. The prototype should test it.
- How the ring looks at 450 files. Archify's screenshot shows 138 files and 387 dependencies.
- Hierarchical edge bundling, the technique the ring resembles, has a published source (Holten, IEEE TVCG, 2006). I cite it from memory and didn't read it.
- This is a reading of the licenses, not legal advice.

## Sources

- Archify at `61a8366`: <https://github.com/tt-a1i/archify/tree/61a8366a3cb50b2c6c69a0b9570adce324bcce15>. `README_EN.md`, `NOTICE`, `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`, `archify/schemas/`, `archify/renderers/`, `viewer/`, `archify/modules/code-analysis/` and `test/`.
- Archify releases, from the GitHub API on 2026-12-26: <https://github.com/tt-a1i/archify/releases>
- gdarch at `1dfddd2`: `SPEC.md` sections 4 and 10.3, `src/model/analysis.rs`, `src/rules/folder_cycle.rs`, `docs/research/graph-libraries.md`, `docs/research/architecture-reports.md`.
