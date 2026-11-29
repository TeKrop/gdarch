# How other architecture linters model rules and config

Research for [issue #6](https://github.com/TeKrop/gdarch/issues/6). Sources were read on 2026-11-14. Every claim below comes from the tool's own docs or repository unless it says "not verified".

## Answer

### What gdarch should copy

- **A stable kebab-case ID for every rule.** dependency-cruiser (`no-circular`), ESLint (`no-console`), gdlint (`function-name`) and the teklondike `archlint.py` script all work this way. The ID is what users type in config, in suppressions and in `--only`. Clippy and detekt add a group prefix (`clippy::style`, `style:MagicNumber`), so a suppression can name one rule or a whole group.
- **Three levels per rule: off, warn, error.** ESLint, dependency-cruiser and Godot's own GDScript warnings use these three (Godot calls them Ignore, Warn and Error). Only `error` changes the exit code. Rustc adds `forbid`, which a nested `allow` cannot lower, and `expect`, which fails when the lint does not fire.
- **Presets the user overrides by rule ID.** In dependency-cruiser, a rule with the same `name` as a rule in the extended preset merges into it. In ESLint, a rule set to a bare severity keeps the options the shared config gave it. Both let a user change one field without copying the rule.
- **Thresholds next to the rule.** detekt (`TooManyFunctions: thresholdInFiles: 20`) and ESLint (`["error", {max: 10}]`) keep a rule's numbers with its level. Clippy keeps levels in `Cargo.toml` and thresholds in `clippy.toml`. That split is the one to avoid.
- **A reason on every suppression.** ESLint accepts `-- reason` after the rule list. Rustc accepts `reason = "..."` in lint attributes and prints it in the diagnostic. broquel, an existing Godot architecture linter, goes further: `# broquel:allow ARCH001 -- reason` without a reason is a config error (exit 2).
- **Reports of suppressions that no longer match.** ESLint has `reportUnusedDisableDirectives`, which defaults to `"warn"`. Ruff has rule `RUF100`. Rustc has `#[expect]` with `unfulfilled_lint_expectations`. import-linter has `unmatched_ignore_imports_alerting`, which defaults to `error`. broquel reports an `unused_allow` warning. A stale suppression could hide the next real violation, so all five tools report it.
- **A baseline file without line numbers, with a mode that only shrinks it.** dependency-cruiser stores each known violation as a `from`/`to`/rule record and has `--baseline-mode shrink-only`. ArchUnit ignores line numbers when it matches frozen violations, and it removes fixed ones from the store on its own. Architecture violations are edges between files or classes, so that kind of record fits gdarch. broquel hashes `(rule_id, from_path, discriminant)` with no line number or content, and stores a count per hash.
- **Rejecting unknown config keys.** broquel stops on an unknown key and lists the valid keys, "because a typo must never change verdicts in silence". detekt has `config: validation: true` for the same reason.
- **Examples in the config that the tool runs as tests.** archlint.py gives each regex rule `match` and `no_match` examples, and `--self-test` runs them. A built-in gdarch rule could carry the same examples as test fixtures.

### What gdarch should avoid

- **Rule identity taken from generated text.** ArchUnit builds a rule's name from its predicates, or from whatever `.as(...)` sets. The docs don't say how the freeze store keys a rule. If it uses that text, rewording a rule would orphan its frozen violations (not verified).
- **Suppression by regex over the message text.** ArchUnit's `archunit_ignore_patterns.txt` hides every violation whose message matches a pattern. When someone rewords a message, the pattern stops matching, or starts matching something else.
- **An "all" preset that changes every release.** ESLint's docs advise against `js/all` in production for that reason. The clippy docs advise against turning on all of `restriction` or `nursery`.
- **Executable config.** dependency-cruiser and ESLint load config from JavaScript files. gdarch already plans TOML, as ruff, import-linter, Cargo and archlint.py use.
- **Levels and thresholds in two files.** See the clippy note above.

### Trade-offs to settle in the grilling ticket

- **Baseline granularity.** ESLint stores a count per file per rule. When a file goes over its count, ESLint reports all of that file's violations for the rule, because it cannot tell which ones are new. dependency-cruiser and detekt store one record per violation, so they can report only the new one. A per-violation record goes stale when a file is renamed. broquel sits between the two: it counts per fingerprint, and the fingerprint includes the symbol, so a second use of the same forbidden symbol in one file fails on its own.
- **Built-in rules or user-declared rules.** gdarch plans built-in rules in presets. broquel has no presets. Users declare every rule over their own tags, and only a few universal checks (addon isolation, broken `uid://` and `res://` references, `class_name` collisions) are always on, as warnings.
- **Inline suppressions or config-side ignores.** import-linter, deptrac and dependency-cruiser have no inline comments. Their exceptions live in config (`ignore_imports`, `skip_violations`) or in the baseline. ESLint, ruff, clippy, detekt, gdlint, broquel and Godot itself all support inline comments or annotations.
- **One preset per file, or merged presets.** ESLint merges a list of config objects, and later objects win. Ruff picks the closest config file and does not merge, unless the file names a parent with `extend`.

## Comparison

| Tool | Rule identity | Configuration | Bundling and extension | Overrides | Suppression syntax | Baseline | Config format |
|---|---|---|---|---|---|---|---|
| ArchUnit | Text generated from the fluent API, or replaced with `.as("...")`. `.because()` adds a reason | Java code. Global settings in `archunit.properties` | `@ArchTest` fields grouped with `ArchTests.in(...)`. Library classes `Architectures` and `GeneralCodingRules` | Write a different rule in code | `archunit_ignore_patterns.txt`, one regex per line, matched against the message | `FreezingArchRule.freeze(rule)` and a text-file `ViolationStore`. Line numbers are ignored and fixed violations drop out | Java plus `.properties` |
| dependency-cruiser | `name` (kebab-case). `severity`: `error`, `warn`, `info`, `ignore` | `forbidden`, `allowed` and `required` lists with `from`/`to` matchers | `extends` presets: `recommended`, `recommended-strict`, `recommended-warn-only` | A rule with the same `name` merges, and the user's fields win | None inline | `--baseline` writes `.dependency-cruiser-known-violations.json`. Read with `--ignore-known`. `--baseline-mode full`, `shrink-only` or `format` | `.dependency-cruiser.js`, `.cjs`, `.mjs` or JSON |
| import-linter | A contract has a `name` and an optional `id` (the INI section suffix) | `[[tool.importlinter.contracts]]` with a `type`: `forbidden`, `layers`, `independence`, `protected`, `acyclic_siblings` | Custom contract types are registered under `contract_types`. No presets | Not applicable, each contract is written out | None inline. `ignore_imports = ["a.b -> c.d"]` per contract | None built in | `pyproject.toml`, `setup.cfg` or `.importlinter` |
| Clippy and rustc | `clippy::name`. Groups such as `clippy::style` and `clippy::pedantic` | Levels in `[lints.clippy]` in `Cargo.toml`. Thresholds in `clippy.toml` | Nine groups, each with a default level, plus the `clippy::all` meta-group | `priority` decides which group or lint entry wins. The nested attribute wins in source | `#[allow(clippy::x, reason = "...")]`, `#[expect(...)]` | None built in | TOML and Rust attributes |
| ESLint | `rule-name` or `plugin/rule-name` | `"off"`, `"warn"`, `"error"`, or an array `[severity, options]` | Shared configs such as `js/recommended`, pulled in by `extends` | Later config objects win. A bare severity keeps the earlier options | `// eslint-disable-next-line rule -- reason`, `-line`, block `disable`/`enable` | `--suppress-all` or `--suppress-rule` write `eslint-suppressions.json` with counts per file per rule (since v9.24.0) | `eslint.config.js` (JavaScript) |
| Ruff | Code: letters plus digits (`F401`). Any prefix selects a family | `select`, `extend-select`, `ignore` | Built-in rule families. `extend` points to a parent config | The more specific selector wins. CLI beats file | `# noqa: F401`, `# ruff: noqa: F841`, `# ruff: disable[...]` and `enable[...]` | None. `--add-noqa` writes comments on every failing line | `pyproject.toml` or `ruff.toml` |
| detekt | `RuleId`, optionally prefixed by its rule set (`style:MagicNumber`) | YAML: rule set, then rule, with `active`, `severity`, thresholds, `excludes` | Default config. `--build-upon-default-config` merges a user file on top | The user's YAML keys win over the defaults | `@Suppress("RuleId")`, `@file:Suppress(...)`, `"all"` | XML with `<CurrentIssues>` and `<ManuallySuppressedIssues>`, IDs `Rule:File:Signature` | YAML |
| deptrac | Layer names. A rule is a ruleset entry | `layers` with `collectors`, then `ruleset: {A: [B]}` | `imports:` of other YAML files | Edit the ruleset | None inline. `skip_violations: {Class: [Dep]}` | A file generated by the `baseline` formatter, loaded through `imports` | YAML or PHP |
| gdlint | Check name (`function-name`) | `gdlintrc` with `key: value` lines, such as `disable: []` and thresholds | One default config, dumped with `gdlint -d` | Edit the dumped file | `# gdlint:ignore = rule`, `# gdlint: disable=rule` and `enable=rule` | None | `gdlintrc` or `.gdlintrc` |
| Godot GDScript warnings | Warning name, the same as the setting (`unused_variable`) | `debug/gdscript/warnings/<name>` set to 0, 1 or 2 (Ignore, Warn, Error) | None | `directory_rules`: the deepest matching directory decides Include or Exclude | `@warning_ignore("name")`, `@warning_ignore_start` and `@warning_ignore_restore` | None | `project.godot` |
| broquel | User-chosen `id` (`ARCH001`, `SCENE001`). `why` is required on every rule | `.broquel.yml`: `tags` (path globs), then `rules` and `scene_rules` that name tags. `severity`: `error`, `warning`, `info` | No presets. A few universal checks are always on, as warnings | Not applicable | `# broquel:allow ARCH001 -- reason` on its own line, covers the next line. Reason required | `broquel baseline` writes `.broquel-baseline.json`: fingerprint to count | YAML |
| archlint.py (teklondike) | `id` (kebab-case) on every rule | `[[forbid]]` regex rules, `[[layer]]` rules, `[[check]]` rules with a `kind`. `[metrics]` thresholds | One file per project. No presets | Not applicable | None. Per-rule `exclude` globs and `file_lines_exempt` | None | TOML |

## Per-tool notes

### ArchUnit

Docs: <https://www.archunit.org/userguide/html/000_Index.html>

Rules are Java values built with a fluent API. Layered checks come from the `Architectures` library class:

```java
.whereLayer("Controller").mayNotBeAccessedByAnyLayer()
.whereLayer("Service").mayOnlyBeAccessedByLayers("Controller")
```

Rules are bundled as `@ArchTest` fields in a test class and reused across classes with `static final ArchTests serviceRules = ArchTests.in(ServiceRules.class);`.

The baseline wraps a rule: `ArchRule rule = FreezingArchRule.freeze(classes().should()./*complete ArchRule*/);`. The store settings go in `archunit.properties`:

```
freeze.store.default.path=/some/path/in/a/vcs/repo
freeze.store.default.allowStoreCreation=true
freeze.store.default.allowStoreUpdate=false
freeze.refreeze=true
```

Store creation defaults to false, so a CI run can't create a store by mistake. The guide says: "By default `FreezingArchRule` will ignore line numbers, i.e. if a violation is just shifted to a different line, it will still count as previously recorded". It also says that fixed violations are removed from the store, to "prevent any regression".

The only suppression mechanism is `archunit_ignore_patterns.txt`, a list of regexes matched against the violation message, for example `.*some\.pkg\.LegacyService.*`.

### dependency-cruiser

Docs: [rules reference](https://github.com/sverweij/dependency-cruiser/blob/main/doc/rules-reference.md), [CLI](https://github.com/sverweij/dependency-cruiser/blob/main/doc/cli.md). Latest release checked: v18.7.2.

A rule has a `name`, a `severity` (`error`, `warn`, `info` or `ignore`, with `warn` as the default) and `from`/`to` conditions. Only `error` makes the `err` reporter exit non-zero. Overriding a preset rule takes one line:

```js
module.exports = {
  extends: "dependency-cruiser/configs/recommended",
  forbidden: [{ name: "no-deprecated-core", severity: "warn" }],
};
```

The repository ships `recommended`, `recommended-strict` (every rule raised to `error`) and `recommended-warn-only`. `allowed` rules from several files are concatenated, and named `forbidden` and `required` rules merge by name.

The baseline is a JSON list of violations. Each entry names the edge and the rule, with no line number. This entry comes from the project's own baseline file (trimmed):

```json
{
  "type": "dependency",
  "from": "src/cli/init-config/get-user-input.mjs",
  "to": "src/extract/tsc/parse.mjs",
  "rule": { "severity": "error", "name": "cli-to-main-only" }
}
```

`--ignore-known` lowers matching violations to `ignore` and prints "20 known violations ignored. Run with --no-ignore-known to see them." The tool ignores severity when it compares against the baseline. `--baseline-mode shrink-only` can only remove entries. There is no inline suppression comment.

### import-linter

Docs: [configure](https://import-linter.readthedocs.io/en/stable/get_started/configure/), [contract types](https://import-linter.readthedocs.io/en/stable/contract_types/). Latest tag checked: v2.16.

A contract is one architectural rule written out in full. It has a `name`, a `type` and options specific to that type:

```toml
[[tool.importlinter.contracts]]
name = "My layers contract"
type = "layers"
layers = [
    "mypackage.high",
    "mypackage.medium",
    "mypackage.low",
]
```

IDs are optional in TOML (`id = "two"`). They must be unique within a file and must not contain `:`. `--contract <id>` runs one contract. Contracts can be split across several config files, so different teams can own their own.

Exceptions are part of the contract: `ignore_imports` takes entries such as `"mypackage.one.green -> mypackage.utils"`, and supports `*` (one module) and `**` (any depth). `unmatched_ignore_imports_alerting` takes `error`, `warn` or `none`, and `error` is the default, so an exception that no longer matches fails the run. The docs mention no baseline and no inline comment.

Custom contract types are Python classes registered in config: `contract_types = ["forbidden_import: somepackage.contracts.ForbiddenImportContract"]`.

### Clippy and rustc lint levels

Docs: [Clippy configuration](https://doc.rust-lang.org/clippy/configuration.html), [rustc lint levels](https://doc.rust-lang.org/rustc/lints/levels.html), [Cargo `[lints]`](https://doc.rust-lang.org/cargo/reference/manifest.html), [Clippy README](https://github.com/rust-lang/rust-clippy).

Rustc has six levels. `allow`, `warn` and `deny` are the usual three. `forbid` is `deny` that a nested attribute cannot lower. `force-warn` exists only on the command line. `expect` behaves like `allow`, but it triggers `unfulfilled_lint_expectations` when the lint does not fire.

Clippy groups lints into categories with defaults. `correctness` is deny. `suspicious`, `style`, `complexity` and `perf` are warn. `pedantic`, `restriction`, `nursery` and `cargo` are allow. The clippy docs say restriction and nursery lints should be cherry-picked, not turned on as a whole group.

Levels go in `Cargo.toml`. `priority` decides whether a group entry or a single-lint entry wins when both apply:

```toml
[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
enum_glob_use = "deny"
```

`unsafe_code = "forbid"` is short for `{ level = "forbid", priority = 0 }`. Lower numbers lose to higher ones.

Thresholds go in a separate `clippy.toml`, for example `cognitive-complexity-threshold` (default 25), `too-many-arguments-threshold` (default 7) and `too-many-lines-threshold` (default 100). List settings replace their default unless the list contains `".."`: `disallowed-names = ["bar", ".."]`.

Suppressions are attributes on an item: `#[allow(unused_mut, reason = "this is only modified on some platforms")]`. There is no baseline.

### ESLint

Docs: [configuration files](https://eslint.org/docs/latest/use/configure/configuration-files), [rules](https://eslint.org/docs/latest/use/configure/rules), [bulk suppressions](https://eslint.org/docs/latest/use/suppressions), [announcement](https://eslint.org/blog/2025/04/introducing-bulk-suppressions/).

Flat config is an array of objects. When several objects match a file, they merge, and later objects override earlier ones. `extends` takes shared configs such as `"js/recommended"`. A rule's value is a severity or an array of a severity and options, such as `semi: ["error", "never"]`. If a later object sets `semi: "warn"`, the result is `["warn", "never"]`.

Inline comments come in three scopes, and each takes an optional reason after `--`:

```js
// eslint-disable-next-line no-console -- Here's a description about why this configuration is necessary.
```

`linterOptions.reportUnusedDisableDirectives` (default `"warn"`) reports comments that suppress nothing. `noInlineConfig: true` turns comments off.

Bulk suppressions arrived in v9.24.0. `eslint --suppress-all` or `--suppress-rule <id>` writes `eslint-suppressions.json`:

```json
{
  "src/file1.js": {
    "no-undef": { "count": 1 }
  }
}
```

Only rules set to `"error"` are suppressed. When a file has more violations than its count, ESLint reports all of them, because it cannot tell which one is new. When the count goes down, ESLint exits non-zero until someone runs `--prune-suppressions`.

### Ruff

Docs: [configuration](https://docs.astral.sh/ruff/configuration/), [linter](https://docs.astral.sh/ruff/linter/).

A rule code is a family prefix plus digits, and any prefix works as a selector (`F`, `F4`, `F401`). Selection goes from broadest to narrowest: `ALL < category < linter group < linter prefix < rule`. CLI options beat the config file. Path exceptions live in config:

```toml
[tool.ruff.lint.per-file-ignores]
"__init__.py" = ["E402"]
"**/{tests,docs,tools}/*" = ["E402"]
```

Ruff uses the closest config file and does not merge files unless one says `extend = "../pyproject.toml"`. Inline forms are `# noqa: E741, F841` for a line, `# ruff: noqa: F841` for a file, and `# ruff: disable[E741, F841]` with a matching `enable` for a range. There is no baseline file. `--add-noqa` writes a comment on every failing line instead, and `RUF100` later flags the comments that no longer suppress anything.

### detekt

Docs: [configuration](https://detekt.dev/docs/introduction/configurations), [suppressing](https://detekt.dev/docs/introduction/suppressing-rules), [baseline](https://detekt.dev/docs/introduction/baseline).

Config is YAML: a rule set, then a rule, with `active`, `severity`, thresholds and `excludes`/`includes` globs. A rule with no `severity` takes its rule set's, and the default is `error`:

```yaml
empty-blocks:
  active: true
  severity: error
  EmptyCatchBlock:
    active: true
    severity: info
```

A custom file replaces the defaults unless the user passes `--build-upon-default-config`. `config: validation: true` reports unknown keys.

`@Suppress` accepts `"LongMethod"`, `"complexity:LongParameterList"`, `"detekt:LongMethod"`, a whole rule set (`"style"`) or `"all"`. Some rules, such as `TooManyFunctions`, accept only `@file:Suppress`.

The baseline separates accepted debt from false positives:

```xml
<SmellBaseline>
  <ManuallySuppressedIssues>
    <ID>TooGenericExceptionCaught:Junk.kt:Junk$e: RuntimeException</ID>
  </ManuallySuppressedIssues>
  <CurrentIssues>
    <ID>MagicNumber:Junk.kt:Junk$42</ID>
  </CurrentIssues>
</SmellBaseline>
```

IDs follow `<RuleID>:<FileName>:<Signature>`. Detekt 2.x changed the separator, so 1.x baselines must be regenerated. That is a cost of changing the baseline format.

### deptrac

Docs: [overview](https://deptrac.github.io/deptrac/), [configuration](https://deptrac.github.io/deptrac/configuration/).

Layers collect classes, and the ruleset says which layer may depend on which:

```yaml
deptrac:
  ruleset:
    Controllers: [Services]
    Services:
      - Repositories
    Repositories: ~
```

A `+` before a layer name allows that layer and every layer it allows. Known violations go in `skip_violations`, keyed by the depending class:

```yaml
deptrac:
  skip_violations:
    Library\LibClass:
      - Core\CoreClass
```

The baseline is a separate YAML file loaded with `imports: [deptrac.baseline.yaml]`. The `baseline` formatter can regenerate it without touching the hand-written config. The docs show no inline comment.

### gdlint (godot-gdscript-toolkit)

Docs: <https://github.com/Scony/godot-gdscript-toolkit/wiki/3.-Linter>

This is the existing GDScript linter. Its checks have kebab-case names in groups (name, basic, class, design, format, misc). `gdlint -d` writes a full `gdlintrc` with every default, such as `disable: []` and `function-arguments-number: 10`, and the user edits that file. Inline forms are comments:

```gdscript
# gdlint:ignore = function-name , function-argument-name
# gdlint: disable=function-name
# gdlint: enable=function-name
```

It has no presets and no baseline.

### Godot's GDScript warnings

Docs: [warning system](https://docs.godotengine.org/en/latest/tutorials/scripting/gdscript/warning_system.html), [`ProjectSettings.xml`](https://github.com/godotengine/godot/blob/master/doc/classes/ProjectSettings.xml).

Each warning is a project setting, `debug/gdscript/warnings/<name>`, and its value is 0 (Ignore), 1 (Warn) or 2 (Error). `unused_variable` defaults to 1. `get_node_default_without_onready` defaults to 2. In code, `@warning_ignore("unused_variable")` covers one statement, and `@warning_ignore_start` with `@warning_ignore_restore` covers a range.

`debug/gdscript/warnings/directory_rules` is a dictionary from directory to Include or Exclude, and it defaults to `{ "res://addons": 0 }`. The deepest matching directory decides. The docs say third-party addons should stay excluded and the user's own addons can be included. Godot users already know this model, so gdarch could follow it for vendored code.

### broquel

Source: [crates.io](https://crates.io/crates/broquel), repository on [Codeberg](https://codeberg.org/Hebranauta_Floss/gd-broquel). Read from the 0.1.0 crate source (published 2026-07-24, MIT, 24 downloads at the time of reading).

broquel is a Rust CLI for Godot 4 that builds a file dependency graph and a scene-tree coupling graph, then checks rules the user declares. It parses GDScript with tree-sitter, so every finding has a byte range. It resolves `preload`/`load` literals, `extends`, `class_name` uses, autoloads, `ext_resource` and `uid://` references. Edges it can't resolve, such as `load(some_variable)`, stay in the graph as unresolved. The README says it is not a style linter and leaves names and complexity to gdlint.

Paths appear only under `tags`. Rules name tags:

```yaml
version: 1
tags:
  domain: ["src/core/**"]
  app: ["src/app/**"]
  ui: ["src/ui/**"]
rules:
  - id: ARCH002
    layers: [domain, app, ui]
    why: "Dependencies point inward: ui may use app and domain, never the reverse."
```

Rule shapes are `must_not_use`, `must_not_depend_on` with `except`, `must_not_mention` (identifiers and strings by default, comments if the rule opts in), `layers` and `no_cycles: file|folder`. `scene_rules` cover `max_traversal_up`, `forbid: [absolute_paths, dynamic_paths]` and `exported_nodepath: must_stay_in_scene`, which reads `.tscn` files. An `unresolved` section turns unresolved edges inside chosen tags into findings. `scan.vendored` globs are read for the graph but never reported, which is close to Godot's `directory_rules`. A violation that passes through untagged files is reported with every hop.

With no `.broquel.yml`, the tool prints an "architecture portrait" instead: cycles, orphan scripts, fan-in, autoload coupling and unresolved edges.

Suppression is a comment on its own line that covers the next line for one rule. A trailing comment doesn't count, and a missing reason is exit 2:

```gdscript
# broquel:allow ARCH001 -- pause is the one engine call this module owns
get_tree().paused = true
```

An allow that exempts nothing, or names an unknown rule, is reported as `unused_allow`.

The baseline maps a fingerprint to a count. `fingerprint.rs` computes FNV-1a 64 over `rule_id`, `from_path` and a discriminant (the symbol, for `must_not_use`). It uses its own hash function on purpose, because "the baseline outlives releases, so the function must never change silently". Accepted occurrences are shown as `info`. An occurrence past the count keeps its severity. Running `broquel baseline` again prints how many entries were pruned.

Exit codes are 0 clean, 1 violations and 2 usage or config error. Output formats are `pretty`, versioned `json` and `md`. `broquel graph --format json` exports the graph, and `broquel tags <file>` shows which glob gave a file its tags.

For gdarch, broquel is prior art and a possible competitor. Its rules are user-declared over tags, and gdarch plans built-in rules grouped in presets. The suppression, fingerprint and exit-code designs carry over whichever way gdarch goes.

### archlint.py (teklondike, a private local project)

Read from `scripts/archlint.py`, `scripts/archlint.toml`, `scripts/gdscan.py` and `scripts/complexity.py`. This is the user's own checker for one Godot project. It is the closest thing to gdarch that exists today.

One TOML file holds every rule. There are four kinds of entry:

- `[[forbid]]` is a regex rule with `id`, `message`, `paths`, `exclude`, `pattern` and `scan`. The scan mode picks what the regex sees: `raw` (the line as written), `code` (comments removed) or `identifiers` (comments removed and string contents blanked). Each rule can list `match` and `no_match` example lines, and `--self-test` checks them against the pattern.
- `[vars.<name>]` fills a `<<name>>` placeholder in a pattern with an alternation of values found in project files. One rule reads spell IDs from `.tres` files this way. A variable that finds nothing is a config error, so the rule can't go silent.
- `[[layer]]` lists the files of a layer. A file in the layer may name only the `class_name` classes declared in its own layer or in the layers under `allow`. `forbid_names` adds names that are not classes, such as an autoload.
- `[[check]]` has a `kind` and options for that kind: `autoload-only` (allowed entries in `project.godot`'s `[autoload]`), `editable-children` (a `.tscn` that edits a child of an instanced scene needs `[editable path=...]`), `dir-mirror` (`tests/` mirrors `app/`), `suite-per-script` (one test suite per script) and `synced-lists` (two files must list the same assets).

`[metrics]` holds the thresholds that `complexity.py` uses: `max_cognitive = 15`, `max_cyclomatic = 10`, `max_function_lines = 30`, `max_file_lines = 300`, plus `file_lines_exempt` paths. The header comment of `complexity.py` says it "has no ignore comment".

Output is one `path:line:rule:error: message` line per violation, with the path first so editors can link it. The exit code is 1 for violations and 2 for a config error. Unknown IDs passed to `--only`, bad regexes and empty variables all count as config errors. `--list` prints every ID and message.

The script has no severity levels, no presets, no inline suppression and no baseline. Every exception is an `exclude` glob on the rule, next to a comment that gives the reason.

What gdarch could keep from it:

- The `[[check]]` shape, a built-in kind with typed options. It is the same idea as a built-in gdarch rule with settings.
- Its Godot-specific checks, which no other surveyed tool has: autoload allow-lists, editable children in `.tscn` files, layers by `class_name`, and test-suite mirroring.
- The `code` and `identifiers` scan modes. They show that checks need comments and string contents stripped first.
- Exit code 2 for config errors, and the rule that a selector matching nothing is an error.
- The `path:line:rule:level: message` output line.
- The `match`/`no_match` examples, kept as fixtures for each built-in rule.

## Open risks

These are things to verify, not settled facts.

- **GDScript suppressions probably have to be comments.** Godot's parser seems to reject annotations it doesn't know, so an `@gdarch_ignore` annotation would probably break the script in the editor. gdlint and broquel, which also read scripts Godot loads, both use comments. Not verified against Godot 4.7.
- **The editor may drop comments in `.tscn`, `.tres` and `project.godot`.** The editor rewrites these files on save. If it drops hand-written comments, violations found in scenes, resources and project settings can't carry inline suppressions. They would need path-based ignores in the TOML or the baseline. Not verified.
- **The glossary has no term for config-side exceptions.** `GLOSSARY.md` says a Suppression lives "next to a violation in the user's code". import-linter's `ignore_imports`, deptrac's `skip_violations`, ruff's `per-file-ignores`, Godot's `directory_rules` and archlint.py's `exclude` don't fit that definition. The grilling ticket should decide whether gdarch has them and what to call them.
- **The baseline record has to survive renames and reformatting.** Line numbers break when code moves (ArchUnit and dependency-cruiser leave them out). File paths break on renames. Counts per file (ESLint) can't tell which violation is new. Each choice gives up something.
- **Stable IDs are a promise.** Renaming a rule invalidates users' suppressions and baselines. Detekt broke every baseline when it changed the ID separator in 2.x. Clippy keeps renamed and deprecated lints as stubs so that old `allow` attributes still compile.
- **Presets that grow can break CI.** A new rule added to a preset fails projects on upgrade unless the rule starts at `warn` or the preset is versioned. None of the docs read for this survey describe versioned presets. Clippy puts new lints in `nursery`, which is allow by default.
