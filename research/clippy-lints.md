# Clippy and architecture-lint advice for Rust projects

Research for [Clippy and architecture-lint advice for Rust projects](https://github.com/TeKrop/gdarch/issues/28), checked on 2026-11-15. The grilling ticket [Extra clippy lints and module-direction checks](https://github.com/TeKrop/gdarch/issues/29) makes the final picks. This file gives it the facts and a starting proposal.

The baseline is the lint table in [Toolchain, lint levels and justfile recipes](https://github.com/TeKrop/gdarch/issues/24), called "the toolchain ticket" below, and the module layout in [Code layers and use cases](https://github.com/TeKrop/gdarch/issues/23), called "the layout ticket". Clippy's groups, the `[lints]` table and "warn in the manifest, deny in CI" are explained in the [earlier tooling research](https://github.com/TeKrop/gdarch/blob/research/rust-tooling/research/rust-tooling.md) and are not repeated here.

Sources read:

- michaelalber's [rust-architecture-checklist](https://github.com/michaelalber/ai-toolkit/tree/main/skills/rust-architecture-checklist) skill: `SKILL.md`, `references/clippy-configuration.md`, `references/operating-guide.md` and `references/review-checklist.md`. Last commit 2026-11-13. The files mark their own code blocks `<AI-Generated START>`.
- The `[lints]` tables and `clippy.toml` files of ruff, uv, oxc, biome and just, from each default branch on 2026-11-15.
- Clippy's lint list for [Rust 1.100.0](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html), the clippy book's [configuration](https://doc.rust-lang.org/clippy/configuration.html) and [lint configuration](https://doc.rust-lang.org/clippy/lint_configuration.html) pages, the clippy [CHANGELOG](https://github.com/rust-lang/rust-clippy/blob/master/CHANGELOG.md), and rustc's [allowed-by-default lints](https://doc.rust-lang.org/rustc/lints/listing/allowed-by-default.html).
- The READMEs and crates.io data of cargo-modules, cargo-pup, layered-crate, rust_arkitect, archaven and ArchUnitRust.

## Answer in short

- Add four lints: `unreachable_pub` (rustc), and `self_named_module_files`, `panic` and `iter_over_hash_type` (clippy). Add `allow-panic-in-tests = true` to `clippy.toml`.
- Delete `module_name_repetitions = "allow"` from the table. Clippy moved that lint out of `pedantic` in Rust 1.84, so the line does nothing.
- Keep every `clippy.toml` threshold at its default. The lints they tune are either already allowed in gdarch or, in the case of `cognitive_complexity`, disowned by clippy's own docs.
- Skip `indexing_slicing`, `redundant_pub_crate`, whole `nursery`, `missing_debug_implementations` and the other suggestions listed below.
- No published tool enforces gdarch's module directions at an acceptable cost. Grow the gdsyntax guard test from the layout ticket into a small allow table of which module may name which. It needs no new dependency.

## Lints to add or change

Each verdict is a proposal for the grilling ticket. "Day one" means it goes in the first `Cargo.toml`. With no code written yet, a lint that turns on now costs nothing to fix.

| Change | Problem it catches | Who recommends it | Verdict |
|---|---|---|---|
| `[lints.rust] unreachable_pub = "warn"` | A `pub` item that no other crate can reach | ruff, uv (warn), just (deny) | Day one |
| `self_named_module_files = "warn"` | Mixing `foo.rs` and `foo/mod.rs` module layouts | oxc | Day one |
| `panic = "warn"` plus `allow-panic-in-tests = true` | A `panic!` call outside tests | michaelalber | Day one |
| `iter_over_hash_type = "warn"` | A `for` loop over a `HashMap` or `HashSet`, whose order changes between runs | ruff | Day one |
| Delete `module_name_repetitions = "allow"` | Nothing. The line has had no effect since Rust 1.84. | clippy CHANGELOG | Day one |
| `[lints.rust] missing_docs = "warn"` | A public library item with no doc comment | michaelalber (at deny) | Later, before the first crates.io publish |
| `disallowed-methods` for `std::fs` | File access outside the modules that should do I/O | ruff, uv | Later, once [Speed targets and a cache-ready pipeline](https://github.com/TeKrop/gdarch/issues/27) settles which modules read files |

### `unreachable_pub`

This is a compiler lint, not a clippy one. In Rust, `pub` on an item only means "public" if every module around it is public too. An item marked `pub` inside a private module is only visible inside the crate, whatever the keyword says. `unreachable_pub` flags those items and suggests `pub(crate)`, which says what is true. rustc's docs say the lint is allow-by-default only because old code would trip it, and that "eventually it is desired for this to become warn-by-default".

It fits gdarch's layout. `lib.rs` declares the stage modules private (`mod graph;`, not `pub mod graph;`) and re-exports only `check`, `update_baseline` and the types they need. Everything else is `pub(crate)`, the way the layout ticket already writes `pub(crate) trait Rule`. The lint then keeps the visible library surface equal to that short list. A stray `pub` gets flagged before anyone turns it into API by making a module public.

A side effect, tested on rustc 1.98: rustc's `dead_code` lint does flag an unused `pub fn` inside a private module, but not one inside a `pub mod`. So keeping modules private, which this lint pushes towards, also keeps dead code visible.

Don't add clippy's `redundant_pub_crate` next to it. That nursery lint asks for the opposite (plain `pub` inside private modules), and the two fight. The open clippy issue is [redundant_pub_crate conflicts with rustc::unreachable_pub](https://github.com/rust-lang/rust-clippy/issues/5369).

### `self_named_module_files`

A module with submodules can live in `src/rules/mod.rs` or in `src/rules.rs` next to a `src/rules/` folder. Both work. Clippy has two restriction lints that each ban one style. `mod_module_files` bans `mod.rs`. `self_named_module_files` bans `foo.rs` next to `foo/` and so requires `mod.rs`. They contradict each other, which is one reason clippy says never to enable `restriction` as a whole.

The layout ticket already chose `mod.rs`: `src/rules/mod.rs` holds the trait, the macro and the registry. `self_named_module_files` keeps every folder module on that style. oxc picks the same lint, with the comment "I like `mod.rs` files for better fuzzy searches on module entries."

### `panic` and `allow-panic-in-tests`

The toolchain ticket turned on `unwrap_used`, `expect_used`, `todo` and `unimplemented` because "a panic on a user's broken file is a bug, not a report". A direct `panic!("...")` call is the one plain panic macro that set misses. The `panic` lint covers it. `allow-panic-in-tests = true` in `clippy.toml` lets tests keep using it, which matches the `allow-unwrap-in-tests` and `allow-expect-in-tests` settings the toolchain ticket already has. The lint does not cover `assert!` or `unreachable!`, which stay allowed.

michaelalber's file recommends it at deny. None of ruff, uv, oxc, biome or just turns it on.

### `iter_over_hash_type`

A `HashMap` returns its entries in a different order on each run. gdarch's output goes into insta snapshots and a baseline file, so an unordered loop that feeds the report can make a test fail at random. This restriction lint flags `for` loops over `HashMap` and `HashSet`. It doesn't see `.iter().map(...)` chains, so the report should still sort violations before writing them. ruff turns it on.

### Delete `module_name_repetitions = "allow"`

Clippy moved `module_name_repetitions` from `pedantic` to `restriction` in Rust 1.84 (CHANGELOG, "Move `module_name_repetitions` to `restriction` (from `pedantic`)"). The 1.100.0 lint list confirms it is in `restriction`. `pedantic` no longer turns it on, so allowing it does nothing. ruff and uv still carry the same leftover line.

The other exceptions in the toolchain ticket's table are still in `pedantic` in 1.100.0: `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc`, `too_many_lines` and `similar_names`. `multiple_crate_versions` is still in `cargo`. Those lines all do something.

### `missing_docs`, later

This rustc lint flags any item a user of the library can reach that has no `///` comment. It also needs a `//!` comment at the top of `lib.rs`. With private modules, that is two functions and the few types they take and return, so it costs little. But the layout ticket leaves the signature of `check` to the suppression and baseline work, and the library has no outside users until crates.io publishes it and docs.rs builds its page. Turn it on just before the first publish.

### `disallowed-methods` for `std::fs`, later

The earlier research already covers banning `std::fs` calls through `clippy.toml`. ruff bans them in its type-checker crates, and uv bans all of `std::fs` in favour of the `fs-err` crate. For gdarch, the ban would keep file reads in the modules that should do I/O, with a module-level `#![expect(clippy::disallowed_methods, reason = "...")]` in each. Which modules those are depends on [Speed targets and a cache-ready pipeline](https://github.com/TeKrop/gdarch/issues/27), which wants per-file facts to be a pure function of the file's bytes. Decide the list after that ticket.

## Already covered by the baseline

These came up in the ticket or in the guides. They need no change.

- `wildcard_imports` and `enum_glob_use` are in `pedantic`, so gdarch already warns on `use crate::model::*`. `use super::*` in a test module stays allowed by default. oxc and just allow `wildcard_imports`. gdarch should keep it, because explicit imports make the module-direction test below easier to read.
- `missing_panics_doc` and `missing_errors_doc` stay allowed, as the toolchain ticket decided. They ask for `# Panics` and `# Errors` sections on public functions, and gdarch's library has no outside readers.
- `ignore_without_reason` is in `pedantic` since Rust 1.88. It flags a `#[ignore]` test with no reason string, which matches gdarch's rule that every suppression gives a reason.
- `large_enum_variant`, `too_many_arguments` and `type_complexity` are on by default. michaelalber lists them as extras to enable, but nothing needs to change.

## Thresholds in `clippy.toml`

A threshold only matters when its lint is on. gdarch should keep all four at their defaults.

| Setting | Default | michaelalber | Reference projects | Verdict |
|---|---|---|---|---|
| `too-many-lines-threshold` | 100 | 60 | none set it | No. The toolchain ticket allows `too_many_lines`, so the setting would do nothing. |
| `cognitive-complexity-threshold` | 25 | 15 | just sets 1337, which turns the lint off in practice | No. The lint is off, see below. |
| `too-many-arguments-threshold` | 7 | 7 | none set it. uv, oxc and just allow the lint. | Keep the default. Writing 7 changes nothing. |
| `type-complexity-threshold` | 250 | not set | none set it. just allows the lint. | Keep the default. |

`cognitive_complexity` deserves a note. Clippy moved it to `restriction` in Rust 1.91. Its own page now reads "We used to think it measured how hard a method is to understand", and says it stays in `restriction` "so as to not mislead users into using this lint as a measurement tool". It points to `excessive_nesting` and `too_many_lines` instead. `excessive_nesting` is warn-by-default but only fires when `excessive-nesting-threshold` is set, and its default is 0. No reference project sets it. gdarch can skip it until deep nesting shows up in review.

## Lints to skip

| Lint | What it would catch | Who recommends it | Why not |
|---|---|---|---|
| `indexing_slicing` | `v[i]` and `&v[a..b]`, which panic when out of range | michaelalber (deny) | No reference project turns it on, though all of them are parsers. It forces `.get(i)` on every index, including ones a loop bound already checks. gdarch's tests on broken fixtures catch the real cases. |
| `string_slice` | `&s[a..b]` on a `str`, which panics in the middle of a UTF-8 character | nobody surveyed | Clippy's page says "Probably lots of false positives." |
| `redundant_pub_crate` | `pub(crate)` inside a private module | nobody surveyed | It conflicts with `unreachable_pub` (see above). |
| whole `nursery` group | lints still being worked on | michaelalber | Clippy's docs say "**Not** recommended to enable the whole group, but rather cherry-pick." Only oxc does it, and it then allows 13 of them. |
| `missing_debug_implementations` | public types with no `Debug` | michaelalber | gdarch's few public types will derive `Debug` anyway. |
| `arithmetic_side_effects` | every `+`, `-` and `*` that could overflow | michaelalber | It flags every line and column count. gdarch's counts can't get near `usize::MAX`. |
| `clone_on_ref_ptr` | `rc.clone()` instead of `Rc::clone(&rc)` | michaelalber, oxc | gdarch has no planned `Rc` or `Arc`. |
| `error_impl_error` | a type named `Error` that implements `std::error::Error` | oxc | The layout ticket picked one `Error` enum for the library. This lint would reject that name. |
| `dead_code_pub_in_binary` | unused `pub` items in a binary crate | rustc | `main.rs` defines no `pub` items. All of them live in the library. |
| `mod_module_files` | `mod.rs` files | none | It contradicts the `mod.rs` layout the layout ticket chose. |

## Claims in michaelalber's file that don't hold

The file is a starting point, not a reference. These claims contradict clippy's docs or gdarch's decisions.

- `allow-one-letter-params-in-short-closures = true` is not a clippy setting. It isn't in the lint configuration page, and clippy 0.1.98 stops with "unknown field `allow-one-letter-params-in-short-closures`" when it reads it. Copying the file's `clippy.toml` as-is breaks every clippy run.
- `min-ident-chars-threshold = 3` is described as "Minimum characters for a type name abbreviation". It actually sets the shortest allowed name for the `min_ident_chars` lint, which is in `restriction` and off. The setting does nothing on its own.
- `#![warn(clippy::nursery)]` turns on the whole group, against clippy's advice.
- It sets lints as `#![deny(...)]` attributes in `lib.rs` or `main.rs`. The toolchain ticket keeps them in the `[lints]` table at warn and denies warnings in the `lint` recipe, so a half-finished edit still compiles.
- It files `unwrap_used`, `expect_used`, `panic`, `indexing_slicing` and `arithmetic_side_effects` under "Correctness lints". All five are in `restriction`. Its own note admits this for the first three.
- It lists `large_stack_arrays` and `inefficient_to_string` as performance lints. Both are in `pedantic`. `clone_on_ref_ptr` is in `restriction`.
- It lists `missing_errors_doc`, `missing_panics_doc` and `must_use_candidate` under "Style lints worth enabling". All three are in `pedantic`. Two sections later it allows `missing_errors_doc` and `must_use_candidate`.
- Its override example puts `#[allow(clippy::indexing_slicing)]` on the line after the statement it means to cover. An attribute applies to what comes after it, so it covers the wrong code. gdarch uses `#[expect(..., reason = "...")]` anyway.
- `cargo clippy -- -W clippy::all --help` doesn't list lints. `cargo clippy --explain <lint>` prints one lint's docs, and the lint list page lists them all.
- The review checklist says application crates should use `anyhow`. The layout ticket rejected `anyhow` for a hand-written `Error` enum.

One claim checks out: `arithmetic_side_effects` was renamed from `integer_arithmetic`. The lint page lists it under "Past names".

## Checking module direction

### What needs enforcing

The layout ticket lays out the library as a star. Every module imports `model`, `model` imports nothing from the crate, `rules` also imports `config`, and stages never import each other. `lib.rs` passes each stage's output to the next. Python's import-linter checks this kind of rule with "layers" and "forbidden" contracts. Rust has no tool built in. Inside one crate, any `pub(crate)` item is visible from every module, and visibility syntax can't say "graph may not see scene".

### Tools checked

| Tool | What it does | Latest release | Fit for gdarch |
|---|---|---|---|
| [cargo-modules](https://github.com/regexident/cargo-modules) | Prints a crate's module tree and its internal dependency graph. `dependencies --acyclic` fails if the graph has a cycle. `orphans --deny` fails on `.rs` files no `mod` line loads. | 0.28.0 (2026-10-18), 1285 stars | No for CI. It checks for cycles, not direction. If `scene` imported `script`, there would be no cycle and it would pass. `orphans` overlaps with the layout ticket's test that every file in `src/rules/` is in the registry. It is still handy to draw the graph by hand. |
| [cargo-pup](https://github.com/datadog/cargo-pup) | ArchUnit-style rules ("module X must not depend on Y", function length, naming) in a `pup.ron` file | 0.1.9 (2026-10-28), 69 stars | No. Its README says "you must use this nightly toolchain", a fixed `nightly-2026-01-22` with `rustc-dev`. The toolchain ticket pins stable 1.100.0. |
| [layered-crate](https://github.com/Pistonite/layered-crate) | A `Layerfile.toml` lists each top-level module's allowed dependencies. The tool rebuilds each layer as a separate crate and lets the compiler find violations. | 0.4.6 (2026-07-12), 2 stars | No. Its README says `pub(crate)` items used across layers fail, and that macros cause "nasty errors". gdarch has `pub(crate) trait Rule` and `declare_rule!`. |
| [rust_arkitect](https://github.com/pfazzi/rust_arkitect) | A test-time DSL: `rules_for_module(...).it_may_depend_on(...)` | 0.3.7 (2025-01-25), 30 stars | No. No release in almost two years. |
| [archaven](https://github.com/mtanasiewicz/rust-archaven) | A test-time rule set. Parses every file with `syn` and records `use crate::...`, inline `crate::...`, `self::...` and `super::...` paths. | 1.1.0 (2026-06-04), 4 stars | Not yet. It is closest to what gdarch needs, but it is six months old with one maintainer. It also adds a dev-dependency for about thirty lines of test. |
| [ArchUnitRust](https://github.com/LukasNiessen/ArchUnitRust) (`archunit`) | File, layer and cycle rules, run with `cargo test` | 0.0.2 (2026-09-30), 59 stars | No. Version 0.0.2, and its extraction is "syntax-based: it does not expand macros". |

### A `cargo test` instead

The layout ticket already plans a test that reads every file under `src/` and fails if `gdsyntax` appears outside `src/script/`. The same test can carry a short allow table:

```rust
// Which top-level modules each module may name. lib.rs and main.rs are exempt.
const ALLOWED: &[(&str, &[&str])] = &[
    ("model", &[]),
    ("rules", &["model", "config"]),
    // every other module: &["model"]
];
```

For each file under `src/<module>/` or `src/<module>.rs`, the test finds every `crate::<name>` in the text and fails if `<name>` is a top-level module that isn't on that module's list. It runs in `cargo test` like any other test, so it needs no just recipe and no tool in `[package.metadata.bin]`.

Its limits, and how to close them:

- It must match `crate::<name>` anywhere in the file, not only on `use` lines. Rust lets code write `crate::graph::resolve(...)` inline, and a `pub use` re-export also counts.
- A grouped import such as `use crate::{model, graph};` hides `graph` from a plain search. The simplest fix is for the test to fail on `crate::{` and ask for one `use` line per module.
- `super::` in a file directly under a top-level module points at the crate root, so `super::graph` gets around the check. The test can reject `super::` paths that leave the module's own folder, or reject `super::super::` outright. Test modules' `use super::*` stays legal.
- Macro bodies pass through, because the test reads text, not expanded code. `declare_rule!` lives in `rules` and only names `model` types, so that is fine for now.
- It reads source as text, so a comment that mentions `crate::graph` fails the test. That is rare, and easy to reword.

Cost: about forty lines of test code next to the gdsyntax check, written at build step 2 of the layout ticket. If the rules grow past one table, archaven is the tool to look at again.

## Sources

- Clippy lint pages, Rust 1.100.0: [the `redundant_pub_crate` and `unreachable_pub` conflict issue](https://github.com/rust-lang/rust-clippy/issues/5369), [`self_named_module_files`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#self_named_module_files), [`mod_module_files`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#mod_module_files), [`panic`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#panic), [`iter_over_hash_type`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#iter_over_hash_type), [`module_name_repetitions`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#module_name_repetitions), [`cognitive_complexity`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#cognitive_complexity), [`excessive_nesting`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#excessive_nesting), [`indexing_slicing`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#indexing_slicing), [`string_slice`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#string_slice), [`redundant_pub_crate`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#redundant_pub_crate), [`wildcard_imports`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#wildcard_imports), [`ignore_without_reason`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#ignore_without_reason), [`error_impl_error`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#error_impl_error), [`arithmetic_side_effects`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#arithmetic_side_effects), [`disallowed_methods`](https://rust-lang.github.io/rust-clippy/rust-1.100.0/index.html#disallowed_methods).
- Clippy book: [configuration](https://doc.rust-lang.org/clippy/configuration.html) ("The configuration file is unstable"), [lint configuration](https://doc.rust-lang.org/clippy/lint_configuration.html) for every threshold default and `allow-panic-in-tests`.
- [Clippy CHANGELOG](https://github.com/rust-lang/rust-clippy/blob/master/CHANGELOG.md): `module_name_repetitions` moved to `restriction` in 1.84, `cognitive_complexity` in 1.91.
- rustc [allowed-by-default lints](https://doc.rust-lang.org/rustc/lints/listing/allowed-by-default.html): `unreachable_pub`, `missing_docs`, `dead_code_pub_in_binary`.
- Lint tables and `clippy.toml`: [ruff](https://github.com/astral-sh/ruff/blob/main/Cargo.toml), [uv](https://github.com/astral-sh/uv/blob/main/Cargo.toml), [oxc](https://github.com/oxc-project/oxc/blob/main/Cargo.toml) and its [`.clippy.toml`](https://github.com/oxc-project/oxc/blob/main/.clippy.toml), [biome](https://github.com/biomejs/biome/blob/main/Cargo.toml), [just](https://github.com/casey/just/blob/master/Cargo.toml) and its [`clippy.toml`](https://github.com/casey/just/blob/master/clippy.toml).
- [michaelalber's clippy configuration](https://github.com/michaelalber/ai-toolkit/blob/main/skills/rust-architecture-checklist/references/clippy-configuration.md) and [review checklist](https://github.com/michaelalber/ai-toolkit/blob/main/skills/rust-architecture-checklist/references/review-checklist.md).
- Release dates and star counts from the crates.io and GitHub APIs on 2026-11-15.
- Local checks on rustc and clippy 1.98.1: the unknown `clippy.toml` key error, and `dead_code` on `pub` items in private and public modules.
