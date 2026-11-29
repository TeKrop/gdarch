# How Rust linters lay out their code

Research for [issue #20](https://github.com/TeKrop/gdarch/issues/20), read on 2026-11-15. It builds on [What to learn from broquel](https://github.com/TeKrop/gdarch/blob/research/broquel/research/broquel.md) and [What to learn from gdhealth](https://github.com/TeKrop/gdarch/blob/research/gdhealth/research/gdhealth.md), which cover what those two tools do. This file covers how their code is split.

I read the source through the GitHub API and Codeberg raw URLs at these commits, without cloning, building or running anything:

| Tool | Repository | Commit |
|---|---|---|
| ruff | [astral-sh/ruff](https://github.com/astral-sh/ruff) | [`36b92bb2`](https://github.com/astral-sh/ruff/tree/36b92bb23ebca423672c37501299e06b836a060e) |
| oxlint | [oxc-project/oxc](https://github.com/oxc-project/oxc) | [`42395f22`](https://github.com/oxc-project/oxc/tree/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd) |
| biome | [biomejs/biome](https://github.com/biomejs/biome) | [`f00dd69d`](https://github.com/biomejs/biome/tree/f00dd69d06126ed8a1a269797134143b3e35e07b) |
| clippy | [rust-lang/rust-clippy](https://github.com/rust-lang/rust-clippy) | [`24679922`](https://github.com/rust-lang/rust-clippy/tree/24679922bc232ee53807b9fc0a17dce606b045d0) |
| broquel | [Hebranauta_Floss/gd-broquel](https://codeberg.org/Hebranauta_Floss/gd-broquel) | [`192ebf40`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a) |
| gdhealth | [q-rault/gdhealth](https://github.com/q-rault/gdhealth) | [`92c841a7`](https://github.com/q-rault/gdhealth/tree/92c841a72d5ad61e8689690fd488dea09d2f910b) |

## Answer

Start gdarch as one Cargo package with two crates: a library (`src/lib.rs`) that does all the work and a thin binary (`src/main.rs`) that parses arguments and sets the exit code. Split into a workspace only when a second program needs the library, such as an LSP server or a wasm build. ruff, oxc and biome are workspaces because they ship several programs from shared crates. broquel and gdhealth are single crates, and at gdarch's size that is the right call.

Inside the library, follow the pipeline. Each stage is a module that depends only on the stages before it and on a plain data model at the bottom:

```
main.rs (clap, exit codes)
  └─ lib.rs: check(), update_baseline()
       ├─ discover    files to read, .gdignore-aware
       ├─ script      .gd   -> ScriptFacts    (tree-sitter lives only here)
       ├─ scene       .tscn/.tres -> SceneFacts
       ├─ project     project.godot -> autoloads, uid map
       ├─ graph       resolve names, build edges, SCCs
       ├─ config      gdarch.toml, presets, levels
       ├─ rules       one file per rule + a hand-written list
       ├─ suppress, baseline
       └─ report      text, json
            all of them ─> model (plain types, imports nothing from the crate)
```

Clean Architecture fits in a reduced form. Two parts earn their place: a domain model with no dependencies, and two use cases (`check` and `update_baseline`) as plain functions. Repositories, per-layer DTOs, interactor and presenter objects and dependency-injection containers would be ceremony here. A linter reads files once, computes, and prints. Nothing has to be persisted behind an interface, and nothing changes at runtime.

Two seams have more than one adapter in v1 and get an interface: rules (16 built-ins plus any number of project rules from config) and output formats (text and versioned JSON). The parser seam is real but has one adapter today. Make it a module whose interface returns gdarch-owned types, and add a trait only when a second parser runs next to it. The file system and config loading get no interface, because tests can write a temporary project folder, as gdhealth's tests already do.

## Rust terms this answer depends on

- **Crate.** The unit the Rust compiler builds at once: a library or a binary. Items inside a crate can reference each other freely, cycles included. See [the Rust book, ch. 7.1](https://doc.rust-lang.org/book/ch07-01-packages-and-crates.html).
- **Package.** A folder with one `Cargo.toml`. It may hold one library crate and any number of binary crates. `src/lib.rs` and `src/main.rs` in the same package are two crates, and `main.rs` sees only what the library marks `pub`.
- **Workspace.** Several packages that share one `Cargo.lock` and one `target/` build folder, declared with a `[workspace]` table. See [the Cargo reference on workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html). Cargo [does not allow cycles](https://doc.rust-lang.org/cargo/reference/resolver.html#dev-dependency-cycles) between packages (dev-dependencies aside), so a workspace enforces dependency direction at compile time. Modules inside one crate don't get that check.
- **Module and visibility.** A crate is split into modules (`mod rules;` maps to `src/rules.rs` or `src/rules/mod.rs`). Items are private to their module by default. `pub(crate)` makes an item visible to the whole crate but not to other crates, and `pub` makes it visible to anyone who depends on the crate. See [the Rust reference on visibility](https://doc.rust-lang.org/reference/visibility-and-privacy.html). In a lib plus bin package, `pub` items are what `main.rs` and the tests in `tests/` can call, so `pub` is the library's interface.
- **Trait.** A set of methods a type promises to have, like an interface in other languages.
- **Trait object.** A value of type `Box<dyn Rule>`: a pointer to some type that implements `Rule`, with the concrete type known only at runtime. A `Vec<Box<dyn Rule>>` can hold different rule types in one list. Each call goes through a lookup table, which costs a pointer jump. See [the Rust book, ch. 18.2](https://doc.rust-lang.org/book/ch18-02-trait-objects.html).
- **Enum dispatch.** The other way to hold different rules in one list: an `enum RuleEnum { Cycles(Cycles), Layers(Layers), ... }` with a `match` in each method. The compiler knows every case, so calls can be inlined, but every new rule edits the enum.
- **Macro and codegen.** `declare_x!(...)` macros and `cargo xtask`-style generators write repetitive code, such as the rule enum or the registry, from the rule files. The big linters use both because they have hundreds of rules.

## Per-tool layout

| | Crates or modules | Dependency direction | Parsing and semantic model | Rules | Config | Reporting | How a rule plugs in |
|---|---|---|---|---|---|---|---|
| ruff | Workspace with 55 crate folders under `crates/`, ruff and ty together. | `ruff` (CLI) depends on `ruff_workspace` (config), which depends on `ruff_linter`, which depends on `ruff_python_semantic`, `ruff_python_parser` and `ruff_python_ast`. The parser depends only on the AST and text crates. | `ruff_python_parser` builds the AST. `ruff_python_semantic` builds scopes and bindings and depends on the parser, not on the linter. | `ruff_linter/src/rules/<plugin>/rules/<rule>.rs`, 59 plugin folders. A rule is a struct for the violation message plus a free function. | `ruff_workspace` resolves `pyproject.toml`. `ruff_linter/src/settings` holds the resolved settings the rules read. | `ruff/src/printer.rs` in the CLI crate. | Write the violation struct with `#[derive(ViolationMetadata)]` and `impl Violation`, write the function, add a line in `codes.rs` (`(Pyflakes, "401") => ...`), and call the function from the right checker under `if checker.is_rule_enabled(Rule::X)`. No trait for running rules. The checker walks the AST once and calls each enabled rule by hand. |
| oxlint | Workspace: 46 crate folders under `crates/` plus `apps/oxlint` for the binary. | `apps/oxlint` depends on `oxc_linter`, which depends on `oxc_semantic`, `oxc_parser` and `oxc_ast`. | `oxc_parser` builds the AST in an arena (`oxc_allocator`). `oxc_semantic` builds scopes, symbols and a control-flow graph. | `oxc_linter/src/rules/<plugin>/<rule>.rs`. A rule is a struct that implements the `Rule` trait. | `oxc_linter/src/config`, loaded by `apps/oxlint/src/config_loader.rs`. | `apps/oxlint/src/output_formatter`. | Add the file, write `declare_oxc_lint!` and `impl Rule` (hooks `run` per AST node, `run_once` per file), add a `mod` line in `rules.rs`, and run `cargo lintgen`. That regenerates `RuleEnum`, so dispatch is by enum, not trait object. `import/no-cycle` runs per file in `run_once` and walks that file's loaded modules. |
| biome | Workspace with 106 crate folders, one set per language (`biome_js_parser`, `biome_js_semantic`, `biome_js_analyze`, ...). | `biome_cli` depends on `biome_service` (the workspace that owns files, scanning and the module graph), which depends on each `biome_<lang>_analyze`. Those depend on the shared `biome_analyze` framework, their language's parser and semantic crates, and `biome_module_graph`. | Parsers build a lossless tree on `biome_rowan`. Semantics are per language. `biome_module_graph` holds cross-file imports. | `biome_js_analyze/src/lint/<group>/<rule>.rs`. | `biome_configuration`, with generated rule option types. | `biome_cli/src/reporter`. | Add a file in a group folder. A proc macro, `declare_group_from_fs!`, finds it on the next `cargo check`. The rule implements `Rule` with associated types: a `Query` (the node kind or service it wants), a `State` per finding and `Options`. `noImportCycles` asks for `ResolvedImports` and calls `js_module_sccs` on the module graph. |
| clippy | Workspace: `clippy_lints`, `clippy_utils`, `clippy_config`, `declare_clippy_lint`, plus dev tools. `src/` holds only `driver.rs` and `main.rs`. | The root package depends on `clippy_lints`, which depends on `clippy_utils` and `clippy_config`. | None of its own. rustc parses, resolves names and type-checks. Clippy runs inside the compiler. | `clippy_lints/src/<lint>.rs` or a folder per lint family. | `clippy_config` reads `clippy.toml`. | rustc's diagnostics. | Run `cargo dev new_lint`, write `declare_clippy_lint!` and a `LateLintPass` impl, and `cargo dev update_lints` regenerates most of `lib.rs`. rustc requires `Box<dyn LateLintPass>`, so clippy registers trait objects in `register_lint_passes`. |
| broquel | One crate, 11 top-level modules. `lib.rs` is 16 lines, mostly `mod` declarations, `main.rs` is 366 lines. | `model` imports nothing from the crate. `extract` imports only `model`. `rules` imports `config`, `fingerprint`, `model` and `project`. But `project` and `config` import each other (`config::Scan` one way, `project::Project` the other), and `config` imports `report::Format`. | `extract` runs tree-sitter and returns an owned `Extraction`. Only `extract/*` mentions `tree_sitter`. No file under `rules/`, `project`, `model` or `report` does. | `rules/*.rs`, one file per rule family. | `config/` with YAML loading and span-aware validation. | `report.rs`. | Add a `RuleKind` variant and an arm in the `match` in `rules::check`. Each arm calls a function `(project, rule) -> Vec<Finding>`. |
| gdhealth | One package. `Cargo.toml` declares `[workspace] members = ["."]`, so it is a workspace of itself. 18 `pub mod` in `lib.rs`. | `graph` and `policy` import `cli::CommandOptions`, so the graph can't be built without a CLI argument struct. `parser::extract` imports only `model` and `parser`. | `parser/` wraps gdsyntax. `metrics`, `analysis` and `parser::tokenize` each parse the file again. | `policy.rs` holds the checks. | `config.rs`. | `output/` with `text`, `json`, `dot` and `browser`. | Add a function to `policy.rs` and call it from the policy pass. |

## What to copy and why

**One package, lib plus bin.** broquel and gdhealth show that an architecture linter of this size fits one crate. The lib plus bin split costs one file and gives two things. clap and argument types stay in `main.rs`, so no core module can import them, which is the mistake gdhealth makes with `CommandOptions`. And the library's `pub` items become its interface, which both `main.rs` and integration tests in `tests/` call. Everything else stays `pub(crate)` or private.

**A model module that imports nothing.** broquel's `model.rs` has zero `use` lines. Every other module depends on it, and it depends on nothing. Put file IDs, spans, edges with mechanism and confidence, rule IDs, levels and violations there. This is the one Clean Architecture layer that pays for itself: rule tests can build a project model by hand without parsing anything.

**A parser module that returns owned facts.** broquel's `extract_file(path, source) -> Extraction` is the shape to copy. gdarch's `script::parse(path, source) -> ScriptFacts` returns only gdarch types. The constraints already decided in the map set what `ScriptFacts` must hold:

- Declarations and references that feed the nine edge mechanisms ([#3](https://github.com/TeKrop/gdarch/issues/3)).
- The expressions that `private-member-access` and `signal-by-name` read ([#8](https://github.com/TeKrop/gdarch/issues/8)).
- Comment, string and identifier spans for every line, because project rules match against `raw`, `code` or `identifiers` views built from the parse tree ([#11](https://github.com/TeKrop/gdarch/issues/11)).
- Parse errors, so the run carries on with a warning, as gdhealth does.

Abstracting the syntax tree itself would be a mistake. tree-sitter gives untyped nodes with string kinds, gdsyntax gives typed rowan nodes, and a common tree interface would be as large as both. The facts are the deep interface: small output, all the tree walking behind it.

**No parser trait in v1.** With one adapter, a `trait Parser` is a guess about what the second adapter needs. Add it when gdsyntax runs next to tree-sitter, for example in a differential test that compares `ScriptFacts` from both on Godot's test scripts, as [#10](https://github.com/TeKrop/gdarch/issues/10) did for errors. Until then, the swap stays possible because nothing outside `script/` sees a tree-sitter type. A single crate can't enforce that by itself, because any module can `use tree_sitter`. clippy can: list `tree_sitter::Node` and `tree_sitter::Tree` under [`disallowed-types`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/book/src/lint_configuration.md#disallowed-types) in `clippy.toml`, and allow the lint only in the adapter file.

**Rules behind a trait, held as trait objects, with a hand-written list.** Project rules are built from config at runtime, any number of them from one `[[forbid]]` kind. That needs a runtime list of rule instances, and `Vec<Box<dyn Rule>>` is the plain way to hold built-ins and project rules in one list. Enum dispatch, as oxc does, would mean a codegen step for 16 rules. The cost of a trait object is one indirect call per rule per run, which doesn't matter here. ruff and oxc run rules per AST node across millions of nodes. gdarch's rules run once over facts that are already extracted.

A small interface that covers every rule family:

```rust
pub(crate) trait Rule {
    fn meta(&self) -> &RuleMeta;            // id, default level, sources, docs
    fn check(&self, project: &Project, out: &mut Vec<Violation>);
}
```

`Project` is the analyzed model: graph, script facts, scene facts and signal flows. Each rule reads the part it needs. Graph rules read the graph, node access rules read a script plus the scenes that attach it. biome's `Query` associated type and oxc's per-node hooks exist to share one tree walk across hundreds of rules, and gdarch has neither the rule count nor a tree walk at rule time. This is a proposal for the open map item "what unit a rule sees", not a decision.

The registry is a function that returns the built-in rules in a fixed order:

```rust
pub(crate) fn builtin() -> Vec<Box<dyn Rule>> {
    vec![Box::new(cycles::Cycles), Box::new(layers::Layers::default()), /* ... */]
}
```

Adding a rule means a new file under `rules/`, a `mod` line and one entry in that list, which matches the map's "a Rust module plus a registry entry". Every big linter generates this list (`map_codes` in ruff, `cargo lintgen` in oxc, `declare_group_from_fs!` in biome, `cargo dev update_lints` in clippy) because it has hundreds of rules. At 16, codegen adds a build step to save a few lines. A unit test that checks every rule ID is unique, kebab-case and documented catches a forgotten or duplicated entry.

**Output formats behind a small interface.** Text and JSON are two real adapters over the same `Report`. One function per format, `fn write(report: &Report, out: &mut dyn Write)`, is enough. ruff, oxlint and biome all keep reporters out of the rule crates, next to the CLI.

**Whole-graph rules see the whole graph.** oxc's `import/no-cycle` runs per file and walks outward from it. biome's `noImportCycles` asks for the strongly connected components (SCCs) of the module graph from `js_module_sccs`, which [`#[salsa::tracked]`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_module_graph/src/db/queries/js_scc.rs#L38-L39) caches, so they are computed once per graph version and reported per file. gdarch's graph module should compute SCCs once, as biome and gdhealth do, and the cycle rule reads them.

## Clean Architecture for a batch linter

| Part | Verdict | Why |
|---|---|---|
| Entities (domain model) | Keep, as `model.rs`. | Plain data that every stage shares. No dependencies makes it trivial to build in tests. |
| Use cases | Keep, as two `pub fn` in `lib.rs`: `check(root, config) -> Report` and `update_baseline(...)`. | They are the library's interface. Golden tests and `main.rs` call the same functions. |
| Interface adapters | Keep the inbound readers (`script`, `scene`, `project`) and the outbound formatters (`report`). | Each turns an outside format into model types or back. That's the job of an adapter. |
| Frameworks and drivers | Keep at the edge: clap in `main.rs`, `std::fs` in `discover` and the readers. | Nothing inside the pipeline needs to know where bytes came from. |
| Repository interfaces for files and config | Skip. | One adapter each. A temporary folder in tests replaces a fake, as gdhealth's `tests/smoke.rs` does. |
| DTOs and mapping between layers | Skip. | The model types cross every stage unchanged. Mapping would copy the same fields twice. |
| Interactor, presenter and request objects | Skip. | A function with arguments does the same job. |
| Dependency-injection container | Skip. | The registry list and function arguments are the wiring. |
| One crate per layer | Skip for v1. | Cargo would enforce direction, but the cost is a `Cargo.toml` per layer and slower edits across crates. The clippy guard covers the parser, and module imports stay reviewable at this size. |
| DDD bounded contexts and aggregates | Skip. | gdarch has one context. The DDD piece worth keeping is the shared vocabulary in `GLOSSARY.md`, which exists. |

The pipeline order is the dependency order. Stages run in a fixed order once per run, with no long-lived state. So a module structure that follows the pipeline gives what Clean Architecture's dependency rule asks for, with fewer types.

## When to become a workspace

Split a crate out when one of these happens:

- A second program needs the library: an LSP server, a wasm build for the docs site, or an editor plugin. All three are out of scope for v1. This is why ruff (`ruff_server`, `ruff_wasm`), oxc (`oxc_language_server`, `oxc_napi`) and biome (`biome_lsp`, `biome_wasm`) are workspaces.
- A part is worth publishing alone, such as a `.tscn` reader.
- Incremental builds get slow enough to hurt, since Cargo can rebuild and cache each crate on its own.

The module layout above makes each split mechanical. `script`, `scene` and `model` already have no upward imports, so each can become a crate by moving its folder and adding a `Cargo.toml`.

## Sources

ruff (base `https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/`):

- [`crates/ruff_linter/Cargo.toml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/Cargo.toml), [`crates/ruff/Cargo.toml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff/Cargo.toml), [`crates/ruff_workspace/Cargo.toml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_workspace/Cargo.toml), [`crates/ruff_python_semantic/Cargo.toml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_python_semantic/Cargo.toml) and [`crates/ruff_python_parser/Cargo.toml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_python_parser/Cargo.toml) give the dependency direction.
- [`codes.rs#L237-L238`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/codes.rs#L237-L238) is the `#[ruff_macros::map_codes]` table. [L317](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/codes.rs#L317) maps `F401`.
- [`rules/pyflakes/rules/unused_variable.rs#L56-L66`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/rules/pyflakes/rules/unused_variable.rs#L56-L66) is the violation struct, and [L259](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/rules/pyflakes/rules/unused_variable.rs#L259) is the rule function.
- [`checkers/ast/analyze/deferred_scopes.rs#L184-L185`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/checkers/ast/analyze/deferred_scopes.rs#L184-L185) calls it under `is_rule_enabled`.
- [`linter.rs#L121`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_linter/src/linter.rs#L121) is `check_path`, which runs the token, AST, import and physical-line checkers in turn.

oxc (base `https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/`):

- [`crates/oxc_linter/Cargo.toml`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_linter/Cargo.toml), [`apps/oxlint/Cargo.toml`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/apps/oxlint/Cargo.toml) and [`crates/oxc_semantic/Cargo.toml`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_semantic/Cargo.toml).
- [`rule.rs#L19-L61`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_linter/src/rule.rs#L19-L61) is the `Rule` trait with `from_configuration`, `run`, `run_once` and `should_run`.
- [`rules.rs#L1-L4`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_linter/src/rules.rs#L1-L4) says to add a `mod` line and run `cargo lintgen`. [`generated/rules_enum.rs#L895`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_linter/src/generated/rules_enum.rs#L895) is `RuleEnum`.
- [`rules/import/no_cycle.rs#L148-L164`](https://github.com/oxc-project/oxc/blob/42395f22d8cc3e4ffb69d5caf1c021f7a4cc5edd/crates/oxc_linter/src/rules/import/no_cycle.rs#L148-L164) is the per-file cycle search.

biome (base `https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/`):

- [`crates/biome_analyze/Cargo.toml`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_analyze/Cargo.toml), [`crates/biome_js_analyze/Cargo.toml`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_js_analyze/Cargo.toml), [`crates/biome_service/Cargo.toml`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_service/Cargo.toml) and [`crates/biome_cli/Cargo.toml`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_cli/Cargo.toml).
- [`biome_analyze/src/rule.rs#L1359-L1381`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_analyze/src/rule.rs#L1359-L1381) is the `Rule` trait with `Query`, `State`, `Signals`, `Options` and `run`.
- [`biome_js_analyze/src/lint/suspicious.rs`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_js_analyze/src/lint/suspicious.rs) says a new file is found by `cargo check` through `declare_group_from_fs`.
- [`lint/suspicious/no_import_cycles.rs#L165-L196`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_js_analyze/src/lint/suspicious/no_import_cycles.rs#L165-L196) queries `ResolvedImports` and calls `js_module_sccs`.

clippy (base `https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/`):

- [`Cargo.toml`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/Cargo.toml) and [`clippy_lints/Cargo.toml`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/clippy_lints/Cargo.toml).
- [`clippy_lints/src/lib.rs#L453-L480`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/clippy_lints/src/lib.rs#L453-L480) is `register_lint_passes`, which boxes each pass.
- [`CONTRIBUTING.md#L153`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/CONTRIBUTING.md#L153) says most of `lib.rs` is generated by `cargo dev update_lints`.
- [`clippy_lints/src/disallowed_items.rs#L128-L158`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/clippy_lints/src/disallowed_items.rs#L128-L158) defines `disallowed_types`.

broquel (base `https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/`):

- [`src/lib.rs`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/lib.rs) lists the modules. [`src/model.rs`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/model.rs) has no `use` lines.
- [`src/extract.rs#L80`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/extract.rs#L80) is `extract_file(path, source) -> Extraction`.
- [`src/rules.rs#L50-L68`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/rules.rs#L50-L68) is the `match` on `RuleKind`.
- [`src/project.rs#L14`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/project.rs#L14) imports `config::Scan`, and [`src/config.rs#L21-L22`](https://codeberg.org/Hebranauta_Floss/gd-broquel/src/commit/192ebf400de64023e9d27d8e99098d423be2650a/src/config.rs#L21-L22) imports `project::Project` and `report::Format`.

gdhealth (base `https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/`):

- [`Cargo.toml`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/Cargo.toml) declares `[workspace] members = ["."]`. [`src/lib.rs`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/src/lib.rs) lists 18 public modules.
- [`src/graph.rs#L2`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/src/graph.rs#L2) and [`src/policy.rs#L1`](https://github.com/q-rault/gdhealth/blob/92c841a72d5ad61e8689690fd488dea09d2f910b/src/policy.rs#L1) import `cli::CommandOptions`.

Rust docs: [packages and crates](https://doc.rust-lang.org/book/ch07-01-packages-and-crates.html), [paths and `pub`](https://doc.rust-lang.org/book/ch07-03-paths-for-referring-to-an-item-in-the-module-tree.html), [visibility](https://doc.rust-lang.org/reference/visibility-and-privacy.html), [trait objects](https://doc.rust-lang.org/book/ch18-02-trait-objects.html), [workspaces](https://doc.rust-lang.org/cargo/reference/workspaces.html), [no cycles in the dependency graph](https://doc.rust-lang.org/cargo/reference/resolver.html#dev-dependency-cycles).

## Limits

- Nothing was run. The dependency direction comes from the `[dependencies]` tables in each `Cargo.toml` and from `use crate::` lines, not from `cargo tree`. Dev-dependencies and feature-gated dependencies are not counted.
- For the big linters I read the crates on the lint path (parser, semantic, linter, config, CLI) and one or two rules each, not every crate. Crate counts are folder counts under `crates/` and may include test or tooling crates.
- The oxc HEAD moved while I was reading. Links point at `42395f22`, the commit I listed rules and line numbers from.
- The proposed `Rule` interface and module list are a design proposal for the spec, not something any of the six tools does in this exact form.
