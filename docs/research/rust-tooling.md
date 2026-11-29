# Rust toolchain, lints and dev tools for a new CLI

Research for [#21](https://github.com/TeKrop/gdarch/issues/21), checked on 2026-11-15. The grilling ticket [#24](https://github.com/TeKrop/gdarch/issues/24) makes the final picks. This file gives it the facts and a starting proposal.

Reference projects read: ruff, uv, oxc (oxlint), biome, just, ripgrep. Justfiles also read from eza, hickory-dns, rolldown and difftastic, plus the user's own teklondike and overfast-api justfiles. Config files were read from each repo's default branch on 2026-11-15.

## Answer in short

- Rust stable is **1.100.0**, released 2026-11-12. The newest stable edition is **2024**, stable since Rust 1.85. No official source announces a 2027 edition yet.
- Pin the compiler with `rust-toolchain.toml` (`channel = "1.100.0"`) and declare `edition = "2024"` and `rust-version = "1.100"` in `Cargo.toml`.
- "Clippy at max level" in practice means the default groups plus `pedantic` at warn, a hand-picked list of `restriction` lints, and a few `nursery` lints. Clippy's docs say not to enable `restriction` or `nursery` as a whole. None of the reference projects enables `restriction` wholesale. Only oxc enables `nursery` and `cargo` wholesale.
- Day one needs rustfmt, clippy with a `[lints]` table, `cargo test` with insta snapshots, cargo-deny, typos and just. nextest, cargo-llvm-cov, cargo-shear and a TOML formatter can wait.

## Toolchain and edition

### What is current

| Item | Value | Source |
|---|---|---|
| Stable Rust | 1.100.0 (2026-11-12) | rust-lang.org home page shows "Version 1.100.0", blog post "Announcing Rust 1.100.0" |
| Previous | 1.99.0 (2026-10-01), 1.99.1 (2026-10-15) | Rust blog |
| Edition | 2024, stable since 1.85.0 (2025-02-20) | Rust blog, "Announcing Rust 1.85.0 and Rust 2024" |
| Next edition | None announced. A 2027 edition is only discussed on the internals forum. | Rust blog has no edition post since 1.85 |

What 1.100.0 changes for a new project. The never type `!` is stable. Cargo now warns about unused dependencies through a new `[lints.cargo]` lint. Dependency cooldowns (`registry.global-min-publish-age`) are stable.

The machine this research ran on has rustc 1.98.1, two releases behind. A pinned toolchain file fixes that, as the next section shows.

### rustup, the toolchain installer

rustup installs and switches Rust compilers. Every Rust project uses it. It reads `rust-toolchain.toml` at the repo root, and when `cargo` or `rustc` runs there, rustup installs the pinned version if it is missing. rustup 1.29 deprecated auto-install for rustup's own subcommands, but the Inside Rust post on rustup 1.30 says it keeps auto-install for `cargo` and `rustc` calls.

Precedence, highest first: `cargo +1.99.0 ...` on the command line, the `RUSTUP_TOOLCHAIN` variable, `rustup override`, `rust-toolchain.toml`, then the user's default toolchain.

```toml
# rust-toolchain.toml
[toolchain]
channel = "1.100.0"
profile = "default"   # rustc, cargo, rust-std, rust-docs, rustfmt, clippy
```

The reference projects all pin an exact version. biome and oxc pin `1.100.0`, ruff and uv pin `1.99.0`. A bare `channel = "stable"` would let each contributor and each CI run get a different clippy, and new clippy versions add lints. Pinning means upgrades happen in one commit that fixes the new warnings.

### `edition` and `rust-version` in Cargo.toml

`edition` picks the language rules. `cargo new` writes the newest stable edition, today `2024`. It also sets the default dependency resolver. Edition 2024 defaults to resolver 3, which prefers dependency versions that support your `rust-version`. A virtual workspace (a root `Cargo.toml` with no package) has no edition, so ruff, uv and biome write `resolver` by hand. A single-package gdarch gets resolver 3 for free.

`rust-version` is the minimum supported Rust version (MSRV). Cargo refuses to build on an older compiler with a clear error, `cargo add` picks dependency versions that fit, and clippy reads it as its `msrv` setting so it never suggests an API newer than that version. The Cargo book calls "always the latest Rust" the simplest MSRV policy. For a CLI that users install as a binary, set `rust-version` equal to the pinned toolchain. ruff (`1.97`, pinned `1.99.0`) and uv (`1.97.0`) keep it two releases behind because people build them from source. oxc keeps `1.98.0` against a pinned `1.100.0`.

```toml
[package]
edition = "2024"
rust-version = "1.100"
```

## Lints

### Clippy's groups

Clippy is the Rust linter. It ships with the toolchain (`cargo clippy`). Its lints are sorted into groups.

| Group | Default level | Clippy's advice |
|---|---|---|
| `correctness` | deny | Code that is wrong. Do not allow these. |
| `suspicious` | warn | Probably wrong. Allow locally with a reason. |
| `style` | warn | Idiomatic code. Opinionated, allow freely. |
| `complexity` | warn | Simpler ways to write the same code. |
| `perf` | warn | Faster ways to write the same code. |
| `pedantic` | allow | For power users. "Expect to also use `#[allow]` attributes generously." Clippy itself enables the whole group. |
| `nursery` | allow | Lints "which are buggy or need more work". "**Not** recommended to enable the whole group, but rather cherry-pick." |
| `cargo` | allow | Checks `Cargo.toml` metadata, mostly for publishing to crates.io. |
| `restriction` | allow | Forbids parts of the language. "Should, _emphatically_, not be enabled as a whole. The contained lints may lint against perfectly reasonable code, may not have an alternative suggestion, and may contradict any other lints." Clippy warns if it sees `#![warn(clippy::restriction)]`. |

`clippy::all` is not every lint. It is the five groups that are already on: correctness, suspicious, style, complexity and perf. Writing `all = "warn"` lowers `correctness` from deny to warn, which oxc does. The `just` crate writes `all = "deny"` to turn the warnings into errors instead. gdarch can leave `all` out and keep the defaults.

So "max level" means: keep the default groups, turn on `pedantic`, then hand-pick from `restriction` and `nursery`. Some `restriction` lints contradict each other on purpose (oxc's comment notes `self_named_module_files` and `mod_module_files` are "mutually exclusive"), which is why the group cannot be enabled as a whole.

### How the reference projects set lints

All of them put lints in the `[lints]` table of `Cargo.toml` (`[workspace.lints]` for workspaces), not in `#![warn(...)]` attributes in `main.rs`. Cargo supports this table since Rust 1.74. A group needs `priority = -1` (or lower) so that single-lint lines override it. Cargo passes lower priorities first on the command line, and later flags win. Without a lower priority on the group, cargo does not guarantee the order, and the group can override the exceptions.

```toml
[lints.clippy]
pedantic = { level = "warn", priority = -1 }  # group first
must_use_candidate = "allow"                   # then the exceptions
```

| Project | Groups turned on | Restriction lints picked | Notes |
|---|---|---|---|
| ruff | `pedantic` (warn) | 11, such as `print_stdout`, `print_stderr`, `dbg_macro`, `exit`, `get_unwrap`, `rc_mutex` | 3 nursery lints, such as `redundant_clone`. Allows 18 pedantic lints. |
| uv | `pedantic` (warn) | 10, nearly the same list as ruff | Same team as ruff, same shape. |
| oxc | `all`, `pedantic`, `nursery`, `cargo` (all warn) | about 30, such as `allow_attributes`, `todo`, `unimplemented`, `undocumented_unsafe_blocks`, `clone_on_ref_ptr` | The only project with whole `nursery` and `cargo`. Allows 13 nursery lints and `multiple_crate_versions`. |
| biome | none | Picks about 60 lints one by one from pedantic, restriction and nursery. `allow_attributes = "deny"`. | Opposite style from oxc. Pins each lint by name, with a link to the clippy version it was chosen from. |
| just | `all`, `pedantic` (deny) | `arbitrary_source_item_ordering`, `undocumented_unsafe_blocks` | Every warning is an error from the manifest. |

Excerpts, verbatim from each `Cargo.toml`:

```toml
# ruff
[workspace.lints.clippy]
pedantic = { level = "warn", priority = -2 }
missing_errors_doc = "allow"
must_use_candidate = "allow"
print_stdout = "warn"
dbg_macro = "warn"
redundant_clone = "warn"
```

```toml
# oxc
[workspace.lints.clippy]
all = { level = "warn", priority = -1 }
dbg_macro = "warn"
allow_attributes = "warn"
pedantic = { level = "warn", priority = -1 }
nursery = { level = "warn", priority = -1 }
missing_const_for_fn = "allow"
cargo = { level = "warn", priority = -1 }
multiple_crate_versions = "allow"
```

```toml
# biome
[workspace.lints.clippy]
allow_attributes                  = "deny"
cloned_instead_of_copied          = "warn"
dbg_macro                         = "warn"
needless_continue                 = "warn"
unnested_or_patterns              = "warn"
```

ruff and uv allow the same pedantic lints, among them `must_use_candidate`, `missing_errors_doc`, `missing_panics_doc`, `module_name_repetitions`, `too_many_lines` and `similar_names`. oxc and just also allow `too_many_lines` and `similar_names`, and oxc allows `must_use_candidate`. The doc lints and `must_use_candidate` fire on every `pub` function. gdarch's library (decision [#20](https://github.com/TeKrop/gdarch/issues/20)) has no outside users, so those sections and attributes add little.

Rust's own compiler lints go in `[lints.rust]`. ruff and uv warn on `unsafe_code` and `unreachable_pub`. oxc and biome pick several allowed-by-default rustc lints, such as `unit_bindings`.

### Warn in the manifest, deny in CI

Most projects keep lints at `warn` in `Cargo.toml` and fail CI on any warning. That way a half-finished local edit still compiles, and CI still blocks the merge. Two ways to fail on warnings:

- `cargo clippy --all-targets -- -D warnings`. just and rolldown do this.
- `CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets`, the `build.warnings` cargo setting, stable since Rust 1.97. oxc uses it. It only affects your own packages, never dependencies.

### Restriction lints that fit gdarch

gdarch's own design requires a reason on every suppression. Clippy has the same idea. `allow_attributes` rejects `#[allow(...)]` and pushes you to `#[expect(...)]`, which warns when the lint no longer fires, so stale suppressions get reported. `allow_attributes_without_reason` requires a `reason = "..."`. oxc and biome both turn on `allow_attributes`.

Other restriction lints that two or more reference projects pick: `dbg_macro`, `print_stdout`, `print_stderr`, `exit`, `get_unwrap`, `empty_drop`, `empty_structs_with_brackets`, `rest_pat_in_fully_bound_structs`, `todo`, `unimplemented`. `print_stdout` and `print_stderr` fit a CLI whose output must be testable: all output goes through one writer, and a stray `println!` is flagged.

### A starting `[lints]` table for gdarch

```toml
[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
pedantic = { level = "warn", priority = -1 }
# pedantic lints ruff and uv allow
must_use_candidate = "allow"
missing_errors_doc = "allow"
missing_panics_doc = "allow"
module_name_repetitions = "allow"
too_many_lines = "allow"
similar_names = "allow"
# restriction lints, picked one by one
allow_attributes = "warn"
allow_attributes_without_reason = "warn"
dbg_macro = "warn"
print_stdout = "warn"
print_stderr = "warn"
exit = "warn"
get_unwrap = "warn"
todo = "warn"
unimplemented = "warn"
# nursery lints, picked one by one
redundant_clone = "warn"
```

`unsafe_code = "forbid"` means no `#[allow]` can turn it back on. gdarch parses text and needs no `unsafe`. The `cargo` group can come later, when gdarch publishes to crates.io.

`clippy.toml` holds settings for single lints, such as `disallowed-methods` or `doc-valid-idents`. Clippy's docs call that file unstable. gdarch does not need it on day one. Later it could ban `std::fs::read_to_string` outside the file-discovery module, the way ruff bans direct file access in some crates.

## Formatting with rustfmt

rustfmt formats Rust code. It ships with the toolchain (`cargo fmt`), and CI runs `cargo fmt --check`. There is nothing to choose on day one. Every reference project keeps the defaults or changes one or two things.

| Project | rustfmt.toml |
|---|---|
| ruff, uv | `edition = "2024"`, `style_edition = "2024"` |
| biome | the same plus `newline_style = "Unix"` |
| oxc | `use_small_heuristics = "Max"`, `use_field_init_shorthand = true`, `reorder_modules`, `merge_derives` |
| ripgrep | `max_width = 79`, `use_small_heuristics = "max"` |
| just | `tab_spaces = 2`, `max_width = 100`, `use_field_init_shorthand`, `use_try_shorthand` |

`style_edition` picks the formatting style independently of the language edition. It defaults to the crate's edition, so writing it out only matters when a project wants it explicit. Options such as `imports_granularity` and `group_imports` are nightly-only. oxc keeps them commented out for that reason. A gdarch `rustfmt.toml` can stay empty, or hold `style_edition = "2024"` to make the choice visible.

## Tests

### `cargo test`

Built in. It runs unit tests (in `src/`), integration tests (in `tests/`) and doctests (code blocks in `///` doc comments). One gotcha: `cargo test --all-targets` skips doctests. Plain `cargo test` runs all three. Decision [#18](https://github.com/TeKrop/gdarch/issues/18) wants tested doc examples, so doctests matter here.

### cargo-nextest

A faster test runner that replaces `cargo test` for unit and integration tests. It runs each test in its own process, so it can run more in parallel, retry flaky tests, mark slow tests, and write JUnit XML for CI. It does not run doctests ("Doctests are currently not supported because of limitations in stable Rust"), so projects that use it also run `cargo test --doc`. ruff, uv and biome use it, with a `.config/nextest.toml` that adds a `ci` profile (`fail-fast = false`, `failure-output = "immediate-final"`). Latest release 0.9.152 (2026-11-13).

Day one: no. A small test suite runs fine on `cargo test`. Add nextest when the suite gets slow.

### insta, snapshot testing

A snapshot test stores the expected output in a file (`.snap`) next to the test, instead of a long string in the test code. When output changes, insta writes the new version to a `.snap.new` file, and `cargo insta review` shows a diff for each one to accept or reject. `cargo insta accept` accepts them all. In CI, insta writes no files (`INSTA_UPDATE=auto` becomes `no` when it detects CI). Macros include `assert_snapshot!` for strings, `assert_debug_snapshot!`, and `assert_json_snapshot!`, `assert_yaml_snapshot!` and `assert_toml_snapshot!` behind features. Redactions replace unstable values such as paths before comparing. `insta-cmd` (listed in insta's docs) snapshots a whole CLI run, its stdout, stderr and exit code. Latest release 1.49.0 (2026-10-03).

ruff, uv, oxc and biome all depend on insta, and ruff also uses insta-cmd. ruff's CI runs `cargo insta test --unreferenced reject --test-runner nextest --disable-nextest-doctest`, then `cargo test --doc`. `--unreferenced reject` fails CI when a `.snap` file belongs to no test, so deleted tests leave no stale files.

Day one: yes. gdarch's output is diagnostics text and JSON. Each rule gets a fixture project and a snapshot of what gdarch reports on it.

### cargo-llvm-cov, coverage

Measures which lines the tests ran, using the compiler's LLVM coverage. It writes HTML (`--html`), lcov (`--lcov --output-path lcov.info`) or Codecov's format, and runs under nextest with `cargo llvm-cov nextest`. It needs the `llvm-tools-preview` rustup component (hickory-dns installs it with `rustup component add llvm-tools-preview`). Branch coverage needs nightly. Latest release 0.9.1 (2026-09-06).

None of ruff, uv, oxc or biome runs it in CI. hickory-dns has `coverage` and `coverage-html` recipes. Day one: no. Add it when someone wants a coverage number.

## Dependency checks

| Tool | Problem it solves | Who uses it | Day one |
|---|---|---|---|
| cargo-deny | One config (`deny.toml`, created by `cargo deny init`) with four checks. `advisories` flags dependencies with a security advisory, unmaintained or yanked, from the RustSec Advisory DB. `licenses` fails on a license you have not allowed. `bans` blocks named crates and duplicate versions. `sources` rejects crates from registries or git repos you do not trust. | ruff, uv, oxc, biome (`cargo deny check bans advisories`) | Yes |
| cargo-audit | Only the advisory check, against the same RustSec database. | hickory-dns | No. cargo-deny already covers it. |
| Cargo's `unused_dependencies` lint | New in Rust 1.100, warn by default. Flags `[dependencies]` no target uses. It never checks `[dev-dependencies]`. | built in | Yes, free |
| cargo-shear | Finds unused dependencies, dev-dependencies included. It reads `cargo metadata` and parses the imports with rust-analyzer's parser, without compiling. `--fix` removes them. | ruff, uv, oxc, rolldown | Later |
| cargo-machete | Also finds unused dependencies, by matching regexes on the source text. cargo-shear's README says this misses some uses. | none of the surveyed | No |
| cargo-udeps | Finds unused dependencies by compiling. Needs nightly. cargo-shear's README says it no longer works with recent cargo. | just, eza | No |

oxc sets `unused_dependencies = "allow"` in its manifest because cargo-shear can ignore dependencies that only feature-gated benchmarks use. A single-crate gdarch has no such case, so the built-in lint is enough at first.

Cargo 1.100 also has dependency cooldowns. `registry.global-min-publish-age = "7 days"` in `.cargo/config.toml` stops `cargo update` from picking a crate version published less than seven days ago, which gives the ecosystem time to catch a malicious release. It is a one-line setting. #24 can decide whether to use it.

## Other checks in CI

| Tool | Problem it solves | Who uses it | Day one |
|---|---|---|---|
| typos | Spell-checks code, comments and docs, with few false positives. Config in `_typos.toml` (`extend-exclude`, `extend-words`). Install with `cargo binstall typos-cli` or the `crate-ci/typos` GitHub Action. Latest 1.52.2 (2026-11-11). | uv (CI job), ruff (pre-commit hook) | Yes |
| taplo | Formats and lints TOML files. Last release 0.10.0 on 2025-05-23, no release since. | none of the surveyed | No |
| tombi | Formats and lints TOML, active (1.11.2 on 2026-11-10). biome runs `tombi format --check` in CI. | biome | Later, when TOML formatting matters |
| `cargo doc` with `RUSTDOCFLAGS='-D warnings'` | Fails on broken doc links and bad doc comments. | oxc (`doc` recipe), biome (`documentation` recipe) | Yes, once rule docs come from doc comments (#18) |
| zizmor, actionlint | Security and syntax checks for GitHub Actions workflows. | zizmor in ruff, uv, oxc, biome. actionlint in ruff. | Belongs to the CI and release ticket |
| CodSpeed | Benchmark tracking in CI. | ruff, uv, oxc, biome | No |

## Installing the tools

Each dev tool above is a cargo subcommand: a binary named `cargo-<name>` on the `PATH`. `cargo install <name>` builds it from source, which takes minutes. `cargo-binstall` downloads a prebuilt binary instead. oxc's `init` recipe runs `cargo binstall watchexec-cli cargo-insta cargo-shear -y`, biome's `install-tools` runs `cargo binstall cargo-insta cargo-deny`. In GitHub Actions, `taiki-e/install-action` installs these tools as prebuilt binaries, and `Swatinem/rust-cache` caches the `target/` directory between runs. Both are for the CI ticket.

## Justfile survey

ruff, uv and ripgrep have no justfile. biome, oxc, just, eza, hickory-dns, rolldown and difftastic have one. Some recipes call cargo aliases defined in `.cargo/config.toml`. oxc's `cargo lint` means `clippy --all-targets --all-features`, and its `cargo ck` means `check --all-features --all-targets --locked`.

| Recipe | What it runs | Seen in |
|---|---|---|
| `_default` or `default` | `just --list -u`, so a bare `just` prints the recipes in file order | biome, oxc, rolldown, eza |
| `fmt` or `format` | `cargo fmt --all`, plus other formatters | biome, oxc, just, hickory-dns |
| `lint` or `clippy` | `cargo clippy --all-targets --all-features -- -D warnings` | biome, oxc, just, rolldown, hickory-dns, eza |
| `check` | `cargo check --all-targets --locked` | oxc, just, eza, hickory-dns |
| `test` | `cargo test`, sometimes with `--no-fail-fast` | all |
| `ready` or `ci` | Runs what CI runs, in order. oxc's `ready` runs `fmt`, `check`, `test`, `lint`, `doc`. biome's ends with `git diff --exit-code` to catch files the generators changed. | biome, oxc, just, hickory-dns (`cleanliness`) |
| `fix` | `cargo clippy --fix --allow-staged --no-deps`, then `fmt` | oxc, rolldown |
| `doc` | `RUSTDOCFLAGS='-D warnings' cargo doc --no-deps` | oxc, just, hickory-dns |
| `init`, `install-tools`, `setup` | `cargo binstall` for the dev tools | oxc, biome, rolldown, hickory-dns, just |
| `coverage` | `cargo llvm-cov` | hickory-dns |
| `audit`, `unused`, `outdated` | `cargo audit`, `cargo udeps`, `cargo outdated` | hickory-dns, just, eza |
| `new-<kind>-rule name` | Generates a new lint rule from a template, then formats | biome, oxc |
| `gen-*` or codegen | Regenerates schemas, docs and rule lists | biome, oxc |
| `watch` | Reruns a command on file change (`cargo watch`, `watchexec`) | just, oxc |

Short aliases are common too: biome and oxc both have `alias r := ready` and `alias f := ...`.

The `new-<kind>-rule` recipes in biome and oxc are worth noting for gdarch. They scaffold a rule file, its tests and its registry entry, which is the contributor workflow still in the map's "Not yet specified" list.

The user's own justfiles (teklondike and overfast-api) use `help` with `just --list --unsorted`, a comment above every recipe, and the names `format`, `check` and `lint`. #24 asks for build, lint, format, check and test. A first gdarch justfile in that style:

```just
# Prints the recipe names and their comments as help.
help:
    @just --list --unsorted

# Builds the debug binary.
build:
    cargo build --locked

# Formats the Rust code.
format:
    cargo fmt --all

# Runs clippy and fails on any warning.
lint:
    CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets --all-features --locked

# Runs unit, integration, snapshot and doc tests.
test:
    cargo test --locked

# Reviews changed insta snapshots one by one.
snapshots:
    cargo insta review

# Checks dependencies for advisories, licenses, bans and sources.
deps:
    cargo deny check

# Runs everything CI runs, without changing files.
check:
    cargo fmt --all --check
    just lint
    just test
    typos
    just deps

# Installs the dev tools as prebuilt binaries.
install-tools:
    cargo binstall cargo-insta cargo-deny typos-cli
```

`check` here plays the role of oxc's and biome's `ready`. CI can call `just check`, or call each recipe as its own job.

## Day-one set

| Tool | Day one | Why |
|---|---|---|
| rustup with `rust-toolchain.toml` pinned to 1.100.0 | Yes | Same compiler and same clippy for everyone and for CI |
| `edition = "2024"`, `rust-version = "1.100"` | Yes | Newest edition. A CLI binary has no reason to support old compilers. |
| rustfmt, defaults | Yes | Ships with the toolchain, nothing to decide |
| clippy, `pedantic` plus picked lints in `[lints]` | Yes | Ships with the toolchain. Turning lints on later means fixing a pile of warnings at once. |
| `cargo test` with insta and insta-cmd | Yes | gdarch's output is the thing to test |
| cargo-deny | Yes | One tool for advisories, licenses and sources |
| typos | Yes | Cheap and catches typos in rule docs |
| just | Yes | One command name per task for the user and for CI |
| Cargo's `unused_dependencies` lint | Yes | Built in, on by default |
| cargo-nextest | Later | When the test suite gets slow |
| cargo-llvm-cov | Later | When someone wants a coverage number |
| cargo-shear | Later | When unused dev-dependencies appear |
| tombi | Later | When TOML formatting matters. Not taplo, which has had no release since 2025-05. |
| cargo-audit, cargo-machete, cargo-udeps | No | cargo-deny and cargo-shear cover them |

## Sources

- [rust-lang.org](https://www.rust-lang.org/) and the [Rust blog](https://blog.rust-lang.org/): 1.100.0 is current. [Announcing Rust 1.100.0](https://blog.rust-lang.org/2026/11/12/Rust-1.100.0/).
- [Inside Rust, rustup 1.30 plans](https://blog.rust-lang.org/inside-rust/2026/07/03/rustup-update-1.30): auto-install kept for `cargo` and `rustc`.
- [rustup overrides](https://rust-lang.github.io/rustup/overrides.html): `rust-toolchain.toml` format and precedence.
- Cargo book: [manifest `[lints]`](https://doc.rust-lang.org/cargo/reference/manifest.html), [rust-version](https://doc.rust-lang.org/cargo/reference/rust-version.html), [resolver](https://doc.rust-lang.org/cargo/reference/resolver.html), [cargo lints](https://doc.rust-lang.org/cargo/reference/lints.html), [config `build.warnings` and `global-min-publish-age`](https://doc.rust-lang.org/cargo/reference/config.html).
- Clippy book: [overview and group table](https://doc.rust-lang.org/clippy/), [lint groups](https://doc.rust-lang.org/stable/clippy/lints.html), [configuration](https://doc.rust-lang.org/clippy/configuration.html), [`msrv` setting](https://doc.rust-lang.org/clippy/lint_configuration.html).
- [nextest](https://nexte.st/), [insta](https://insta.rs/docs/), [cargo-insta CLI](https://insta.rs/docs/cli/), [insta API](https://docs.rs/insta/latest/insta/), [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) and its [advisories config](https://embarkstudios.github.io/cargo-deny/checks/advisories/cfg.html).
- Release dates and activity from the GitHub API on 2026-11-15 for nextest, insta, cargo-llvm-cov, cargo-deny, cargo-audit, cargo-machete, cargo-shear, typos, taplo, tombi, just, cargo-binstall.
- Config files read: `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`, `clippy.toml`, `.config/nextest.toml`, `_typos.toml`, `.cargo/config.toml`, `justfile` and `.github/workflows/*` from [ruff](https://github.com/astral-sh/ruff), [uv](https://github.com/astral-sh/uv), [oxc](https://github.com/oxc-project/oxc), [biome](https://github.com/biomejs/biome), [just](https://github.com/casey/just), [ripgrep](https://github.com/BurntSushi/ripgrep). Justfiles from [eza](https://github.com/eza-community/eza), [hickory-dns](https://github.com/hickory-dns/hickory-dns), [rolldown](https://github.com/rolldown/rolldown), [difftastic](https://github.com/Wilfred/difftastic).
