# How other linters ban a call, a property or a class

Research for issue #311, which feeds #315 (the set of project rule matchers) under the map #310. It reports what each tool does and recommends nothing.

Versions read on 2026-12-12:

| Tool | Version | Source |
|---|---|---|
| ESLint | `v10.17.0` | `eslint/eslint` at that tag |
| ruff | `0.17.7` | `astral-sh/ruff` at that tag |
| clippy | Rust `1.100.1` | `rust-lang/rust` at that tag, under `src/tools/clippy`. The `rust-lang/rust-clippy` tags stop at `v0.0.212`, so the Rust release tag is the versioned copy. |
| semgrep | `v1.189.0` | `semgrep/semgrep` at that tag. The docs site has no versions and the docs repo is not public, so every semgrep claim cites the rule schema, tests or engine source. |
| gdtoolkit (gdlint) | `4.5.0` | `Scony/godot-gdscript-toolkit` at that tag |

Every link in this file is written out in full.

## What each tool can ban

"Name" means the tool compares the text as written. "Resolved" means it follows imports or scopes to a definition. "Typed" means it uses type inference on the receiver.

| | Call | Method on a receiver | Signal or event emit | Class or type | Property or field |
|---|---|---|---|---|---|
| ESLint `no-restricted-properties` | no | `object` + `property`, by name, receiver must be a bare identifier | no | no | yes, by name; reads, writes, calls and destructuring |
| ESLint `no-restricted-globals` | a global name, resolved through scopes | no | no | a global class name, resolved; TypeScript type positions are skipped | `window.X` style only, with `checkGlobalObject` |
| ESLint `no-restricted-syntax` | any AST selector, by name | selector on `callee.object` / `callee.property`, by name | selector such as `CallExpression[callee.property.name='emit']`, by name | selector on `NewExpression`, `Identifier`, by name | selector on `MemberExpression`, by name |
| ruff `banned-api` | dotted path, resolved through imports | only when the chain starts at an imported name or a builtin | no | dotted path, resolved | dotted path, resolved (module attribute) |
| clippy `disallowed-methods` | full path, resolved | full path, typed | no | no | no |
| clippy `disallowed-types` | no | no | no | full path, resolved | no |
| clippy `disallowed-fields` | no | no | no | no | full path, typed |
| semgrep rules | code pattern, resolved through imports | code pattern; `metavariable-type` for typed languages | code pattern, such as `$E.emit("x", ...)` | code pattern | code pattern |
| gdlint | no | no | no | no | no |

No tool here has a signal concept. The nearest form is a call to an emit method, matched by name or by pattern.

## ESLint `no-restricted-properties`

**Config shape.** The options are a list of objects. Each object has `object`, `property`, `allowObjects`, `allowProperties` and `message`, with `additionalProperties: false`. An entry needs `object` or `property`. `allowObjects` cannot sit with `object`, and `allowProperties` cannot sit with `property`. One entry is one matcher. The exception lists live inside the entry:

```json
{ "property": "push", "allowObjects": ["router"], "message": "Prefer [...array, newValue]." }
{ "object": "config", "allowProperties": ["settings", "version"] }
```

Sources: schema at https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-properties.js#L25-L71, docs at https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-properties.md#L18-L102.

