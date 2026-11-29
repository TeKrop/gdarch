# How fast Rust analyzers avoid repeated work

Research for [issue #26](https://github.com/TeKrop/gdarch/issues/26), read on 2026-11-15. It builds on [How Rust linters lay out their code](https://github.com/TeKrop/gdarch/blob/research/code-layout/research/code-layout.md) (#20) and on the edge model in [What counts as a dependency edge](https://github.com/TeKrop/gdarch/issues/3) (#3).

I shallow-cloned each repository into a scratch folder outside the gdarch worktree and read the source and docs at these commits. I built and ran nothing from them. History and dates come from the GitHub API (pull requests, releases and old file contents).

| Tool | Repository | Commit |
|---|---|---|
| ruff and ty | [astral-sh/ruff](https://github.com/astral-sh/ruff) | [`36b92bb2`](https://github.com/astral-sh/ruff/tree/36b92bb23ebca423672c37501299e06b836a060e) |
| pyrefly | [facebook/pyrefly](https://github.com/facebook/pyrefly) | [`e4a25879`](https://github.com/facebook/pyrefly/tree/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8) |
| oxlint | [oxc-project/oxc](https://github.com/oxc-project/oxc) | [`9e5a2bbb`](https://github.com/oxc-project/oxc/tree/9e5a2bbbaebf5579bd11d39c417bc3e70935752e) |
| biome | [biomejs/biome](https://github.com/biomejs/biome) | [`ee7e535d`](https://github.com/biomejs/biome/tree/ee7e535d7520a43268d25cdb13bc449e052a03e2) |
| salsa | [salsa-rs/salsa](https://github.com/salsa-rs/salsa) | [`52b12a41`](https://github.com/salsa-rs/salsa/tree/52b12a418909c9d982a842691c6eaacfc6d62936) |

## Answer

gdarch v1 should ship with no cache. A Godot project is small: teklondike, Pixelorama and material-maker each hold 300 to 460 analyzable files and about 2 to 3 MB of text, and reading all of it takes about 0.05 s warm. The only expensive step is parsing, and rayon spreads it over every core for the price of one dependency.

The tool closest to gdarch's problem is not ruff. ruff's cache works because each ruff rule reads one file. It stores one bit per file ("this file was linted and had no diagnostics") and skips that file next time. Almost every gdarch rule reads other files: cycles, fan-in, fan-out, layers, and node access, which reads a script plus every scene that attaches it. A file that was clean last run can break when a different file changes, so gdarch can never cache diagnostics.

ty, pyrefly and biome all handle cross-file results by splitting the work in two: per-file facts that depend only on the file, and cross-file results that read many files' facts. They make the second half incremental only in long-lived processes (an LSP server, a watch mode or a daemon). None of the five tools stores cross-file results on disk between two CLI runs. ty has a `TODO` for a disk cache, and salsa's persistence feature dates from a prototype in August 2025. biome, which uses salsa, still recomputes its whole import-cycle analysis whenever any module changes.

So the shape that lets a cache drop in later is that same split. Extraction turns one file's bytes into owned facts and reads nothing else. A separate `graph` step resolves names and builds edges from all the facts. Rules read the graph. Later, a cache can store facts keyed on a hash of the file's content, and gdarch rebuilds the graph and reruns every rule on each run. At gdarch's size that rebuild costs milliseconds.

## Terms this answer depends on

- **Thread pool and `rayon`.** Starting an OS thread costs tens of microseconds, so programs keep a fixed set of worker threads and hand them small jobs. [rayon](https://docs.rs/rayon) does this for you: changing `files.iter()` to `files.par_iter()` runs the closure on every core. Its indexed iterators keep the input order when you `collect()` into a `Vec`, so the results come out in the same order as the input list. The cost is one dependency and the rule that the closure must be `Send` (safe to run on another thread).
- **Directory walker and the `ignore` crate.** [ignore](https://docs.rs/ignore) is ripgrep's walker. It applies `.gitignore` rules and custom ignore files while it lists folders, and `build_parallel()` walks folders on several threads. Results from a parallel walk arrive in no fixed order.
- **Arena (bump allocator).** An arena hands out memory by moving a pointer forward inside a big block and frees everything at once when the arena is reset. That makes allocating thousands of small tree nodes almost free. The cost is that every value borrows from the arena (it carries a lifetime like `'a`), so it cannot outlive the arena, cross into another file's work or be saved to disk without copying it into normal owned types.
- **Interning.** Interning stores each distinct string once and hands out a small ID or a shared pointer instead. Comparing two IDs is one integer comparison instead of a string comparison. The cost is a shared table that every thread must reach, plus IDs that mean nothing outside the process that made them.
- **Incremental computation and salsa.** [salsa](https://salsa-rs.github.io/salsa/) is a framework where you write your analysis as functions ("queries") over inputs. salsa records which queries each query read. When an input changes, it re-runs only the queries whose inputs changed. If a re-run returns the same value as before, salsa "backdates" it and the queries that depend on it keep their cached values ([the red-green algorithm](https://salsa-rs.github.io/salsa/reference/algorithm.html)). The cost is that salsa is a framework, not a library: all your data must live in its database, query results need `Eq` and `Hash`, and the gain shows up only when the same process sees several changes in a row.
- **Cache key.** The values a cache compares to decide that a stored result is still valid. If the key misses something that changes the result, the cache returns wrong answers. If the key includes too much, the cache throws away good results.

## ruff's cache

ruff caches per file. The code is in [`crates/ruff/src/cache.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs).

**What it keys on.** There are two levels.

- One cache file per package. Its name is a [SeaHash](https://docs.rs/seahash) of the canonical package root and the full resolved `Settings` ([`cache_key`, lines 365-371](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L365-L371)). `Settings` and `LinterSettings` derive a `CacheKey` trait, so every option takes part. The path also includes ruff's version: `<cache_dir>/<VERSION>/<hash>` ([line 98](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L98)). A new ruff version or any settings change therefore starts an empty cache.
- One entry per file inside it, keyed on the path relative to the package root. The entry stores a hash of `FileCacheKey`, which holds only the file's modification time and its permission bits ([lines 31-57](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L31-L57)). Permissions matter because some rules check the executable bit. ruff does not hash file content and no longer checks the size.

**What it stores.** Two booleans per file, `linted` and `formatted` ([lines 357-361](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L357-L361)). `lint_path` returns no diagnostics at once when the key matches and `linted` is true ([`diagnostics.rs` lines 191-209](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/diagnostics.rs#L191-L209)). Since [#19869](https://github.com/astral-sh/ruff/pull/19869) (August 2025), ruff does not cache files with diagnostics at all: "We don't cache files with diagnostics" ([line 364](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/diagnostics.rs#L364)). Before that, it serialized the messages. The PR explains the switch: the new diagnostic type carried too much to serialize, and most projects that run ruff often have few diagnostics. Its benchmark shows the cost. On CPython, which has many diagnostics, a cached run went from 217 ms to 309 ms against 322 ms with no cache. On home-assistant it stayed near 37 ms against 280 ms.

**Where it lives.** `.ruff_cache/` in the project root by default ([`ruff_cache/src/lib.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_cache/src/lib.rs)), changed with `cache-dir`, `--cache-dir` or `RUFF_CACHE_DIR` ([docs](https://docs.astral.sh/ruff/settings/#cache-dir)). `init` writes a `CACHEDIR.TAG` and a `.gitignore` containing `*` ([lines 374-393](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L374-L393)). The file is serialized with [rkyv](https://rkyv.org) since [#26374](https://github.com/astral-sh/ruff/pull/26374) (June 2026), replacing bincode.

**How it invalidates.** A changed mtime or permission mode resets that file's entry. A new version or new settings pick a different cache file. Entries for files not seen for 30 days are dropped when the cache is saved ([lines 202-216](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L202-L216)). `ruff clean` deletes everything, and `--no-cache` skips the cache. Worker threads push changes into a `Mutex<Vec<Change>>`. At the end ruff writes the cache to a temporary file and renames it over the old one, so a killed process or two ruff processes cannot leave a half-written file ([lines 157-198](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/cache.rs#L157-L198)). A corrupt or unreadable cache file only prints a warning and starts empty.

**Why it exists and what it costs.** The cache lets ruff skip reading and parsing unchanged files. The key uses metadata so that a hit never opens the file. The cost is correctness work. A tool that edits a file without changing its mtime would get a stale answer, and the settings hash has to cover every option, which is why `CacheKey` is a derive macro on every settings type. It also only works because ruff rules are per file. A per-file "was clean" bit cannot be right when a rule's result depends on other files.

## ty's incremental model

ty runs on salsa. Its predecessor, red-knot, started in April 2024 ([#10849](https://github.com/astral-sh/ruff/pull/10849)) with a hand-written cache of symbol tables ([#11106](https://github.com/astral-sh/ruff/pull/11106)) and moved to salsa in June 2024 ([#11802](https://github.com/astral-sh/ruff/pull/11802), [#11824](https://github.com/astral-sh/ruff/pull/11824)), a year before the first ty alpha (May 2025).

**Inputs.** Each file is a salsa input, `File`, with a `revision` field ([`ruff_db/src/files.rs` line 357](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_db/src/files.rs#L357)). `FileRevision` is a `u128` that may be the mtime, a content hash or an LSP document version ([`file_revision.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_db/src/file_revision.rs)). Files under third-party roots get a higher [durability](https://salsa-rs.github.io/salsa/reference/durability.html), so a change to a project file lets salsa skip checking anything that depends only on installed packages.

**Per-file queries.** `source_text(file)` reads the file. `parsed_module(file)` parses it. It is marked `no_eq` because comparing two syntax trees costs about as much as building them and every edit shifts every offset ([`parsed.rs` lines 25-34](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_db/src/parsed.rs#L25-L34)). It also keeps at most 200 trees in an LRU. `semantic_index(file)` builds scopes and definitions, also `no_eq`.

**The firewall that limits cross-file re-runs.** ty does not let queries for other files read `semantic_index` directly. They read smaller queries per scope, `place_table(scope)` and `use_def_map(scope)`, which return one piece of the index ([`ty_python_core/src/lib.rs` lines 85-109](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ty_python_core/src/lib.rs#L85-L109)). The comment says why: "Salsa can avoid invalidating dependent queries if this scope's place table is unchanged." An edit inside one function re-runs the index for that file, but the place table of the module's top scope compares equal to last time, so salsa backdates it and the type inference of every importing file keeps its cached result. The cross-file dependency runs through the narrowest piece of data that other files need.

**Checking a project.** `Project::check` collects the files and runs `check_file_impl` on each with rayon's `into_par_iter` ([`ty_project/src/lib.rs` lines 522-575](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ty_project/src/lib.rs#L522-L575)). After a file is checked, ty drops its syntax tree unless the file is open in an editor.

**Persistence.** `ty check` keeps nothing between runs. A comment in [`ty_project/src/db.rs` lines 189-194](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ty_project/src/db.rs#L189-L194) reads "TODO: Use the `program_settings` to compute the key for the database's persistent cache and load the cache if it exists." salsa has an opt-in `persistence` feature ([`Cargo.toml`](https://github.com/salsa-rs/salsa/blob/52b12a418909c9d982a842691c6eaacfc6d62936/Cargo.toml), `#[salsa::tracked(persist)]`), which started as a prototype in [#967](https://github.com/salsa-rs/salsa/pull/967) (August 2025). The incremental reuse happens today only in `ty check --watch` and in the LSP server, where one process applies file change events to a living database (`apply_changes` in [`db/changes.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ty_project/src/db/changes.rs)).

**Why and what it costs.** salsa gives fine-grained reuse after an edit, which an editor needs because it re-checks on every keystroke. The cost is that every data structure lives in the salsa database with lifetimes tied to it, query results need `Eq`, `Hash` and memory accounting, and the developers have to design firewalls like `place_table` by hand. A one-shot CLI run gets none of the benefit, because every query runs once.

## pyrefly's incremental model

pyrefly chose not to use salsa. [`ARCHITECTURE.md`](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/ARCHITECTURE.md) says it does "not use fine-grained incrementality (like Rust Analyzer using Salsa). Instead, we aim for raw performance and a simpler module-centric design." It also expects "large strongly connected components of modules" and does not rely on the import graph being acyclic. That expectation fits Godot projects, where scripts and scenes often reference each other.

**Steps per module.** Each module moves through five steps in order: `Load`, `Ast`, `Exports`, `Answers`, `Solutions` ([`state/steps.rs` lines 169-175](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/state/steps.rs#L169-L175)). `Exports` is what the module offers to others. `Answers` are its bindings, computed from that module alone. `Solutions` solve those bindings and may read other modules' solutions.

**Dependencies.** Every module records `deps` (modules it reads) and `rdeps` (modules that read it), kept consistent under one lock ([`state/state.rs` around line 512](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/state/state.rs#L512)). A module's state carries four dirty bits: its file changed (`LOAD`), the modules its imports resolve to changed (`FIND`), data it read from dependencies changed (`DEPS`), or it now needs more steps (`REQUIRE`) ([`state/dirty.rs`](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/state/dirty.rs)).

**Invalidation by diffing exports.** When a module is recomputed, pyrefly compares its old exports and solutions with the new ones and collects the names that changed ([`state.rs` lines 1700-1730](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/state/state.rs#L1700-L1730)). Then it marks dirty only the direct `rdeps` that import one of those names (`invalidated_by(&changed)`, lines 1770-1788). If nothing exported changed, no other module re-runs. This plays the same role as salsa's backdating, at the level of a whole module. When the same module changes twice in one run, which happens inside cycles, pyrefly falls back to marking every transitive `rdep` dirty (`invalidate_rdeps`, lines 2240-2275).

**Memory.** pyrefly throws away a module's syntax tree after `Answers` and its answers after `Solutions` unless something asked to keep them ([lines 1735-1765](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/state/state.rs#L1735-L1765)).

**Persistence.** None on disk. The "persistent cache" comments in [`solver.rs` line 676](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/solver/solver.rs#L676) and `test/perf.rs` mean an in-memory subtype cache that outlives one solve. Reuse across changes happens in the LSP server and in `pyrefly check --watch`.

**Why and what it costs.** Module-level invalidation is far simpler than salsa: one dependency map, a few dirty bits and an export diff. It wastes work when a small edit changes an export, because every importer re-solves entirely. pyrefly accepts that because solving a module is fast.

## oxlint: walking, reading and arenas

oxlint has no cache. It relies on raw speed.

**Walking.** [`apps/oxlint/src/walk.rs`](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/apps/oxlint/src/walk.rs#L80-L124) builds an `ignore::WalkBuilder`, adds the custom ignore file, sets the thread count to rayon's, and calls `build_parallel()`. Each walker thread sends batches of paths over a channel, and the main thread collects them into a list.

**Reading each file once.** `read_to_arena_str` opens the file, asks its size, reads the bytes straight into the arena and checks UTF-8 with SIMD ([`oxc_linter/src/utils/mod.rs` lines 187-208](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_linter/src/utils/mod.rs#L187-L208)). The parser and every rule then borrow that one copy.

**Arenas.** Each worker takes an `Allocator` from an `AllocatorPool`, parses into it, lints, and resets it for the next file ([`oxc_allocator/src/allocator.rs`](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_allocator/src/allocator.rs), "it's ideal to create an Allocator, and re-use it over and over"). All AST nodes carry the arena's `'a` lifetime. Identifiers are `Ident<'a>`, a pointer into the arena plus a length and a precomputed hash packed into 16 bytes ([`oxc_str/src/ident.rs` lines 118-134](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_str/src/ident.rs#L118-L134)), and symbols are `u32` indices (`SymbolId`).

**Cross-file analysis.** Rules like `import/no-cycle` need other files. Since the multi-file runtime of [#9383](https://github.com/oxc-project/oxc/pull/9383) (March 2025), oxlint keeps a module graph of `ModuleRecord`s (imports and exports only) for the whole run and releases each file's source and semantic data as soon as its dependencies are in the graph ([`service/runtime.rs` lines 520-600](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_linter/src/service/runtime.rs#L520-L600)). One graph thread owns the graph, so it needs no locks. Worker threads parse and send results over a channel. The PR measured this on AFFiNE (4990 files): 1.3 times slower and 0.86 times the memory. The graph keeps per-file summaries, not full trees, which is the same split as ty's and pyrefly's.

**Why and what it costs.** Arenas make parsing JavaScript at oxc's scale cheap, and a pool avoids paying for fresh memory per file. The cost is lifetimes on every AST type and a careful memory schedule (the "deeper paths first" heuristic and groups of `threads * 4` files) so that 5000 parsed files never sit in memory at once.

## biome: walking, interning and its salsa move

**Walking.** biome does not use `ignore`'s parallel walker. It runs its own traversal on `rayon::scope` and `spawn`, one task per folder ([`biome_fs/src/fs/os.rs` lines 184-230, 329, 380](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_fs/src/fs/os.rs#L184)), and uses `ignore` only to match `.gitignore` patterns. The CLI crawler runs in two passes: it first collects the paths to check, sorts them, then handles them in parallel ([`biome_cli/src/runner/crawler.rs` lines 102-129](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_cli/src/runner/crawler.rs#L102-L129)).

**Interning.** `biome_fs::PathInterner` makes sure each path is processed once. `biome_rowan::NodeCache` interns syntax tokens and nodes so identical subtrees share memory ([`green/node_cache.rs` lines 293-313](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_rowan/src/green/node_cache.rs#L293-L313)). The comment on `NodeCache` records a bug where two different hash functions got mixed and made the cache "much less efficient", which shows the upkeep an interner adds.

**Cross-file analysis.** biome 2 added a scanner that indexes the project before linting ([`biome_service/src/scanner.rs`](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_service/src/scanner.rs)) and a module graph of per-file `ModuleInfo` (imports and exports). `noImportCycles` landed in January 2025 ([#4948](https://github.com/biomejs/biome/pull/4948)). In May 2026 biome moved its workspace onto salsa ([#10315](https://github.com/biomejs/biome/pull/10315)). The PR says biome wanted salsa for years but waited until the framework was maintained again. Module info is now a salsa input.

**Cycles are recomputed whole.** `js_module_sccs` computes all strongly connected components of the import graph in one query, keyed on a single `ModuleGraphGeneration` counter and marked `no_eq` ([`biome_module_graph/src/db/queries/js_scc.rs` lines 37-81](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_module_graph/src/db/queries/js_scc.rs#L37-L81)). Any module change bumps the counter, and the next cycle check rebuilds the edge list and runs Kosaraju's algorithm over every module. A team that has salsa available still chose not to make the graph-wide step incremental, because a linear pass over a graph is cheap next to parsing.

**Persistence.** None on disk. biome keeps state across commands through a daemon (`biome start`, then `--use-server`), which holds the workspace in memory.

## Deterministic output under parallel work

A parallel run finishes files in a different order each time, so a tool must sort before it prints.

| Tool | What it does | Gap |
|---|---|---|
| ruff | Collects all diagnostics, then sorts with `rendering_sort_key` (file, then position) ([`commands/check.rs` lines 166-183](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/src/commands/check.rs#L166-L183)). The parallel walker's file list is sorted too ([`resolver.rs` line 599](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_workspace/src/resolver.rs#L599)). | None found. |
| ty | `into_sorted` uses the same `rendering_sort_key` ([`ty_project/src/lib.rs` lines 187-193](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ty_project/src/lib.rs#L187-L193)). | None found. |
| pyrefly | Sorts each module's errors by range, then sorts all output by module name, path, start and end ([`commands/check.rs` lines 2317-2331](https://github.com/facebook/pyrefly/blob/e4a2587978c306f54004d3ad6ee7e9622ce4f4a8/pyrefly/lib/commands/check.rs#L2317-L2331)). | Two errors on the same range keep their arrival order. |
| oxlint | Sorts the walked paths. Breaks ties in its path sort by bytes so the module groups stay the same each run ([`runtime.rs` lines 548-555](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_linter/src/service/runtime.rs#L548-L555)). | The default terminal reporter renders batches as they arrive on the channel ([`oxc_diagnostics/src/service.rs` lines 156-200](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/crates/oxc_diagnostics/src/service.rs#L156-L200)), so file order changes between runs. Only the test reporter sorts across files ([`default.rs` lines 234-237](https://github.com/oxc-project/oxc/blob/9e5a2bbbaebf5579bd11d39c417bc3e70935752e/apps/oxlint/src/output_formatter/default.rs#L234-L237)). |
| biome | Sorts paths before handling them and sorts diagnostics at the end ([`finalizers/default.rs` lines 47-59](https://github.com/biomejs/biome/blob/ee7e535d7520a43268d25cdb13bc449e052a03e2/crates/biome_cli/src/runner/impls/finalizers/default.rs#L47-L59)). | The sort key is severity then file, with `sort_unstable`. It does not sort within a file, so two diagnostics in one file can swap between runs. |

The lesson for gdarch: sort the final violations on a total key that no two violations share, and never rely on arrival order. A stable sort on a partial key is not enough, because the input order already varies.

## The order these tools added speed

| Tool | First release | What shipped first | What came later |
|---|---|---|---|
| ruff | August 2022 (v0.0.x) | rayon `par_iter` over files and an on-disk cache, both present on the first day, 2022-08-09 ([`92238b41`](https://github.com/astral-sh/ruff/tree/92238b41) for the cache, [`6257dd00`](https://github.com/astral-sh/ruff/tree/6257dd00) for rayon). The cache used `cacache`, was keyed on size and mtime, and stored the messages per file ([`src/cache.rs` at `92238b41`](https://github.com/astral-sh/ruff/blob/92238b41/src/cache.rs)). | Settings hash in the key ([#20](https://github.com/astral-sh/ruff/pull/20), 2022-08-20). Read each file once ([#206](https://github.com/astral-sh/ruff/pull/206)). Dropped `cacache` for 20% ([#833](https://github.com/astral-sh/ruff/pull/833), 2022-11). One cache file per package instead of per source file ([#5117](https://github.com/astral-sh/ruff/pull/5117), 2023-06). 30-day eviction ([#5214](https://github.com/astral-sh/ruff/pull/5214)). Stopped caching files with diagnostics ([#19869](https://github.com/astral-sh/ruff/pull/19869), 2025-08). rkyv ([#26374](https://github.com/astral-sh/ruff/pull/26374), 2026-06). |
| ty | Alpha, May 2025 | File watching and cancellation from April 2024 ([#11127](https://github.com/astral-sh/ruff/pull/11127)) and salsa from June 2024, both before the alpha. In-memory only. | LSP server. A disk cache is still a `TODO`. |
| pyrefly | Earliest release listed on GitHub: 0.19.0, June 2025 | Not checked in its history. | Not checked. Today it has module-level steps, export-name invalidation, AST and answer eviction, and no disk cache. |
| oxlint | First oxc alpha tag, February 2023 | `rayon` and the `bumpalo` arena are in the workspace `Cargo.toml` at `v0.0.0-alpha.0`. I did not check when the `ignore` walker arrived. Per-file rules only. `import/no-cycle` followed in September 2023 ([#890](https://github.com/oxc-project/oxc/pull/890)). | Module graph visitor ([#3062](https://github.com/oxc-project/oxc/pull/3062), 2024-04). Multi-file runtime with memory release ([#9383](https://github.com/oxc-project/oxc/pull/9383), 2025-03). No disk cache. |
| biome | August 2023 (fork of Rome) | Not checked in its history. Today it has per-file analysis, its own rayon walker and interned syntax trees. | Project scanner and module graph (biome 2, 2025). `noImportCycles` ([#4948](https://github.com/biomejs/biome/pull/4948), 2025-01). salsa ([#10315](https://github.com/biomejs/biome/pull/10315), 2026-05). No disk cache. |

Two patterns stand out. Where I checked the early history (ruff and oxc), parallelism over files was there from the start, because it is a one-line change once the per-file work is a pure function. And ruff is the only one of the five with a disk cache, which it could add on its first day because its rules are per file. The tools whose rules read other files (ty, pyrefly, oxlint's import rules, biome's module graph) skipped a disk cache and bought speed with parallelism, memory release and, in long-lived processes, in-memory reuse.

ruff shows the risk of caching early too. Its first cache stored messages, so every later change to the message type had to keep the cache format working, until the team removed message caching in 2025 rather than serialize the new diagnostic type.

## Size anchor

I counted files outside `addons/` and `.godot/` with `find` on shallow clones. All three single projects declare Godot 4.7 in `config/features`.

| Project | Commit | `.gd` | `.tscn` | `.tres` | `.gd` lines | Bytes of `.gd` + `.tscn` + `.tres` |
|---|---|---|---|---|---|---|
| teklondike (local) | working copy | 372 | 83 (both kinds) | | 52,460 | 1.9 MB |
| [Pixelorama](https://github.com/Orama-Interactive/Pixelorama) | `6e76284b` | 210 | 117 | 4 | 54,663 | 2.7 MB |
| [material-maker](https://github.com/RodZill4/material-maker) | `7d6daae3` | 205 | 158 | 68 | 27,202 | 1.9 MB |
| [godot-demo-projects](https://github.com/godotengine/godot-demo-projects), 139 separate projects | `b761b4cd` | 434 | 390 | 134 | 28,143 | 5.6 MB |

material-maker keeps 205 more `.gd` files under `addons/material_maker/`, which its own code depends on, so a user may choose to lint it. Even then it stays under 700 files.

Reading every `.gd`, `.tscn` and `.tres` file of any of these with `find | xargs cat` took 0.05 s on a 12-core machine with a warm page cache. A large Godot 4 project is a few hundred files and a few megabytes, two orders of magnitude below the 4990 files of oxlint's AFFiNE benchmark or the CPython and home-assistant trees in ruff's. At that size the graph and every graph rule cost less than parsing, and parsing a few megabytes over 12 cores costs well under a second.

These numbers suggest targets for the spec. Under 1 s for a full check of teklondike on a laptop is an estimate from file count and read time, not a measurement of parsing, so the v1 benchmark should confirm it. teklondike, Pixelorama and material-maker make a test corpus.

## What fits gdarch

| Technique | Why the tools use it | Cost | Fit for gdarch |
|---|---|---|---|
| rayon over files | Parsing is the expensive step and each file parses alone. | One dependency. The per-file closure must be `Send`. | Day one. |
| Total sort before output | Parallel runs finish in random order. | One `sort` call and a key type. | Day one. Required by the map's determinism note. |
| Read each file once, drop the source after extraction | ruff (#206), oxlint, pyrefly's AST eviction. | Extraction must copy out everything later stages need. | Day one. It follows from owned facts. |
| Dense `u32` file IDs | oxc's `SymbolId`, salsa's IDs: integer lookups beat string hashing. | A table from ID to path. IDs only mean something within one run. | Day one, inside `graph`, not inside the facts. |
| `ignore` walker | `.gitignore` support and parallel walking for tens of thousands of folders. | Unordered results, and it reads `.gdignore` as a pattern file if added with `add_custom_ignore_filename`. | Useful for `.gitignore` matching. Serial walking is enough at this size. |
| Arenas | Millions of AST nodes per run. | Lifetimes on every type, and data that cannot be saved or outlive the arena. | No. gdarch's facts must be owned so a cache can store them. |
| String interning | Fast identifier comparison across a huge AST. | A shared table and IDs that mean nothing across runs. | No for v1. `class_name` and path lookups through a `HashMap<String, FileId>` are fast enough at a few hundred files. |
| Per-file disk cache (ruff) | Skip reading and parsing unchanged files. | Key correctness, a cache folder, version handling, atomic writes. | Later, for facts only, never for diagnostics. |
| salsa | Fine-grained reuse in an editor. | A framework that owns all data. Gains only in long-lived processes. | No. gdarch v1 is a CLI and the map rules out an LSP server. |
| Module-level invalidation (pyrefly) | Reuse in watch and LSP with a simple design. | A deps map, dirty bits, export diffing. | Only if gdarch later gets a watch mode. |

One discovery detail matters here. Godot skips any folder that contains a `.gdignore` file. Its docs say "the `.gdignore` file's contents are ignored" and "It does not support patterns like `.gitignore` files do" ([Godot docs, ignoring specific folders](https://docs.godotengine.org/en/stable/tutorials/best_practices/project_organization.html#ignoring-specific-folders)). If gdarch uses `ignore` and registers `.gdignore` with `add_custom_ignore_filename`, the walker reads it as a list of patterns, and an empty `.gdignore` then excludes nothing. gdarch should check for the file's presence in a `filter_entry` callback instead, and exclude `.godot/` explicitly rather than rely on the project's `.gitignore`.

## Recommendation for gdarch

### What v1 does

v1 has no cache. Each run walks the project, extracts facts from every file, builds the graph and runs every rule.

- Walk serially with `.gdignore` checked by presence, `.godot/` and `addons/` handled as discovery decided, and sort the file list.
- Extract facts with `files.par_iter().map(extract).collect::<Vec<_>>()`. rayon's indexed `collect` keeps the order of the sorted list, so the facts come out in the same order every run at no extra cost.
- Build the graph and run the rules on one thread. If a profile ever shows rules are slow, `rules.par_iter()` is the next step, with the same order guarantee.
- Sort the violations on a total key: path, line, column, rule ID, then message. Two violations that tie on all five are duplicates.

### What the architecture must guarantee so a cache drops in later

These guarantees let a v1.x add a per-file fact cache without changing any rule. They line up with the module layout from #20 (`script`, `scene`, `project`, then `graph`, then `rules`).

1. **Extraction is a pure function of one file.** `script::parse(path, source) -> ScriptFacts` and its `.tscn`, `.tres` and `project.godot` siblings read only the bytes they are given, plus the gdarch version and the parser version. They never open another file, never look up a `class_name` and never read global state. A cache key can then be the content hash plus those two versions.
2. **Facts name other files with unresolved strings.** A fact records `extends "res://foo.gd"`, `preload("uid://...")`, `class_name Player` or a node path as written. Resolving `uid` before `path` and mapping `class_name` to files happens only in `graph`, because those answers depend on the whole project. A renamed file then invalidates only the graph, which runs every time anyway.
3. **Facts are owned data.** No lifetimes, no borrowed slices of the source, no parser types (already decided in #2 and #20). Owned types can derive `serde` or rkyv traits the day a cache needs them.
4. **Paths in facts are project-relative.** `res://` paths are already relative. Absolute paths would make a cache useless after moving the project or in CI.
5. **Config that changes extraction stays apart from config that changes rules.** ruff hashes all settings into its cache key, so editing one rule threshold throws away the whole cache. If gdarch keeps the settings that change facts (for example which files count as scripts, or the comment and string masking for project rules) in their own struct, only those go into the fact cache key, and rule settings never invalidate facts.
6. **Graph building and every rule run over all facts, every run.** Diagnostics are never cached. biome makes the same choice for its cycle query. This keeps cross-file correctness trivial: a change anywhere is seen everywhere.

With those in place, a later cache is about 100 lines: hash each file's bytes, look the hash up in a map from path to `(hash, facts)` loaded from `.gdarch_cache/<gdarch version>/`, extract only the misses, and write the map back through a temporary file and a rename as ruff does. Key it on a content hash, not mtime. Reading costs 0.05 s for a whole project, so hashing the bytes is cheap and immune to tools that keep mtimes. The cache saves parsing, not reading.

Incremental cross-file work (pyrefly-style dirty modules or salsa) only pays off in a long-lived process. Consider it if gdarch ever adds a watch mode or an LSP server, and not before.

### Cheap speed techniques for day one

- rayon `par_iter` for extraction, with order kept by `collect`.
- A sorted file list and a total sort key on violations.
- One read per file, and the source dropped once facts are extracted.
- Dense `u32` file IDs assigned in `graph`, with edges as `Vec<Vec<FileId>>` for the cycle search.
- A release profile with `lto = "thin"` and `codegen-units = 1` if a benchmark shows it helps. It costs build time only.

Skip arenas, interning, salsa and a parallel walker. At a few hundred files they add lifetimes, tables and frameworks for no measurable gain.
