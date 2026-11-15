# Embeddable graph libraries for an offline HTML report

Research for [#32](https://github.com/TeKrop/gdarch/issues/32), checked on 2026-11-15. Map: [#30](https://github.com/TeKrop/gdarch/issues/30).

This builds on teklondike's research (`docs/research/graph-library.md` on its `research/graph-library` branch, 2026-11-12) and its codemap viewer (`tools/codemap/`). That research picked Cytoscape.js with fcose for a 220-box map. This file keeps Cytoscape.js and changes the layout, because gdarch has two constraints codemap didn't have: the page is one file, and the same data must look the same on every open.

## Answer in short

- Draw with **Cytoscape.js 3.35.0** and lay out with **cytoscape-dagre 4.1.0**, which bundles dagre. Both are MIT. Together they are 477 KiB minified (150 KiB gzipped).
- dagre has no `Math.random` call at all, so the layout is the same on every open with no seed to manage. cytoscape-dagre passes Cytoscape's compound parents to dagre (`g.setParent`), so folder groups and layers can be boxes.
- dagre is a layered layout. Dependencies point one way, so the picture reads top to bottom, and that is the question an architecture report asks.
- Don't use fcose by default. It has no seed option, codemap had to patch its overlapping folder groups with random restarts, and it has had no release since 2023-01.
- Keep ELK as the fallback if dagre's compound layout looks bad on teklondike. ELK has a real `randomSeed` option and better compound handling, but it adds 1.6 MB to every report and is EPL-2.0 OR GPL-3.0.
- No file-level node-link layout stays readable at a few thousand dependencies. The default view should show folder groups or layers (tens of boxes), with file-level detail for one folder group or one file's neighbors. This matters more than the library choice.
- Carry the files in the binary with `include_str!` from a committed `vendor/` folder, plus a small manifest of versions and hashes, a test that checks them, and a just recipe that updates them. cargo-deny can't see these files.

## What the report needs

From the ticket and the map's Notes:

- One HTML file with no network access, opened from `file://`, a CI artifact or a private repo.
- The HTML bytes are deterministic. The page may lay out in the browser, but the same data should look the same on every open.
- Compound nodes for folder groups and layers.
- Several dependency kinds (the mechanisms from [#3](https://github.com/TeKrop/gdarch/issues/3)) and signal flows, each with its own edge style.
- A few hundred project files and a few thousand dependencies.
- Hover, filters, focus on one file's neighbors, and light and dark themes that follow the system.

## Comparison

Sizes are from the published npm tarballs, downloaded on 2026-11-15 and measured with `wc -c` and `gzip -9`. KiB is 1024 bytes. The report inlines the raw file, so the raw size is what the HTML and the binary grow by. The gzip size is what a CI artifact zip roughly costs.

| Stack | Files inlined | Raw | Gzip | License | Seeded layout | Compound nodes |
|---|---|---|---|---|---|---|
| Cytoscape.js + cytoscape-dagre | `cytoscape.min.js`, `cytoscape-dagre.min.js` | 477 KiB | 150 KiB | MIT | Yes, dagre has no randomness | Yes |
| Cytoscape.js + fcose | `cytoscape.min.js`, `cytoscape-fcose.js`, `cose-base.js`, `layout-base.js` | 749 KiB | 203 KiB | MIT | No seed option, needs a `Math.random` patch | Yes |
| Cytoscape.js + ELK | `cytoscape.min.js`, `elk.bundled.js`, `cytoscape-elk.js` | 2,060 KiB | 608 KiB | MIT, EPL-2.0 OR GPL-3.0 | Yes, `org.eclipse.elk.randomSeed` | Yes, with `hierarchyHandling` |
| ELK alone, own renderer | `elk.bundled.js` plus your SVG code | 1,608 KiB + yours | 466 KiB + yours | EPL-2.0 OR GPL-3.0 | Yes | Yes, layout only |
| d3-force, own renderer | `d3-force.min.js`, `d3-selection.min.js`, `d3-zoom.min.js` and their small deps | about 31 KiB + deps + yours | about 11 KiB + deps | ISC | Yes, built-in LCG since v3 | No, write a group force |
| vis-network | `standalone/umd/vis-network.min.js` | 638 KiB | 151 KiB | Apache-2.0 OR MIT | Yes, `layout.randomSeed` | No, only collapsing clusters |
| sigma.js + graphology | `sigma.min.js`, `graphology.umd.min.js`, plus a layout | 457 KiB + layout | 115 KiB + layout | MIT | Depends on the layout | No |
| AntV G6 (found while searching) | `g6.min.js` | 1,351 KiB | 381 KiB | MIT | Not checked | Yes, combos |
| Rust layout, SVG, small JS | your own JS | a few KiB | a few KiB | none | Yes, positions are in the HTML | Only if you write it |

The d3 dependency sizes (d3-drag, d3-dispatch, d3-quadtree, d3-timer, d3-transition, d3-interpolate) were not measured. The full `d3.min.js` is 274 KiB raw and 90 KiB gzipped, which caps it.

### Versions and maintenance

From the npm registry on 2026-11-15. "Releases" counts versions published in the last 12 months.

| Package | Latest | Published | Releases |
|---|---|---|---|
| cytoscape | 3.35.0 | 2026-11-10 | 10 |
| cytoscape-dagre | 4.1.0 | 2026-11-10 | 4 |
| @dagrejs/dagre | 3.1.3 | 2026-10-24 | 9 |
| cytoscape-fcose | 2.2.0 | 2023-01-17 | 0 |
| cose-base | 2.2.0 | 2023-01-17 | 0 |
| layout-base | 2.0.1 | 2021-06-25 | 0 |
| elkjs | 0.12.1 | 2026-10-28 | 4 |
| cytoscape-elk | 2.4.0 | 2026-11-10 | 1 |
| d3-force | 3.0.1 | 2026-11-03 | 1 |
| vis-network | 10.1.5 | 2026-11-08 | 7 |
| sigma | 4.0.6 | 2026-11-10 | 25 |
| graphology | 0.26.0 | 2025-01-26 | 0 |
| graphology-layout-forceatlas2 | 0.10.1 | 2022-10-17 | 0 |
| @antv/g6 | 5.1.1 | 2026-05-08 | 7 |

cytoscape-elk 2.4.0 declares `elkjs ^0.9.3`, which excludes the current elkjs 0.12.1. Its UMD build reads the global `ELK`, so 0.12.1 would load, but nobody has tested that pair.

## Determinism

The HTML bytes are deterministic whatever the library does. The question is whether the browser draws the same picture on every open. Most force layouts start from random positions.

I counted `Math.random` in each published file. That is a static check only. I did not run any of the downloaded code.

| File | `Math.random` calls | Seed option |
|---|---|---|
| `@dagrejs/dagre/dist/dagre.min.js` | 0 | Not needed |
| `cytoscape-dagre.min.js` (bundles dagre) | 0 | Not needed |
| `d3-force.js` | 0 | Built-in LCG, `simulation.randomSource()` to replace it |
| `graphology-layout-forceatlas2/iterate.js` | 0 | Needs seeded start positions |
| `sigma.min.js` | 0 | Draws only |
| `cytoscape.min.js` | 15 | Used by the `random` and `cose` layouts, k-means, ids and haystack edges. A `dagre` or `preset` layout doesn't touch them. |
| `elk.bundled.js` | 3 | `org.eclipse.elk.randomSeed` |
| `vis-network.min.js` (standalone) | 2 | `layout.randomSeed` |
| `cytoscape-fcose.js` | 4, plus 2 in comments | None. `randomize: true` is the default. |
| `cose-base.js` | 3 | None |

fcose needs extra care. `layout-base.js` has its own `RandomSeed` with `seed = 1`, but it is a global counter that keeps going up. A second layout run in the same page starts from a different seed. codemap also depends on randomness on purpose. Its `packFolders` retries fcose "until a new random start clears" an overlap, and it sizes the rows from `cy.width()` and `cy.height()`, so the picture also changes with the window size.

To keep fcose, the page would replace `Math.random` with a seeded generator (mulberry32 is a few lines) for the length of each layout and reset `RandomSeed.seed` before each run. That works in one browser. Whether two browser engines give the same picture is unverified, because `layout-base` uses `Math.sin`, and the JavaScript spec doesn't require `Math.sin` to give the same bits in every engine.

dagre avoids the whole problem. It has no randomness, so the same input order gives the same layout. gdarch must still sort nodes and edges before writing them, because dagre's result depends on input order. cytoscape-dagre has a `sort` option for this too.

Node sizes are the other input. codemap sizes each box from its label (`width: "label"`), so a machine with different fonts gives dagre different widths and a shifted layout. gdarch should write a fixed width and height for each node into the data, for example from the label's character count. The same applies to ELK and fcose.

## Compound nodes and edge kinds

- Cytoscape.js gives every node an optional `parent`, nested to any depth. A folder group is a parent node. A layer can be a parent of its folder groups.
- A node has one parent in Cytoscape.js, in dagre and in ELK. A file in two folder groups (globs can overlap) or in a layer that cuts across folders needs a rule for which box wins. teklondike hit the same wall with sub-parts. The other view can show it as a color or a label.
- cytoscape-dagre 4.1.0 builds a `compound: true` graph and calls `g.setParent(node, parent)` for each child (read in `dist/cytoscape-dagre.js`, around line 410). So folder groups reach dagre.
- I could not confirm from source how dagre handles an edge whose end is a compound node. In gdarch's model every dependency is file to file, so this only matters for an aggregated folder-to-folder edge. Draw those in a separate folder-level graph where the folders are plain nodes.
- Edge kinds are Cytoscape selectors, such as `edge[kind = "preload"]`, each with its own color, `line-style` (solid, dashed, dotted) and arrow shape. A filter sets `display: none` on a selector. codemap does exactly this.
- vis-network "clusters" collapse many nodes into one node. They are not boxes that contain nodes. sigma has no compound nodes. d3-force needs a hand-written group force and hand-drawn hulls.

## Scale and readability

The only measured data point is codemap on teklondike: 271 boxes and 1,482 edges. codemap had to leave its `uses` edges, 70 percent of the total, out of the fcose layout because the layout got too slow, and it hides them by default. gdarch targets a few hundred files and a few thousand dependencies, so file-level graphs at full size will be past that point.

No library fixes a few thousand crossing edges. The page should do it by structure:

- The first view shows folder groups or layers as plain nodes, tens of them, with one aggregated edge per pair and a count. That is small for any layout.
- A click on a folder group opens its files as a compound graph, with edges to other folder groups bundled at the border.
- Focus on one file shows the file, its direct dependencies and its direct dependents. In Cytoscape this is `node.closedNeighborhood()`, and the rest gets a dim class. codemap does this already.

I did not measure dagre's speed on a few thousand edges. dagre's ordering step is the slow part on dense graphs. If it is too slow, gdarch can cut the work by laying out only the visible view, which the structure above already does.

## Interaction and themes

| Need | Cytoscape.js | Own SVG (d3 or Rust layout) |
|---|---|---|
| Hover | `mouseover` and `mouseout` events, plus a tooltip `div` you write | Native SVG events and `<title>` |
| Filter by edge kind | Selector plus `style("display", "none")` | CSS class on the `<svg>` root |
| Focus on neighbors | `closedNeighborhood()` and a dim class | Neighbor lists in the embedded data |
| Pan and zoom | Built in | d3-zoom, or a `viewBox` handler you write |
| Light and dark | Canvas ignores CSS. A `matchMedia("(prefers-color-scheme: dark)")` listener reads CSS custom properties with `getComputedStyle` and calls `cy.style()` again. | CSS custom properties and `@media (prefers-color-scheme)`, no JS |
| Accessibility | A canvas is one opaque element. The page needs a table view next to it. | SVG elements can carry `<title>` and roles, but a table view is still needed at this size. |

The theme cost is small but real. Keep every color in CSS custom properties so both the HTML parts and the canvas read the same values.

## Working from `file://`

teklondike found that Chrome blocks `fetch()` of a local JSON file and ES module imports from `file://`. That came from loading separate files. gdarch inlines everything into one file, so most of this goes away. Two points remain:

- Use the UMD or IIFE builds, which set a global such as `cytoscape`. Each inline `<script type="module">` is its own module with no name, so one inline module can't `import` another. UMD files just run in order. All the picks here ship a UMD build. sigma does too, but `graphology-layout-forceatlas2` ships only CommonJS, so it would need a bundler.
- `elk.bundled.js` runs ELK on the main thread. The other ELK build starts a Web Worker from a separate file, and that file does not exist in a one-file report.

None of the minified files contains `</script` or `<!--`, so each can sit inside a `<script>` tag as is (checked with `grep`). gdarch's own embedded data needs the same care. `serde_json` doesn't escape `</`, so write the JSON into `<script type="application/json">` with every `<` written as `<`, and read it with `JSON.parse`. The JSON must also come from sorted collections. Rust's `HashMap` iterates in a different order in each process, so a `HashMap` that reaches the output breaks the byte check. Use `BTreeMap` or sorted `Vec`s.

## Laying out in Rust instead

Computing positions in Rust and writing SVG has real strengths. The positions are part of the deterministic bytes, insta snapshots can test them, the page needs only a few KiB of JS, themes come from CSS, and no third-party JS license enters the report.

The cost is that nothing in Rust does compound layout today:

- `layout-rs` 0.1.3 (MIT, last release 2025-04-24) parses Graphviz dot and does layered layout. Its builder walks into a `subgraph` and adds the nodes, but makes no cluster box (`src/gv/builder.rs`, `visit_graph`). Its SVG backend also iterates a `HashMap` of font styles (`src/backends/svg.rs`, line 114), so its SVG output order may change between runs. I did not run it to confirm.
- `rust-sugiyama` 0.4.0 (MIT, 2025-09-21) computes layered coordinates. It has no compound nodes as far as its description says. I did not read its source.
- `fdg-sim` 0.9.1 (MIT) has had no release since 2022-12. `forceatlas2` 0.8.0 is AGPL-3.0, which gdarch shouldn't pull in.
- `graphviz-rust` calls the Graphviz `dot` program, a C binary the user would need to install.

So a Rust layout means writing a compound layered layout, which is a project on its own for someone new to Rust. A middle path stays open later: Cytoscape.js has a `preset` layout that takes positions from the data. If gdarch ever computes positions in Rust, the page keeps Cytoscape for drawing and drops only the layout plugin.

## Licenses

| Package | License | Notice inside the minified file |
|---|---|---|
| cytoscape | MIT | Yes |
| cytoscape-dagre | MIT | Yes (`/*! ... License: MIT */`) |
| dagre (bundled in cytoscape-dagre) | MIT | Only through the cytoscape-dagre header |
| cytoscape-fcose, cose-base | MIT | No |
| layout-base | MIT | Yes |
| elkjs | EPL-2.0 OR GPL-3.0-or-later | Yes |
| cytoscape-elk | MIT | No |
| sigma, graphology | MIT | No |
| d3 | ISC | Yes |
| vis-network | Apache-2.0 OR MIT | Yes |

MIT asks that the copyright notice travel with every copy. The report is a copy. gdarch should write a short licenses block into each report (a `<details>` at the bottom, or a comment at the top of each `<script>`), built from the vendor manifest, and not rely on the minified headers.

teklondike accepted EPL-2.0 for ELK because "the tool ships no ELK code to players". That reasoning doesn't carry over. gdarch hands the binary and every report it writes to its users. EPL-2.0 lets you ship the code inside an MIT program, but you must keep the notice and tell recipients where to get the ELK source. That is doable, but it is one more thing to get right, and it's a reason to keep ELK as the fallback.

[cargo-deny's license check](https://embarkstudios.github.io/cargo-deny/checks/licenses/index.html) reads each crate's declared license from Cargo metadata. It never sees a JavaScript file in gdarch's own source tree. So the map's open question "license-checked by cargo-deny or something else" has a clear answer: something else. That something is the manifest and test below.

## How the Rust binary carries the library

### Why a vendored file

Cargo can't depend on an npm package, and gdarch shouldn't need Node.js to build. So the JS files have to live in gdarch's own repo. This is called vendoring: you copy a dependency's files into your source tree and commit them.

The other options are worse:

- A `build.rs` script that downloads the files at build time. A build script is Rust code Cargo runs before compiling. Builds must work with no network: docs.rs builds with "Network access blocked" ([docs.rs builds](https://docs.rs/about/builds)), and packagers and CI caches build offline. A download also lets the bytes change under you.
- npm plus a bundler such as esbuild. This adds a second toolchain to every contributor's machine for two files that already ship ready to use.
- Reading the files at run time from next to the binary. Then `gdarch` is no longer one file to install, and a missing file breaks the report.

### What to pick by default

`include_str!("vendor/cytoscape.min.js")` is a macro built into Rust. At compile time it reads the file and puts its text into the binary as a `&'static str`. The path is relative to the source file that calls it. The report writer then copies that string into the HTML between `<script>` and `</script>`. No file is read at run time, and the bytes are exactly the vendored bytes, which keeps the HTML deterministic.

The binary grows by the raw size: about 477 KiB for Cytoscape plus dagre. Compressing the files inside the binary (with `include_bytes!` and a decompressor) would save about 330 KiB, but it adds a dependency and a step for a small gain, so skip it.

When gdarch is published to crates.io, the `vendor/` files must be inside the package. Cargo includes every file under the package root unless `Cargo.toml` excludes it, so this works by default.

A layout that fits [#23](https://github.com/TeKrop/gdarch/issues/23)'s `report` module:

```
src/report/html/
  template.html
  vendor/
    vendor.toml
    cytoscape.min.js
    cytoscape-dagre.min.js
    LICENSE-cytoscape
    LICENSE-cytoscape-dagre
```

### The manifest

`vendor.toml` holds one entry per file:

```toml
[[file]]
name = "cytoscape.min.js"
package = "cytoscape"
version = "3.35.0"
tarball = "https://registry.npmjs.org/cytoscape/-/cytoscape-3.35.0.tgz"
path = "package/dist/cytoscape.min.js"
integrity = "sha512-sMvBIXiGMnhkCaWz2R06FwF/27MNlS+Tqvi17foO9UhnUg3XGZccKjxsvEqQFAQYMSSZmN5SxYzUYlQ0DOJJ3g=="
file_sha256 = "..."
license = "MIT"
license_file = "LICENSE-cytoscape"
```

`integrity` is npm's own hash of the tarball, copied from the registry. `file_sha256` is the hash of the extracted file you commit.

Tarball integrity values on 2026-11-15:

| Package | Version | `dist.integrity` |
|---|---|---|
| cytoscape | 3.35.0 | `sha512-sMvBIXiGMnhkCaWz2R06FwF/27MNlS+Tqvi17foO9UhnUg3XGZccKjxsvEqQFAQYMSSZmN5SxYzUYlQ0DOJJ3g==` |
| cytoscape-dagre | 4.1.0 | `sha512-wZYva0KmkIeCrUIy6u/SJgwEFHtWUuu4UqVOjJ6thtvmiNcjS9hY/4AXiIDx8k/zleVxrYCPb7TGlAyNjZ627Q==` |
| elkjs | 0.12.1 | `sha512-IhMYKHE4S2vtx0QrhBP3lYOIKDeIiJXBrdq9MGYkuB8ZHqhrBnHNfSUndjXFewrX1CPK8chwq+2NA0K0hliYuw==` |
| cytoscape-elk | 2.4.0 | `sha512-r92FRISDqTTgvxYwGDUAjW6Zu2Lfl0nq7tezQQ5FA5tsWy6iL7gfVqvfZiYUsYO3GSb+dSbVImHgWRQxAYWy5Q==` |
| cytoscape-fcose | 2.2.0 | `sha512-ki1/VuRIHFCzxWNrsshHYPs6L7TvLu3DL+TyIGEsRcvVERmxokbf5Gdk7mFxZnTdiGtnA4cfSmjZJMviqSuZrQ==` |
| cose-base | 2.2.0 | `sha512-AzlgcsCbUMymkADOJtQm3wO9S3ltPfYOFD5033keQn9NJzIbtnZj+UdBJe7DYml/8TdbtHJW3j58SOnKhWY/5g==` |
| layout-base | 2.0.1 | `sha512-dp3s92+uNI1hWIpPGH3jK2kxE2lMjdXdr+DH8ynZHpd6PUlH6x6cbuXnoMmiNumznqaNO31xu9e79F0uuZ0JFg==` |

### The test

One `cargo test` reads `vendor.toml` and fails when:

- a file's SHA-256 doesn't match `file_sha256`, so a hand edit can't slip in,
- a file in `vendor/` has no manifest entry, or an entry has no file,
- an entry's `license` is not in an allow list (start with MIT, ISC, Apache-2.0, BSD-3-Clause),
- an entry has no `license_file`.

The same manifest builds the licenses block in the report.

### Updating

A just recipe such as `just vendor cytoscape 3.36.0` downloads the npm tarball, checks it against the registry's `dist.integrity`, extracts the one file named in `path`, copies the package's `LICENSE`, and rewrites the entry. A curl, a hash check and `tar` are enough, with no Node.js. Then `cargo test` runs the size budget and snapshot tests. Updating is a commit you review, never a side effect of a build.

Stale copies are the main risk. teklondike's vendored `cytoscape.min.js` is 373 KB with a 2016-2024 copyright, while the current release is 443 KB. A Renovate or Dependabot rule can't watch `vendor.toml`, so a scheduled CI job that compares each manifest version with the npm registry's `latest` and opens an issue would fill that gap. That is optional.

## Why not the others

- **fcose**: no seed, overlapping folder groups on real data (codemap's own fix needs random retries), no release since 2023-01, and 270 KiB more than dagre. Its spring layout does show clusters better than a layered layout, so it can come back as a second view once a seeded `Math.random` wrapper is tested.
- **ELK**: the best compound layout of the lot and properly seeded, but 1.6 MB on every report, a copyleft license to handle, and an untested elkjs/cytoscape-elk version pair. Keep it as the fallback.
- **d3-force**: tiny and seeded, but no compound nodes, no layered layout, and every piece of interaction is code gdarch has to write and test.
- **vis-network**: seeded and well kept, but no containing boxes for folder groups.
- **sigma.js with graphology**: built for tens of thousands of nodes on WebGL, which gdarch doesn't need. No compound nodes. Its layout package needs a bundler.
- **AntV G6**: has compound "combos", but at 1.35 MB it is heavier than Cytoscape plus dagre with little gain. I didn't check its determinism.
- **Rust layout**: the cleanest result, but it means writing a compound layered layout in Rust first.

## Not checked

- Speed and readability of dagre on teklondike at file level. Nothing downloaded was run. A prototype on teklondike's data should come before the spec is final.
- How dagre lays out an edge to a compound node.
- Whether a seeded fcose gives the same picture in Chrome and Firefox.
- Whether elkjs 0.12.1 works with cytoscape-elk 2.4.0.
- `rust-sugiyama`'s source, and whether `layout-rs`'s `HashMap` changes its SVG bytes in practice.
- Sizes of the small d3 dependencies, and G6's determinism.

## Sources

- npm registry metadata and tarballs, fetched 2026-11-15: `https://registry.npmjs.org/<package>` for cytoscape, cytoscape-dagre, @dagrejs/dagre, cytoscape-fcose, cose-base, layout-base, cytoscape-elk, elkjs, d3, d3-force, d3-selection, d3-zoom, vis-network, sigma, graphology, graphology-layout-forceatlas2, @antv/g6
- crates.io API, fetched 2026-11-15: <https://crates.io/crates/layout-rs>, <https://crates.io/crates/rust-sugiyama>, <https://crates.io/crates/fdg-sim>, <https://crates.io/crates/forceatlas2>, <https://crates.io/crates/graphviz-rust>
- layout-rs source, version 0.1.3 crate download: <https://github.com/nadavrot/layout>
- Cytoscape.js docs: <https://js.cytoscape.org/>
- cytoscape-dagre: <https://github.com/cytoscape/cytoscape.js-dagre>
- dagre: <https://github.com/dagrejs/dagre>
- elkjs: <https://github.com/kieler/elkjs>
- cargo-deny licenses check: <https://embarkstudios.github.io/cargo-deny/checks/licenses/index.html>
- docs.rs build limits: <https://docs.rs/about/builds>
- Rust `include_str!`: <https://doc.rust-lang.org/std/macro.include_str.html>
- teklondike: `docs/research/graph-library.md` on branch `research/graph-library`, and `tools/codemap/index.html`, `tools/codemap/SPEC.md`
