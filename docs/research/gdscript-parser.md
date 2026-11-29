# Which GDScript parser to use from Rust

Ticket: [#2](https://github.com/TeKrop/gdarch/issues/2). Researched 2026-11-14 against Godot 4.7.2-stable (released 2026-08-18).

## Answer

Two options are worth considering, and both are Rust crates.

- **tree-sitter-gdscript** is the established choice. It is MIT-licensed, it gets about 135k downloads in 90 days, and GDQuest's Rust formatter uses it. Its grammar covers every 4.7 syntax feature the ticket lists, plus `@abstract`, variadic parameters and typed dictionaries. It recovers from errors the way tree-sitter always does. Use it from a pinned git revision rather than the crates.io release. Version 6.1.0 (2025-11-02) is 34 commits behind master and misses fixes for `%Unique` node paths, which node-path rules depend on. GDQuest's formatter pins master commit `872e2e9` for this reason.
- **gdsyntax** is a pure-Rust port of Godot 4.7.2's own tokenizer and parser. It has a typed AST, Godot's exact error messages, and a CI test that runs it against all 543 of Godot's GDScript test scripts. It was first published on 2026-11-07. It has one author, 0 stars and 460 downloads.

If gdarch picks now, I recommend tree-sitter-gdscript pinned to a git revision, behind one internal module so the parser can be swapped later. Switch to gdsyntax if it keeps tracking Godot releases for a few months and picks up users besides its author's own tools. It is the better fit on paper: a typed tree, the same accept and reject behavior as Godot, and no C build.

No parser resolves names. Whatever gdarch picks, it has to build its own resolution for `class_name` globals, autoloads, `preload`/`load` paths and `extends`. That cost belongs to ticket #3.

## Comparison

| | tree-sitter-gdscript | gdsyntax | gdtoolkit (Lark) | gdscript-syntax (gdscript-analyzer) | Write our own |
|---|---|---|---|---|---|
| Language | Generated C + C scanner, Rust binding | Pure Rust (rowan tree) | Python | Pure Rust (cstree tree) | Rust |
| Use from Rust | `tree-sitter` crate + this crate, `cc` build | `gdsyntax::parse`, typed `ast` module | Subprocess, or port the `.lark` grammar | `gdscript_syntax::parse`, API marked unstable | n/a |
| Latest release | 6.1.0, 2025-11-02. Master moves, last commit 2026-10-21 | 0.1.5, 2026-11-11 | 4.5.0, 2025-10-09 | 0.6.1, 2026-07-05 | n/a |
| Track record | 122 stars, ~197k downloads, 17 crates depend on it | 0 stars, 460 downloads, 1 author | 1,624 stars, 53 open issues | 4 stars, 718 downloads | n/a |
| License | MIT | MIT OR Apache-2.0 | MIT | MIT OR Apache-2.0 per crates.io (repo reports Apache-2.0) | ours |
| Typed GDScript, `class_name`, inner classes, `signal`, `match`, lambdas, annotations | Yes, per grammar and test corpus | Yes, port of Godot's parser | Yes | Yes, per its README and differential test | Work to do |
| 4.4 to 4.7 additions (`@abstract`, `...args`, `Dictionary[K, V]`, multiline `preload`) | Yes in 6.1.0 grammar and tests | Yes | `@abstract` and variadics added in 4.5.0 | Accepted, not checked against tree-sitter | Work to do |
| Checked against Godot's own test scripts | No, own corpus only | Yes, all 543 scripts in CI | No | No | Could reuse gdsyntax's approach |
| Error recovery | Yes. ERROR and MISSING nodes, parsing continues | Yes. `Error` nodes, tree stays lossless, fuzzed for panics | No. LALR parse stops at the first error | Yes, claims "never fails" | Work to do |
| Error messages | None, only node positions | Godot's own messages | Lark exceptions | Own "expected X" messages | Ours |
| Tree shape | Untyped CST queried by node kind strings | Typed AST over lossless CST | Lark tree | Lossless CST + AST | Ours |

## Evidence

### What changed in GDScript syntax up to 4.7

I diffed Godot's [gdscript_parser.cpp](https://github.com/godotengine/godot/blob/4.7.2-stable/modules/gdscript/gdscript_parser.cpp) and [gdscript_tokenizer.cpp](https://github.com/godotengine/godot/blob/4.7.2-stable/modules/gdscript/gdscript_tokenizer.cpp) between `4.3-stable` and `4.7.2-stable`.

- The keyword list is identical in both versions.
- New annotations: `@abstract`, `@export_tool_button`, `@export_file_path`, `@warning_ignore_start`, `@warning_ignore_restore`. Every parser listed here parses annotations generically (`annotation: "@" NAME [annotation_args]` in gdtoolkit, a generic `annotation` rule in tree-sitter), so new annotation names need no grammar change.
- `@abstract` lets a function have no body (`function_node->is_abstract`, around line 4517 in 4.7.2).
- Variadic parameters with `...` (`PERIOD_PERIOD_PERIOD` in `parse_function_signature`).
- Typed dictionaries `Dictionary[K, V]` (comment near line 3894).
- Godot's parser feature tests ([`tests/scripts/parser/features`](https://github.com/godotengine/godot/tree/4.7.2-stable/modules/gdscript/tests/scripts/parser/features)) number 86 files in 4.5 and 4.6 and 87 in 4.7.2. The one new file is `multiline_preload.gd`, which tests `preload(` with a line break and a trailing comma. tree-sitter treats `preload` as an ordinary call, so the general argument rule covers this case.

### tree-sitter-gdscript

- Repo: [PrestonKnopp/tree-sitter-gdscript](https://github.com/PrestonKnopp/tree-sitter-gdscript). Crate: [tree-sitter-gdscript](https://crates.io/crates/tree-sitter-gdscript).
- The v6.1.0 `grammar.js` has `variadic_parameter` and a function body made optional "to support abstract function definitions", and the `test/corpus` directory includes `abstract.txt`. The `type` rule accepts `subscript`, which covers `Array[int]` and `Dictionary[String, int]`. Corpus files cover lambdas, match, inner classes, strings and subscripts.
- [34 commits on master since v6.1.0](https://github.com/PrestonKnopp/tree-sitter-gdscript/compare/v6.1.0...master), none released. They include unicode identifiers, the fix for [#93](https://github.com/PrestonKnopp/tree-sitter-gdscript/issues/93) (`$%"Node"` produces an ERROR node), [#99](https://github.com/PrestonKnopp/tree-sitter-gdscript/pull/99) (`%` in the middle of a node path), indentation scanner rewrites, removal of Godot 3 syntax, and [#98](https://github.com/PrestonKnopp/tree-sitter-gdscript/pull/98), which inlines identifier and expression wrapper nodes. The last two change node shapes.
- GDQuest contributes. Their PRs #83 and #86 were merged in 2026, and [GDScript-formatter's Cargo.toml](https://github.com/GDQuest/GDScript-formatter/blob/main/Cargo.toml) pins `rev = "872e2e96905892c954da4101c74b884d0155f4d8"`, which is current master, with `tree-sitter = "=0.27.0"`.
- Open bugs at the time of writing: [#101](https://github.com/PrestonKnopp/tree-sitter-gdscript/issues/101) (`as` precedence) and [#102](https://github.com/PrestonKnopp/tree-sitter-gdscript/issues/102) (`**` precedence). These affect expression shape, not declarations.
- The external scanner counts a tab as 8 columns of indentation (`src/scanner.c`, `*indent_length += 8`). Godot uses 4. This only matters for mixed tabs and spaces, which Godot rejects anyway. tree-sitter reports columns in bytes, so reported positions are unaffected.
- The gdscript-analyzer project uses tree-sitter-gdscript 6.1.0 as a differential oracle and calls it "single external maintainer, manually synced to Godot" ([KNOWN_DIVERGENCES.md](https://github.com/reactive-ui-toolkit/gdscript-analyzer/blob/main/crates/gdscript-syntax/tests/KNOWN_DIVERGENCES.md)). It reports no divergence on its core corpus.

### gdsyntax

- Repo: [q-rault/gdsyntax](https://github.com/q-rault/gdsyntax), created 2026-11-07. Crate: [gdsyntax](https://crates.io/crates/gdsyntax), 6 versions in 5 days. It belongs to the [gdsuite](https://github.com/q-rault/gdsuite) tools, together with the [gdtidy](https://github.com/q-rault/gdtidy) formatter and linter.
- The README says it is "translated from Godot 4.7's own tokenizer and parser" and that it accepts and rejects what Godot does, with Godot's error messages. [`godot.toml`](https://github.com/q-rault/gdsyntax/blob/main/godot.toml) pins `4.7.2-stable`, and a weekly `godot-sync` CI job fails when a newer Godot release changes the tokenizer, parser or test scripts.
- [`tests/godot_suite.rs`](https://github.com/q-rault/gdsyntax/blob/main/tests/godot_suite.rs) has a `godot_4_7_parser` test. For every one of Godot's 543 non-completion test scripts (I checked that the upstream count at 4.7.2-stable is also 543), it requires a byte-exact round trip. Scripts Godot parses must produce no error, and scripts with `GDTEST_PARSER_ERROR` must produce Godot's first error message. It skips 17 message patterns that need scope tracking ([semantic-errors.txt](https://github.com/q-rault/gdsyntax/blob/main/tests/godot/semantic-errors.txt)). The file's header comment says "for now this covers the tokenizer", but the parser test exists, and the CI and release runs for v0.1.5 passed `cargo test --locked` on 2026-11-11.
- About 8.9k lines of Rust in `src/`. Dependency: `rowan 0.16`. MSRV 1.96, edition 2024.
- GitHub shows its license as NOASSERTION because `LICENSE.md` is a dual-license index file. `LICENSE-MIT`, `LICENSE-APACHE` and the crates.io metadata say MIT OR Apache-2.0.

### gdtoolkit (Python, Lark)

- Repo: [Scony/godot-gdscript-toolkit](https://github.com/Scony/godot-gdscript-toolkit). The last release is 4.5.0 on 2025-10-09, and that is also the last push. Its [CHANGELOG](https://github.com/Scony/godot-gdscript-toolkit/blob/master/CHANGELOG.md) for 4.5.0 adds `@abstract` functions and variadic functions. 4.3.2 added typed dictionaries and multi-statement lambdas.
- [`parser.py`](https://github.com/Scony/godot-gdscript-toolkit/blob/master/gdtoolkit/parser/parser.py) builds a Lark `parser="lalr"` with no error handler, so one syntax error makes the whole file fail.
- No Rust binding exists. Using it means shipping Python next to a Rust binary, or porting [`gdscript.lark`](https://github.com/Scony/godot-gdscript-toolkit/blob/master/gdtoolkit/parser/gdscript.lark) and its custom indenter by hand. If gdarch has to port a grammar by hand, porting Godot's parser (the gdsyntax approach) gives exact behavior for the same effort.

### gdscript-analyzer (gdscript-syntax crate)

- Repo: [reactive-ui-toolkit/gdscript-analyzer](https://github.com/reactive-ui-toolkit/gdscript-analyzer). Its last release, 0.6.1, came out on 2026-07-05, and the last push was 2026-10-26. It calls itself "rust-analyzer / Ruff, for GDScript" and has a hand-written lossless parser, a semantic layer, and a `.tscn`/`.tres` reader (`gdscript-scene`) that types `$Node` and `%Unique` paths.
- [docs.rs for gdscript-syntax](https://docs.rs/gdscript-syntax/latest/gdscript_syntax/) says the crate is not a stable API and points users to `gdscript-ide`.
- It is the only candidate with name resolution and scene awareness, which are close to what architecture rules need. It is also the least proven: 4 stars, about 700 downloads, two contributors.

### Other crates

- [gdparse](https://crates.io/crates/gdparse) is version 0.0.0, published once on 2023-07-17, with no repository link. Not usable.

### Writing our own

- gdsyntax shows that porting Godot's parser to Rust and passing Godot's test suite takes about 8.9k lines. The same approach is open to gdarch: follow `gdscript_parser.cpp`, check against `modules/gdscript/tests/scripts`, and re-sync on each Godot release.
- The cost is the port plus a re-sync on each Godot release. Godot's syntax changes slowly: between 4.6 and 4.7, the parser feature tests gained one file.

## Gaps that affect architecture rules

- **Name resolution.** No parser here resolves `extends Name` against `class_name` globals, finds autoloads (declared in `project.godot`), follows `preload("res://...")` and `load(...)` to files, or links `connect` calls to signal declarations. gdarch builds this itself, except with gdscript-analyzer, whose semantic API is unstable.
- **Node paths.** `$Path`, `%Unique` and `$Path/%Unique` are parsed only as syntax. Checking them against a scene needs the `.tscn` reader from another ticket. tree-sitter-gdscript 6.1.0 has bugs on `$%"Node"` and `%` in the middle of a path. These are fixed on master but not released.
- **Dynamic references.** `load(variable)`, `get_node(str)`, `call("name")` and string-based `connect` targets cannot be resolved by any parser. Rules have to treat them as unknown.
- **Expression precedence.** tree-sitter issues #101 and #102 can produce the wrong tree for `as` and `**` expressions. Rules that only read declarations do not care.

## Open risks

- **Nothing here was run.** I tried to build a small Rust harness that would parse Godot's 543 test scripts with tree-sitter-gdscript 6.1.0, gdsyntax 0.1.5 and gdscript-syntax 0.6.1 and count false errors. The sandbox blocked downloading and building those crates. Every coverage claim above comes from reading grammar files, test corpora and CI results, or from the projects' own claims. Running that harness is the first check for ticket #3.
- **tree-sitter node shapes change between revisions.** Master removed Godot 3 syntax and inlined wrapper nodes after 6.1.0. Queries written against one revision can break on the next. Pin a revision and keep a snapshot test of node kinds.
- **tree-sitter-gdscript has one maintainer.** GDQuest's contributions reduce the risk but do not remove it. The release cadence is slow: 6.0.0 in July 2025, then 6.1.0 in November 2025, then nothing for a year.
- **gdsyntax's track record is one week long.** Its conformance evidence is strong, but it has one author, and the project could stop as fast as it started.
- **tree-sitter needs a C compiler** at build time (`cc` crate). gdarch's cross-compilation targets will need it. GDQuest's formatter already builds release binaries this way.
