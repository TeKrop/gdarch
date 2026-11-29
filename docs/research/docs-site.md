# How Rust linters build their documentation sites

Research for [How Rust linters build their documentation sites](https://github.com/TeKrop/gdarch/issues/18), read on 2026-11-15. It feeds [The documentation site](https://github.com/TeKrop/gdarch/issues/19).

I read source, config and workflow files through the GitHub contents API at these commits:

- ruff [`36b92bb2`](https://github.com/astral-sh/ruff/tree/36b92bb23ebca423672c37501299e06b836a060e)
- oxc [`40b81d28`](https://github.com/oxc-project/oxc/tree/40b81d28e152191bc5188b52238e044efc143827) and its website [`5e9a37f0`](https://github.com/oxc-project/oxc-project.github.io/tree/5e9a37f08b85da35fe143c3e985263f9abc03372)
- biome [`f00dd69d`](https://github.com/biomejs/biome/tree/f00dd69d06126ed8a1a269797134143b3e35e07b) and its website [`789c0384`](https://github.com/biomejs/website/tree/789c0384b2466bc2e35fa35f4c6c75a258a06f75). The website pins biome at [`ec3b4b25`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/biome-revision).
- clippy [`24679922`](https://github.com/rust-lang/rust-clippy/tree/24679922bc232ee53807b9fc0a17dce606b045d0)

For the generators I read the docs in their own repos: [VitePress](https://github.com/vuejs/vitepress/tree/main/docs/en) (1.6.4 latest, 2.0.0-alpha.21 next on npm), [mdBook](https://github.com/rust-lang/mdBook/tree/master/guide/src) (v0.5.4), and [Starlight](https://github.com/withastro/starlight/tree/main/docs/src/content/docs) (0.43.1). Build times come from the durations of the last five successful GitHub Actions runs. I built nothing.

## Answer

All four linters share one part of the pattern. The rule's doc comment in Rust is the only source of its prose, and a Rust program reads the rule registry and turns that prose into the site. None of them commits the generated rule pages or checks them for drift in CI. ruff, oxlint and biome generate the pages at build or release time, and clippy renders one HTML page at deploy time. CI drift checks exist only for config schemas, config reference pages and similar files. The generator around the pages varies, and so does the hosting:

| Linter | Generator | Node in the docs build | Host |
|---|---|---|---|
| ruff | MkDocs with Material for MkDocs | No, Python through `uv` | `astral-sh/docs` repo, served by Cloudflare |
| oxlint | VitePress 2.0.0-alpha.20 | Yes, pnpm | Void |
| biome | Astro Starlight 0.42.9 | Yes, pnpm | Netlify |
| clippy | No generator for the lint list. A test fills an askama HTML template. The book uses mdBook. | No | Lint list on GitHub Pages, book on doc.rust-lang.org |

None of the four deploys with `actions/deploy-pages`. Only clippy uses GitHub Pages, and it pushes to a `gh-pages` branch with an SSH deploy key. None of them publishes a JSON Schema for its diagnostic output. Three publish a JSON Schema for their config file.

Recommendation for gdarch:

1. **Use mdBook.** It is one Rust binary with built-in search and an official GitHub Pages starter workflow. It adds no Node, no lockfile and no npm updates to a Rust repo. gdarch's site is small: 16 rule pages, a config reference, a CLI reference, the JSON output format and a few guides. That size needs none of VitePress's or Starlight's components. VitePress is a sound second choice if the site later needs custom Vue components, as oxlint's rule header does.
2. **Put rule docs in doc comments, with structured metadata next to them.** Generate pages with an `xtask` binary that has a check mode. ruff's `cargo dev generate-all --mode check` does this for its schema, though not for its rule pages. Committing the rule pages and checking them in CI goes one step past all four linters. It makes a PR diff show the page change and catches a forgotten regeneration.
3. **Copy biome's rule sources.** Each biome rule declares `sources: &[RuleSource::Eslint("no-debugger").same()]` or `.inspired()`, and the page renders "Same as" or "Inspired from". This maps onto the verified and loose sources from [The v1 rule list](https://github.com/TeKrop/gdarch/issues/8). Render the sources on each rule page and on one sources page.
4. **Test the examples in rule docs.** biome's `rules_check` runs every ` ```js,expect_diagnostic ` block and fails if it doesn't produce exactly one diagnostic. gdarch can do the same with ` ```gdscript,expect_diagnostic ` blocks.
5. **Generate both schemas with `schemars`, commit them, and check them in a test.** ruff does this for its config schema. gdarch should also publish a schema for its JSON output, which none of the four does.
6. **Deploy on a release tag, not on every push to main.** Then each page matches the binary users run, as ruff's and biome's release-triggered deploys do. `actions/deploy-pages` replaces the whole site on each deploy. A schema URL that must stay stable, such as `/schema/output-v1.json`, has to live as a file in the repo, the way biome keeps `src/pages/schemas/<version>/`. Key schema URLs by schema version, not by tool version.
7. **Skip versioned docs for v1.** Only clippy keeps a copy per release. If gdarch needs it later, clippy's `deploy.sh` shows the `gh-pages` branch approach.

## Linter by linter

### ruff

- **Rule pages.** The `ViolationMetadata` derive macro in [`ruff_macros/src/violation_metadata.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_macros/src/violation_metadata.rs) turns the struct's doc comments into `explain()`. It also captures `file!()`, `line!()`, a required status and a required category. [`ruff_dev/src/generate_docs.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_dev/src/generate_docs.rs) iterates `Rule::iter()` and writes `docs/rules/<name>.md`. Each page gets a header with "Added in" and a link to the release tag, a "Related issues" search link, a "View source" link to the exact line, a fix availability note and the rule's options. The macro fails to compile when status or category is missing.
- **Redirects.** `cargo dev generate-rule-redirects` prints a JSON map from rule codes and old names to the current page. [`scripts/generate_mkdocs.py`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/scripts/generate_mkdocs.py) feeds the map into the MkDocs redirects plugin.
- **Config reference and schema.** `cargo dev generate-options` prints the settings page from the options metadata. [`generate_json_schema.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_dev/src/generate_json_schema.rs) writes `ruff.schema.json` with `schemars` (draft 7) from the `Options` type. A unit test runs the same code in check mode, so `cargo test` fails when the committed schema is stale. `RUFF_UPDATE_SCHEMA=1` rewrites it.
- **Sync.** [`generate_all.rs`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/crates/ruff_dev/src/generate_all.rs) has a `Write`, `Check` and `DryRun` mode, and check mode prints a diff of at most 100 lines. The `docs` job in [`ci.yaml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/.github/workflows/ci.yaml) generates the docs, checks their formatting and runs `mkdocs build --strict`, with a 10 minute timeout.
- **JSON output.** `--output-format` accepts `json`, `json-lines`, `sarif` and nine other values. Snapshot tests cover the output. The docs publish no schema for it.
- **Rule pages are not committed.** `generate_mkdocs.py` runs `cargo dev generate-docs` at build time, and `generate_docs` has only a dry-run flag, no check mode.
- **Search and versions.** MkDocs's `search` plugin. There is one version, the latest release.
- **Deploy.** [`publish-docs.yml`](https://github.com/astral-sh/ruff/blob/36b92bb23ebca423672c37501299e06b836a060e/.github/workflows/publish-docs.yml) runs as a `workflow_call` from the release workflow. It builds the site, opens a PR on `astral-sh/docs` with a token from Astral's token service, and merges it with `--admin`. Cloudflare serves the result. Because the job runs inside the release workflow, the runs API showed no separate durations for it.
- **Toolchain.** Python, `uv`, MkDocs, Material for MkDocs and plugins. [Material for MkDocs reaches end of life on 2027-05-05](https://github.com/squidfunk/mkdocs-material/blob/master/README.md), and its authors point users to Zensical. Starting on this stack now means a migration within a year.

### oxlint

- **Rule pages.** The `declare_oxc_lint!` macro in [`oxc_macros/src/declare_oxc_lint.rs`](https://github.com/oxc-project/oxc/blob/40b81d28e152191bc5188b52238e044efc143827/crates/oxc_macros/src/declare_oxc_lint.rs) collects doc comments only when the `ruledocs` feature is on. Normal builds don't carry the text. [`tasks/website_linter/src/rules/doc_page.rs`](https://github.com/oxc-project/oxc/blob/40b81d28e152191bc5188b52238e044efc143827/tasks/website_linter/src/rules/doc_page.rs) writes each page. It starts with YAML frontmatter that holds the rule, category, version, default, fix and upstream URL. Then come a "do not edit" comment and a `<RuleHeader />` Vue component that the site renders. It appends a "Configuration" section built from the rule's `schemars` schema.
- **Config reference and schema.** The same binary has `schema-json`, `schema-markdown`, `schema-markdown-lsp` and `cli` subcommands. The [`justfile`](https://github.com/oxc-project/oxc/blob/40b81d28e152191bc5188b52238e044efc143827/justfile) recipe `website path` runs them all into a website checkout. `just linter-schema-json` writes `npm/oxlint/configuration_schema.json`, which ships in the npm package.
- **Sync.** The site lives in a separate repo. Its [`release.yml`](https://github.com/oxc-project/oxc-project.github.io/blob/5e9a37f08b85da35fe143c3e985263f9abc03372/.github/workflows/release.yml) checks out oxc `main`, deletes the rule pages, runs `just website ..`, and opens a PR. Inside oxc, a [`ci.yml`](https://github.com/oxc-project/oxc/blob/40b81d28e152191bc5188b52238e044efc143827/.github/workflows/ci.yml) job regenerates the lint codegen, `configuration_schema.json`, the TypeScript config types and the timing snapshots, and fails on `git diff --exit-code`. Rule pages are not part of that check.
- **JSON output.** [`output-formats.md`](https://github.com/oxc-project/oxc-project.github.io/blob/5e9a37f08b85da35fe143c3e985263f9abc03372/src/docs/guide/usage/linter/output-formats.md) shows an example of `--format=json` and lists the other formats. The SARIF example points at the OASIS SARIF schema. oxlint publishes no schema of its own for JSON output.
- **Search and versions.** VitePress local search (minisearch), with a custom `_render` that skips `search: false` pages and injects the frontmatter title into generated rule pages. One version.
- **Deploy.** [`void-deploy.yml`](https://github.com/oxc-project/oxc-project.github.io/blob/5e9a37f08b85da35fe143c3e985263f9abc03372/.github/workflows/void-deploy.yml) deploys every push to `main` to Void with OIDC. The last five runs took 650 to 832 seconds. The build fetches a sponsors repo with `degit` first.
- **Toolchain.** Node, pnpm, Vite+, VitePress on a 2.0 alpha, a custom theme, `wrangler`, and about 20 dev dependencies.

### biome

- **Rule pages.** `declare_lint_rule!` holds the doc comment and structured fields: `version`, `name`, `language`, `sources`, `recommended`, `severity`, `fix_kind` ([`no_debugger.rs`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/crates/biome_js_analyze/src/lint/suspicious/no_debugger.rs)). The generator is a Rust crate inside the website repo ([`codegen/`](https://github.com/biomejs/website/tree/789c0384b2466bc2e35fa35f4c6c75a258a06f75/codegen/src)). It depends on biome crates by git revision. [`scripts/update-revision.sh`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/scripts/update-revision.sh) bumps that revision and copies biome's `Cargo.lock`.
- **Rule sources.** Each source is `.same()` or `.inspired()`. [`lintdoc.rs`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/codegen/src/lintdoc.rs) writes "Same as" or "Inspired from" with a link to the upstream rule. [`rules_sources.rs`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/codegen/src/rules_sources.rs) writes a `sources.mdx` page that maps every upstream rule to its biome rule.
- **Tested examples.** [`xtask/rules_check`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/xtask/rules_check/src/lib.rs) parses each rule's docs, runs every code block marked `expect_diagnostic` and checks that it produces exactly one diagnostic. Unmarked blocks must produce none. It also rejects rules with `type Options = ()`. The [`lint_rule_docs.yml`](https://github.com/biomejs/biome/blob/f00dd69d06126ed8a1a269797134143b3e35e07b/.github/workflows/lint_rule_docs.yml) workflow runs it on any PR that touches an analyzer crate.
- **Config schema.** The website serves one schema per release at `/schemas/<version>/schema.json` from files under `src/pages/schemas/`. `https://biomejs.dev/schemas/latest/schema.json` also resolves. On a release, [`schema.yml`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/.github/workflows/schema.yml) runs from a `repository_dispatch`, bumps the revision and opens an auto-merged PR.
- **JSON output.** The generated CLI reference says the `json` and `json-pretty` reporters "are experimental and may change in patch releases". No schema.
- **Search and versions.** Starlight's default Pagefind search. Older major versions and the next major live on separate subdomains, `v1.biomejs.dev` and `next.biomejs.dev`.
- **Deploy.** Netlify, configured in [`netlify.toml`](https://github.com/biomejs/website/blob/789c0384b2466bc2e35fa35f4c6c75a258a06f75/netlify.toml). The build script sets `--max-old-space-size=8192`, an 8 GB Node heap. Translations into eight languages besides English add more work.
- **Toolchain.** Node, pnpm, Astro, Starlight, React, CodeMirror, a WASM build of biome for the playground, and a Rust crate. This is the heaviest of the four.

### clippy

- **Lint list.** `declare_clippy_lint!` doc comments feed `clippy_lints::declared_lints::LINTS`. When `COLLECT_METADATA` is set, [`tests/compile-test.rs`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/tests/compile-test.rs) runs the UI tests, collects each lint's fix applicability from the diagnostics, renders Markdown with `pulldown-cmark`, and fills the askama template [`util/gh-pages/index_template.html`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/util/gh-pages/index_template.html) into one `index.html`. `cargo collect-metadata` is a cargo alias for that test. The page has a client-side keyword search box and filters by group, level, applicability and version.
- **Config reference.** [`book/src/lint_configuration.md`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/book/src/lint_configuration.md) is generated by `cargo bless --test config-metadata`, so a stale page fails the test.
- **Tested page.** [`tests/lint-page.rs`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/tests/lint-page.rs) checks the template for `<label for>` and `id` pairs so screen readers can name the controls.
- **Versions.** [`deploy.yml`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/.github/workflows/deploy.yml) runs on pushes to `main` and `beta` and on `rust-1.**` tags. [`.github/deploy.sh`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/.github/deploy.sh) copies the page to `master/` and `main/`. On a tag, it also copies to `<tag>/` and points the `stable` symlink there. `util/versions.py` writes a version index. The `gh-pages` branch holds about 80 versions, from `rust-1.29.0` to `rust-1.100.0`. The last five deploys took 129 to 173 seconds, including the test compile.
- **Book.** [`book/book.toml`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/book/book.toml) configures mdBook with search tuning and an edit link. [`remark.yml`](https://github.com/rust-lang/rust-clippy/blob/24679922bc232ee53807b9fc0a17dce606b045d0/.github/workflows/remark.yml) downloads the mdBook release binary, lints Markdown, runs rust-lang's link checker and builds the book in 43 to 56 seconds. It doesn't deploy. Rust's bootstrap builds the book from `src/tools/clippy/book` and serves it at `doc.rust-lang.org/clippy`.
- **JSON output.** Clippy emits rustc's diagnostics through `cargo clippy --message-format=json`. rustc documents the format in prose in [`src/doc/rustc/src/json.md`](https://github.com/rust-lang/rust/blob/main/src/doc/rustc/src/json.md). It has no JSON Schema and tells readers that new fields and enum values may appear.

## Generators compared

| | mdBook | VitePress | Starlight |
|---|---|---|---|
| Toolchain added to a Rust repo | One binary. Download the release tarball, or `cargo install mdbook --locked` ([CI guide](https://github.com/rust-lang/mdBook/blob/master/guide/src/continuous-integration.md)). | Node 22 or later, a package manager and a lockfile ([getting started](https://github.com/vuejs/vitepress/blob/main/docs/en/guide/getting-started.md)). | Node, Astro and a lockfile. The Astro action defaults to Node 24 ([Astro deploy guide](https://github.com/withastro/docs/blob/main/src/content/docs/en/guides/deploy/github.mdx)). |
| Search | Built in, tunable in `book.toml`. | Local search with minisearch, or Algolia ([search docs](https://github.com/vuejs/vitepress/blob/main/docs/en/reference/default-theme-search.md)). | Pagefind by default, no config ([site search](https://github.com/withastro/starlight/blob/main/docs/src/content/docs/guides/site-search.mdx)). |
| Versioned docs | None built in. | None built in. | None built in. The `starlight-versions` community plugin exists. |
| Per-rule metadata on a page | Plain Markdown. A generator writes the header as Markdown or HTML. | Frontmatter plus Vue components, as oxlint's `<RuleHeader />` does. | Frontmatter plus MDX and Astro components. |
| GitHub Pages | The [`pages/mdbook.yml`](https://github.com/actions/starter-workflows/blob/main/pages/mdbook.yml) starter workflow builds with `mdbook build` and deploys with `actions/upload-pages-artifact` and `actions/deploy-pages`. Set `site-url` when the site sits under a repo path. | The [deploy guide](https://github.com/vuejs/vitepress/blob/main/docs/en/guide/deploy.md) has a full Pages workflow. Set `base: '/repo/'`. | The `withastro/action` action plus `actions/deploy-pages`. |
| Measured build | clippy's book: 43 to 56 seconds, including a nightly rustup install and a link check. | oxc site: 650 to 832 seconds per deploy, for a much larger site with extra steps. | No comparable number. biome's build needs an 8 GB Node heap. |
| Maintenance | Pin one version. No dependency tree to update. | Dependabot PRs for the npm tree. The current major is 1.6.4, and 2.0 is still alpha. | Starlight is pre-1.0 (0.43.1), so minor releases can break. Plus the npm tree. |

## What gdarch should copy

| What | From | Why |
|---|---|---|
| Doc comments as the only source of rule prose, with metadata fields next to them, and a compile error when a field is missing | ruff, biome | One place to edit. A rule can't ship without a status, a preset or its sources. |
| A generator binary with write and check modes, and the generated rule pages committed | ruff `generate-all` and oxc `git diff --exit-code`, which both apply it to schemas only | A PR that changes a rule shows the page diff, and CI catches a forgotten regeneration. |
| Sources marked `same` or `inspired` in the rule declaration, rendered on the rule page and on a sources page | biome | This is the verified or loose marking from [The v1 rule list](https://github.com/TeKrop/gdarch/issues/8), and the rule declaration enforces it. |
| Code examples in rule docs that run as tests | biome `rules_check` | Examples that don't trigger the rule are worse than no examples. |
| `schemars` schemas committed and checked by a unit test | ruff | `cargo test` alone catches drift. No extra CI job. |
| A JSON output schema, published at a URL keyed by schema version | None of the four. The URL pattern comes from biome. | Every studied tool leaves output undocumented or "experimental". gdarch's JSON output is a contract for CI users. |
| "View source" and "Added in" links on each rule page | ruff | Cheap to generate from `file!()`, `line!()` and the version field. |
| Redirects for renamed rules | ruff | Old links in user configs and issues keep working. |
| A deploy triggered by a release tag | ruff, biome, clippy's `stable/` | The site describes the binary users install. |

Skip for v1: versioned docs, translations, a playground, custom theme components, and a separate website repo. A separate repo makes sense for oxc and biome because their sites cover several products. For gdarch, the docs belong in the same repo and PR as the rule.