**What it reads.** Names as written. The `MemberExpression` visitor passes `node.object.name` and the static property name (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-properties.js#L199-L205). There is no scope or type lookup, so a local variable called `require` matches an `object: "require"` entry. It also checks destructuring (`const { x } = obj`) through `ObjectPattern` (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-properties.js#L206-L232). It matches reads, writes and calls alike; the docs list `config.apiKey = "12345"` as incorrect (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-properties.md#L162-L172).

**Receiver chains, wildcards, globals.** `node.object.name` exists only when the object is a bare `Identifier`. In `a.b.c`, the object of `.c` is the expression `a.b`, which has no `name`, so an entry with `object` never matches `.c` there; `this.x` has no name either. An entry with only `property` matches that property on any receiver at any depth. Leaving out `object` or `property` is the only wildcard. The rule has no notion of globals.

**Examples and output.** Entries carry no examples. The message comes from the source:

- `'{{objectName}}.{{propertyName}}' is restricted from being used.` plus ` Only these properties are allowed: …` when `allowProperties` is set, then the user `message`;
- `'{{propertyName}}' is restricted from being used.` plus ` Property '…' is only allowed on these objects: …` when `allowObjects` is set, then the user `message`.

Source: https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-properties.js#L75-L82 and #L153-L195. The docs examples still show an older text, `Disallowed object property: …` (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-properties.md#L114-L116). The source wins.

## ESLint `no-restricted-globals`

**Config shape.** Either a list of names or `{ name, message }` objects, or a single object `{ globals, checkGlobalObject, globalObjects }` that holds that list (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-globals.js#L31-L93). One entry is one name. There is no exception field.

**What it reads.** A resolved reference. It walks the global scope: variables that have no definition in the file (declared as globals by config) and references that pass `through` every scope unbound (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-globals.js#L185-L209). A local `const event = 1` or an `import event from …` shadows the global, and the docs list both as correct (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-globals.md#L75-L93). TypeScript type positions are skipped (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-globals.js#L17-L23 and #L179-L183).

**Receiver chains, wildcards, globals.** By default it matches only the bare name. With `checkGlobalObject: true` it also matches `globalThis.X`, `self.X`, `window.X` and any names added in `globalObjects`, and it walks repeated chains such as `window.window.Promise` (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-globals.js#L211-L266). No wildcards.

**Examples and output.** Entries carry no examples. The message is `Unexpected use of '{{name}}'.`, followed by the user message when there is one (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-globals.js#L95-L99). The docs show `Unexpected global variable 'event'.`, which the source no longer prints (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-globals.md#L106).

## ESLint `no-restricted-syntax`

**Config shape.** A list of selector strings or `{ selector, message }` objects, freely mixed (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-syntax.js#L22-L49, https://github.com/eslint/eslint/blob/v10.17.0/docs/src/rules/no-restricted-syntax.md#L29-L61). One entry is one selector. A selector can hold its own exceptions with `:not(…)` and attribute conditions such as `[arguments.length!=2]`.

**What it reads.** The ESTree AST, through esquery selectors: node types, attribute equality, nested attributes (`[callee.object.name='a']`), child and descendant combinators, `:not`, `:matches`, and field selectors (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/extend/selectors.md#L31-L47). It compares names as written. It has no scope or type information.

**Receiver chains, wildcards, globals.** A chain is matched by spelling out its AST: `a.b.c()` is `CallExpression[callee.property.name='c'][callee.object.property.name='b'][callee.object.object.name='a']`. `*` matches any node. Attribute values can be regexes, `[attr=/foo.*/]` (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/extend/selectors.md#L36), so the rule does not avoid regex. It cannot tell a global from a local.

**Examples and output.** Entries carry no examples. The message is the user `message`, or `Using '<selector>' is not allowed.` without one (https://github.com/eslint/eslint/blob/v10.17.0/lib/rules/no-restricted-syntax.js#L52-L75).

## ESLint exceptions, for all three rules

Apart from `allowObjects` and `allowProperties`, ESLint has no per-entry exception. Users write `// eslint-disable-next-line <rule> -- <reason>` comments (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/use/configure/rules.md#L198-L335) or turn the rule off for a set of files with a later config object that has a `files` key (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/use/configure/rules.md#L337-L358). When two config objects set the same rule, the later one's options replace the earlier ones (https://github.com/eslint/eslint/blob/v10.17.0/docs/src/use/configure/rules.md#L119-L138), so a later object cannot drop one entry from the list.

## ruff `banned-api` (TID251, from flake8-tidy-imports)

**Config shape.** A table keyed by dotted path, with one field, `msg`:

```toml
[lint.flake8-tidy-imports.banned-api]
"cgi".msg = "The cgi module is deprecated."
"typing.TypedDict".msg = "Use typing_extensions.TypedDict instead."
```

`extend-banned-api` has the same shape and is merged on top, overriding equal keys (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_workspace/src/options.rs#L2170-L2199 and #L2253-L2256). `ApiBan` has only `msg`, with `deny_unknown_fields` (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/rules/flake8_tidy_imports/settings.rs#L9-L15). One key is one matcher. There is no exception field. Exceptions are `per-file-ignores` (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_workspace/src/options.rs#L1113) and `# noqa: TID251` comments.

**What it reads.** Resolved qualified names, through imports. Two checks run:

- On each `import` and `from … import`: `import foo.bar` matches a key `foo.bar` or a parent `foo`; `from foo import bar` matches `foo.bar` exactly and also matches the module key `foo` (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/rules/flake8_tidy_imports/matchers.rs#L1-L75, call sites at https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/checkers/ast/analyze/statement.rs#L624-L634 and #L785-L812).
- On each attribute expression (`Expr::Attribute`), it resolves the expression to a qualified name and looks it up (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/rules/flake8_tidy_imports/rules/banned_api.rs#L61-L88, call site at https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/checkers/ast/analyze/expression.rs#L501-L503). So `import typing as t` followed by `t.TypedDict` matches `typing.TypedDict`.

**Receiver chains, wildcards, globals.** `resolve_qualified_name` follows a chain of attributes down to its head name. The head must be bound by an import, a builtin, or a module-level class or function. Any other head, such as a call result or a local value, gives `None`, and so does an unbound name (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_semantic/src/model.rs#L1200-L1302). So `os.path.join(…)` matches `os.path.join`, but `x.join(…)` on a string value does not match anything: there is no type inference. The attribute check looks up the resolved name joined with dots, so a key with no dot (`"cgi"`) only acts through the import check. An implicit builtin resolves with an empty first segment (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_python_ast/src/name.rs#L312-L324), so the key that bans `dict.fromkeys` is `".dict.fromkeys"`, and it does not match `builtins.dict.fromkeys`. That case comes from the test added with the hash-map lookup (config at https://github.com/astral-sh/ruff/blob/a5b7e07012f1f3c091572b384e174c67222eb720/crates/ruff_linter/src/rules/flake8_tidy_imports/mod.rs#L45-L50, fixture at https://github.com/astral-sh/ruff/blob/a5b7e07012f1f3c091572b384e174c67222eb720/crates/ruff_linter/resources/test/fixtures/flake8_tidy_imports/TID251.py#L38-L42); that test is no longer in the 0.17.7 tree. The ban check has no `Expr::Name` call site, so a bare name such as `open()` is never checked (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/checkers/ast/analyze/expression.rs#L501-L503 is the only one). No wildcards: matching is exact key equality, plus the parent rule for module imports.

**Examples and output.** Entries carry no examples. The message is ``` `{name}` is banned: {msg} ```, where `name` is the config key that matched (https://github.com/astral-sh/ruff/blob/0.17.7/crates/ruff_linter/src/rules/flake8_tidy_imports/rules/banned_api.rs#L36-L42). An unknown key is not reported.

## clippy `disallowed-methods`, `disallowed-types`, `disallowed-fields`

Clippy 1.100.1 has five path lists of the same shape: `disallowed-fields`, `disallowed-macros`, `disallowed-methods`, `disallowed-types`, plus `disallowed-names`, which is a list of plain identifiers for local bindings (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_config/src/conf.rs#L486-L529). `disallowed-fields` covers the property column of the table; it is marked `#[clippy::version = "1.95.0"]` (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_fields.rs#L52).

**Config shape.** In `clippy.toml`, a list whose items are a path string or an inline table with `path`, `reason`, `replacement` and `allow-invalid`:

```toml
disallowed-methods = [
    "std::boxed::Box::new",
    { path = "std::vec::Vec::leak", reason = "no leaking memory" },
    { path = "std::sync::Mutex::new", reason = "prefer parking_lot", replacement = "parking_lot::Mutex::new" },
    { path = "std::fs::InvalidPath", allow-invalid = true },
]
```

Sources: https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_methods.rs#L22-L56, https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_types.rs#L23-L52, struct at https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_config/src/types.rs#L127-L137. One item is one path. There is no exception field; users write `#[allow(clippy::disallowed_methods)]` or `#[expect(…)]` on the item, as the lint's own help line says (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/tests/ui-toml/toml_disallowed_methods/conf_disallowed_methods.stderr#L1-L8).

**What it reads.** Resolved definitions. At startup each path is split on `::` and looked up with `lookup_path`, then filtered by kind: functions, associated functions and tuple constructors for methods (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_methods.rs#L70-L85); struct, union, enum, trait, type alias, foreign type and associated type for types (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_types.rs#L95-L106); fields for fields (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_fields.rs#L64-L76). The result is a map of `DefId`s. A path that resolves to nothing, or to the wrong kind, raises a config warning such as ``` `path` does not refer to a reachable function ``` or `expected a function, found a struct`, unless the item sets `allow-invalid` (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_config/src/types.rs#L231-L298). This is the only tool in this report that checks its entries against the code.

At each use:

- methods: a path expression resolves through `qpath_res`, and a method call through `type_dependent_def_id`, the type checker's answer (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_methods.rs#L89-L112);
- types: `use` items, type paths, and trait references in bounds (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_types.rs#L108-L128); a single-segment primitive name such as `u8` is allowed in this list only;
- fields: a field access resolves through the receiver's adjusted type, and struct patterns are checked too (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_fields.rs#L79-L158).

**Receiver chains, wildcards, globals.** The receiver chain does not matter: `a.iter().sum::<i32>()` matches `std::iter::Iterator::sum` because the call resolves to that trait method. Trait methods match whether provided or implemented, re-exports match their target, and a function used as a value (`let f = Regex::new;`) matches too (test config at https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/tests/ui-toml/toml_disallowed_methods/clippy.toml, expected output at https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/tests/ui-toml/toml_disallowed_methods/conf_disallowed_methods.stderr). Desugared code is skipped (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_lints/src/disallowed_methods.rs#L93-L95). No wildcards: one path is one definition (or a few, when a path resolves in several crates).

**Examples and output.** Entries carry no examples. The message is ``use of a disallowed method `{path}` `` (or type, or field), where `path` is the config string. Then a `reason` becomes a `note:` line, or, when `replacement` is set, a machine-applicable suggestion whose label is the `reason` or `use` (https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/clippy_config/src/types.rs#L144-L158). Sample output:

```text
error: use of a disallowed method `regex::Regex::is_match`
  --> tests/ui-toml/toml_disallowed_methods/conf_disallowed_methods.rs:37:8
   |
LL |     re.is_match("abc");
   |        ^^^^^^^^
   |
   = note: no matching allowed
```

(https://github.com/rust-lang/rust/blob/1.100.1/src/tools/clippy/tests/ui-toml/toml_disallowed_methods/conf_disallowed_methods.stderr#L10-L16)

## semgrep rules

Semgrep is a general pattern engine, not a ban list, so a ban is one rule.

**Config shape.** YAML. A rule has `id`, `message`, `languages`, `severity`, an optional `paths: { include, exclude }`, `fix`, `metadata`, and one top-level matcher: `pattern`, `patterns` (all must match), `pattern-either` (any), or `pattern-regex` (https://github.com/semgrep/semgrep/blob/v1.189.0/cli/src/semgrep/semgrep_interfaces/rule_schema_v1.yaml#L950-L1052). Inside `patterns`, exceptions are written as `pattern-not` and `pattern-not-inside` (https://github.com/semgrep/semgrep/blob/v1.189.0/cli/src/semgrep/semgrep_interfaces/rule_schema_v1.yaml#L845-L862). Metavariable filters narrow a match: `metavariable-regex`, `metavariable-pattern`, `metavariable-type`, `metavariable-name` (which checks the module a name comes from) and `metavariable-comparison` (https://github.com/semgrep/semgrep/blob/v1.189.0/cli/src/semgrep/semgrep_interfaces/rule_schema_v1.yaml#L539-L760). One rule can carry many matchers. File exceptions go in `paths.exclude`; line exceptions are `nosemgrep` or `nosem` comments, optionally naming rule ids (https://github.com/semgrep/semgrep/blob/v1.189.0/src/reporting/Nosemgrep.ml#L42-L58).

**What it reads.** The program's generic AST, matched against a pattern written in the target language. Names are resolved through imports: the pattern `subprocess.open(...)` matches `sub_open("ls")` after `from subprocess import open as sub_open`, and `sub.open("ls")` after `import subprocess as sub` (https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/python/equivalence_naming_import.sgrep and https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/python/equivalence_naming_import.py). In languages with declared types, a typed metavariable such as `(String $Y)` matches by type (https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/java/metavar_typed.sgrep, https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/java/metavar_typed.java). A name with no import is compared as written.

**Receiver chains, wildcards, globals.** `$X` matches any one expression or name, `...` matches any sequence of arguments, statements or chain links. The pattern `$X = $O.foo(). ... .bar(). ...` matches `o.foo().m().h().bar().z()` and not `o.foo().m().h().z()` (https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/POLYGLOT/dots_method_chaining.sgrep, https://github.com/semgrep/semgrep/blob/v1.189.0/tests/patterns/python/dots_method_chaining.py). A bare `eval(...)` pattern matches any call to that name. `pattern-regex` and `metavariable-regex` are regex escape hatches inside the same format.

**Examples and output.** Tests live in a separate target file next to the rule, with comments on the line above each case: `ruleid: <id>` marks a line that must match, `todoruleid:` a known miss, `todook:` a known false positive, and `ok:` a line that must not match. The engine's own comment calls `ok:` "mostly a comment" (https://github.com/semgrep/semgrep/blob/v1.189.0/src/engine/tests/Test_annotation.ml#L42-L57). `semgrep test` runs the rules in a directory on the file with the same base name (https://github.com/semgrep/semgrep/blob/v1.189.0/src/osemgrep/cli_test/Test_subcommand.ml#L26-L35). The rule YAML itself holds no examples. On a match the user sees the rule `id` and the `message`, with metavariables replaced by the matched text (`Arg to foo is $X`, https://github.com/semgrep/semgrep/blob/v1.189.0/cli/tests/default/e2e/rules/message_interpolation/interpolated_message.yaml), plus a fix if `fix` is set.

## gdtoolkit (gdlint)

gdlint 4.5.0 has no option to ban a call, method, signal, class or property. Its whole configuration is `DEFAULT_CONFIG`: a `disable` list, regexes for naming checks (`function-name`, `signal-name`, `class-name` and others), on/off checks (`unused-argument`, `no-else-return` and others), the class member order, numeric limits, and `excluded_directories` (https://github.com/Scony/godot-gdscript-toolkit/blob/4.5.0/gdtoolkit/linter/__init__.py#L24-L111). The naming checks are the only user-written matchers, and they are regexes on declared names. A search of the project's issues for "forbid", "banned", "disallow" and "restrict" returned nothing on 2026-12-12.

Exceptions are line comments `# gdlint: ignore=<check>[,<check>]` and range comments `# gdlint: disable=<check>` (https://github.com/Scony/godot-gdscript-toolkit/blob/4.5.0/gdtoolkit/linter/__init__.py#L155-L160 and #L187-L191). A problem prints as `<file>:<line>: Error: <description> (<check-name>)` (https://github.com/Scony/godot-gdscript-toolkit/blob/4.5.0/gdtoolkit/linter/problem_printer.py#L5-L14).

## Side by side

| Tool | Entry shape | Matchers per entry | Exception list | Match reads | Receiver chain | Wildcards | Entry has examples | Bad entry reported |
|---|---|---|---|---|---|---|---|---|
| ESLint properties | `{object?, property?, allowObjects?, allowProperties?, message?}` | 1 | in the entry: `allowObjects`, `allowProperties` | name as written | object must be a bare identifier | omit `object` or `property` | no | no |
| ESLint globals | `name` or `{name, message}` | 1 | none in the entry | scope-resolved global | only `window.X`-style with `checkGlobalObject` | no | no | no |
| ESLint syntax | `selector` or `{selector, message}` | 1 selector, which may combine conditions | `:not(…)` inside the selector | AST, names as written | spell out the AST | `*`, attribute regex | no | not checked for this report |
| ruff banned-api | `"dotted.path".msg = "…"` | 1 | none; `per-file-ignores`, `noqa` | import-resolved qualified name | head must be an import, a builtin, or a module-level class or function | no; module key covers submodules on import | no | no |
| clippy disallowed-* | `"path"` or `{path, reason?, replacement?, allow-invalid?}` | 1 | none; `#[allow]`, `#[expect]` | resolved `DefId`, typed receiver | irrelevant, typing decides | no | no | yes, warning unless `allow-invalid` |
| semgrep | rule with `pattern*`, `metavariable-*`, `paths` | many | `pattern-not`, `pattern-not-inside`, `paths.exclude`, `nosemgrep` | generic AST, import-resolved, typed where the language has types | `$X`, `...` in the pattern | `$X`, `...`, regex filters | in a separate test file with `ruleid:` / `ok:` | schema validation |
| gdlint | none | | | | | | | |

The "Bad entry reported" column records whether the tool warns when an entry names something that does not exist. Only clippy does. ESLint's properties and globals rules and ruff accept any string. Semgrep validates the rule against its schema; this report did not check whether it warns about a pattern that names an API that does not exist.
