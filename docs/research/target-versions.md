# How ruff, ty, pyrefly and import-linter handle target versions

Research for [How ruff, ty, pyrefly and import-linter handle target versions](https://github.com/TeKrop/gdarch/issues/248), checked on 2026-12-05. Its parent map is [Support Godot 4.8, and 4.5 and later if feasible](https://github.com/TeKrop/gdarch/issues/179). This file gives the facts to the tickets that decide: [How gdarch learns the project's Godot version](https://github.com/TeKrop/gdarch/issues/252), [How a rule and a preset declare Godot versions](https://github.com/TeKrop/gdarch/issues/253), and the storage tickets [#251](https://github.com/TeKrop/gdarch/issues/251) and [#255](https://github.com/TeKrop/gdarch/issues/255).

Sources read, each at the default branch's head on 2026-12-05:

- ruff and the ty crates inside it, [astral-sh/ruff at `123543c`](https://github.com/astral-sh/ruff/tree/123543c43b8b52bbc3737d1ea182c667a4b18811). ty's Rust code lives here.
- ty's docs, [astral-sh/ty at `540d14e`](https://github.com/astral-sh/ty/tree/540d14e838b1dab1d098e40892816699bf9b33d4).
- [facebook/pyrefly at `9af3f63`](https://github.com/facebook/pyrefly/tree/9af3f630d06d01419f103647b64c18e7d2ab4e92).
- [seddonym/import-linter at `4a2827d`](https://github.com/seddonym/import-linter/tree/4a2827d8453d361a105d3772467c87509f8bcf36) and the graph library it calls, [python-grimp/grimp at `dde21ee`](https://github.com/python-grimp/grimp/tree/dde21ee26acde02132a70220699657d3c1f05f93).
- typeshed's [`stdlib/VERSIONS`](https://github.com/python/typeshed/blob/b58c757d72b22ec66223429669a91a86fd18ec7d/stdlib/VERSIONS) at `b58c757`, the commit ty vendors according to its `source_commit.txt`.

Links below point at those commits, so the line numbers stay valid.

## Answer in short

- **Where the version comes from.** ruff and ty read an explicit key first (`target-version`, `environment.python-version`, or a CLI flag), then the lower bound of `requires-python` in `pyproject.toml`. ty then asks the Python environment. pyrefly skips `requires-python` and asks a Python interpreter. Each tool ends at a built-in default. import-linter has no target version at all.
- **How a rule declares its versions.** None of the four tools stores a version range in rule metadata. ruff gates a rule with an `if checker.target_version() >= PY39` in the code that calls it. ty and pyrefly get most version behavior from data, typeshed's `VERSIONS` file and the `sys.version_info` branches in its stubs. When the version rules a check out, the check is skipped with no message.
- **Version-tagged data.** typeshed's `VERSIONS` gives each module one line with a range such as `3.0-3.11`. ruff generates a Rust function with one arm for names in every version and one arm per version for the rest. ty zips the stubs into the binary at build time. pyrefly packs them as `tar.zst` and keeps `VERSIONS` uncompressed next to the archive.
- **Unknown versions.** ruff and ty reject an explicit version outside their list as a config error. For an inferred version they differ. ruff silently drops an unmatched `requires-python` and uses its default. ty rounds an old lower bound up to its oldest version, and it warns and uses its newest version when the environment reports one it doesn't know. pyrefly accepts any version from 3.5 up, newer ones included.
- **How docs show versions.** Every "since" or "Added in" on these tools' rule pages is the tool's own release, like gdarch's `Meta::since`. Python versions appear only in a rule's prose, in an "Options" list that names `target-version`, or on a separate feature-by-version page.
- **For gdarch.** Copy ty's resolution shape (explicit key, then the project file, then a default, with the source kept for messages). Copy ruff's split between a lenient parser version and a strict rule version. Store name tables as typeshed and ruff do, one shared set plus per-version differences. A version range in `Meta` would be new ground, not borrowed practice.

| | ruff | ty | pyrefly | import-linter |
|---|---|---|---|---|
| Explicit setting | `target-version`, `--target-version`, `per-file-target-version` | `environment.python-version`, `--python-version` | `python-version`, `--python-version` | none |
| Inference | `requires-python` lower bound | `requires-python` lower bound, then the environment's `pyvenv.cfg` or `lib/pythonX.Y` layout | the interpreter's `sys.version_info` | runs in the host interpreter |
| Default | 3.11 for rules, 3.15 for the parser | 3.15 | 3.13.0 | none |
| Version type in config | closed enum, `py37` to `py315` | closed enum, `3.7` to `3.15` | open `major.minor.micro`, at least 3.5 | none |
| Rule gating | `if` in the checker dispatch | typeshed data | typeshed data, some hard-coded checks | none |
| Unknown explicit version | config error | config error | accepted | not applicable |
| Unknown inferred version | silent fallback to the default | warning, then the newest version | accepted | not applicable |

## ruff

### Where the version comes from

ruff reads `target-version` from `ruff.toml` or `[tool.ruff]` in `pyproject.toml` ([`options.rs` L355-395](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_workspace/src/options.rs#L355-L395)). Its doc comment recommends `project.requires-python` instead, "as it's based on Python packaging standards, and will be respected by other tools", and says `target-version` wins when both are set.

When the key is missing from a `pyproject.toml`, `load_options` fills it from `requires-python` ([`pyproject.rs` L182-200](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_workspace/src/pyproject.rs#L182-L200)). The docs page [Inferring the Python version](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/docs/configuration.md#L307-L316) lists four cases. A config passed with `--config` gets no inference. A found `ruff.toml` borrows `requires-python` from a `pyproject.toml` in the same folder. A user-level config loses to the nearest project's `requires-python` ([`configuration.rs` L680-701](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_workspace/src/configuration.rs#L680-L701)). The page warns that in the last two cases the result depends on the folder you run ruff from.

`per-file-target-version` maps globs to versions for part of a project ([`options.rs` L397-418](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_workspace/src/options.rs#L397-L418)). PEP 723 scripts can also set `requires-python` inline, in preview.

`requires-python` is a range such as `>=3.9,<4`, so ruff takes its lowest bound. `get_minimum_supported_version` keeps the `==`, `~=`, `>` and `>=` specifiers, cuts each version to major and minor, and takes the smallest ([`pyproject.rs` L237-266](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_workspace/src/pyproject.rs#L237-L266)). The lowest bound is the right pick for a linter. Code that must run on 3.9 can't use a 3.10 feature, even if it also runs on 3.12.

### Two defaults

With no version found, ruff uses two different defaults. `TargetVersion` wraps `Option<PythonVersion>` and offers two methods ([`settings/mod.rs` L894-921](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_linter/src/settings/mod.rs#L894-L921)):

- `parser_version()` falls back to the newest version, 3.15. Its doc comment says this "will minimize version-related diagnostics when the Python version is unset".
- `linter_version()` falls back to `PythonVersion::default()`, which is 3.11 ([`python_version.rs` L99-103](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_python_ast/src/python_version.rs#L99-L103)).

The reason is the cost of each mistake. A parser that assumes too old a version reports valid code as a syntax error. A rule that assumes too new a version suggests a feature the user's Python may lack, such as `functools.cache`. The wrapper type is there so each caller has to pick one default by name. A bare `Option` would let a caller write `unwrap_or_default()` and get the wrong one without noticing. In Rust this pattern is called a newtype, a one-field struct whose only job is to give a value its own type and methods.

### How a rule uses the version

A ruff rule has no version field. Its metadata is a doc comment plus `#[violation_metadata(stable_since = "v0.0.225", category = ...)]`, where `stable_since` is the ruff release ([`lru_cache_with_maxsize_none.rs` L12-49](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_linter/src/rules/pyupgrade/rules/lru_cache_with_maxsize_none.rs#L12-L49)). The version check sits in the dispatcher that walks the syntax tree and calls each enabled rule ([`statement.rs` L175-184](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_linter/src/checkers/ast/analyze/statement.rs#L175-L184)):

```rust
if checker.is_rule_enabled(Rule::LRUCacheWithMaxsizeNone) {
    if checker.target_version() >= PythonVersion::PY39 {
        pyupgrade::rules::lru_cache_with_maxsize_none(checker, decorator_list);
    }
}
```

The `analyze` folder has 29 lines that read `target_version()`. An enabled rule that doesn't apply to the target version is skipped with no message. `ruff check --select UP` on a 3.8 project doesn't tell you that UP033 never ran. The check is a plain comparison because many of these rules apply from one version onward, and a few apply only below one (`< PY310`) or only inside a window of versions.

ruff keeps one declarative table, for syntax rather than rules. Each `UnsupportedSyntaxErrorKind` (the `match` statement, the walrus operator, `except*` and others) returns a `Change::Added(version)` or `Change::Removed(version)` from `changed_version`, and `is_unsupported` compares it with the target ([`error.rs` L1085-1155](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_python_parser/src/error.rs#L1085-L1155)). The parser collects these errors apart from real syntax errors, so a caller can ignore them.

### Version-tagged data

ruff's `is_known_standard_library(minor_version, module)` decides whether an import is from the standard library. A script generates it from the `stdlibs` package ([`generate_known_standard_library.py`](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/scripts/generate_known_standard_library.py#L48-L80)). The script writes one `matches!` arm `(_, "abc" | "ast" | ...)` with the names in every version, then one arm per minor version with the names only that version has ([`known_stdlib.rs`](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_python_stdlib/src/sys/known_stdlib.rs#L1-L7)). The shared arm takes lines 6 to 281. Each version arm is 40 to 50 lines. The data stays small because most names exist in every version.

### Unknown versions

The config type is a closed enum, `Py37` to `Py315`, with `#[serde(rename_all = "lowercase")]` ([`settings/types.rs` L26-67](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_linter/src/settings/types.rs#L26-L67)). serde, the library that reads TOML into Rust types, rejects `target-version = "py316"` because no variant has that name. A closed enum also makes every `match` on it list each version, so adding a version makes the compiler point at each place to update.

The syntax tree uses an open struct, `PythonVersion { major: u8, minor: u8 }`. Its doc comment says it "does not necessarily represent a Python version that we actually support" ([`python_version.rs` L3-12](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_python_ast/src/python_version.rs#L3-L12)). Converting it back to the enum fails with "unrecognized python version".

An inferred version is treated more loosely. `get_minimum_supported_version` ends with `PythonVersion::iter().find(|version| Version::from(*version) == minimum_version)`, an exact match. A `requires-python = ">=3.6"` or `">=3.16"` matches nothing, so ruff uses its default and logs only at debug level.

### Docs

A rule page lists `target-version` under `## Options` when the rule reads it, as in the example above, and says in prose which Python version the rule is about ("Since Python 3.9, `functools.cache` can be used..."). The page's version badge is `stable_since`, the ruff release.

## ty

### Where the version comes from

ty's docs page [Python version](https://github.com/astral-sh/ty/blob/540d14e838b1dab1d098e40892816699bf9b33d4/docs/python-version.md) and the option's doc comment ([`options.rs` L1044-1076](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/options.rs#L1044-L1076)) give this order:

1. `--python-version` or `environment.python-version` in `ty.toml` or `[tool.ty]`.
2. The lower bound of `project.requires-python`.
3. The version of the configured or discovered Python environment, from its `pyvenv.cfg` or from a `lib/python3.X/site-packages` folder.
4. The default, 3.15.

The code follows that order. `apply_requires_python` does nothing when the option is set ([`options.rs` L183-200](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/options.rs#L183-L200)). The environment is asked only when no version is configured ([`options.rs` L357-370](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/options.rs#L357-L370)). The default is `PythonVersion::latest_ty()`, not ruff's 3.11 ([`version.rs` L81-88](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_site_packages/src/version.rs#L81-L88)). A type checker that assumes the newest version reports the fewest missing names, the same reason ruff's parser takes the newest.

Every resolved version carries its source, `PythonVersionWithSource { version, source }`. The source is the CLI, a config file with the key's text range, script metadata, `pyvenv.cfg`, the folder layout, or the default. ty uses it in messages. When a diagnostic depends on the version, `add_inferred_python_version_hint_to_diagnostic` adds a line such as "Python 3.12 was assumed when resolving imports because of your configuration file(s)", and points at the key when it can ([`diagnostic/mod.rs` L50-90](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_python_semantic/src/diagnostic/mod.rs#L50-L90)).

### How a rule uses the version

ty's `LintMetadata` holds a name, a summary, docs, a default level, a status and the declaring file and line ([`lint.rs` L11-31](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_python_semantic/src/lint.rs#L11-L31)). It has no version field. Version behavior comes from what the stubs say for that version. `import tomllib` on 3.10 is an `unresolved-import` because `VERSIONS` lists `tomllib: 3.11-`, and `sys.abi_info` on 3.14 is a `missing-attribute` because the stub defines it under `if sys.version_info >= (3, 15):`. The docs page shows both cases. The rules stay version-free, and the data changes per version.

### Version-tagged data

typeshed's `VERSIONS` file is the standard format. Its header explains it ([`VERSIONS` L1-18](https://github.com/python/typeshed/blob/b58c757d72b22ec66223429669a91a86fd18ec7d/stdlib/VERSIONS#L1-L18)). Each line is `module: X.Y-` (added in X.Y, still there) or `module: X.Y-A.B` (removed after A.B), such as `tomllib: 3.11-` and `distutils: 3.0-3.11`. A submodule without its own line shares its parent's range. Ranges for Python versions typeshed no longer supports "are generally accurate but we do not guarantee their correctness". Finer changes, to a class's members for example, sit in the stubs as `if sys.version_info >= (3, 11):` blocks. 279 of the 753 `.pyi` files under `stdlib/` contain at least one such check.

ty parses `VERSIONS` into a map from module name to `PyVersionRange`, an enum of `AvailableFrom(RangeFrom)` and `AvailableWithin(RangeInclusive)` ([`typeshed.rs` L70-110 and L226-238](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_module_resolver/src/typeshed.rs#L70-L110)). `query_module` answers `Exists`, `DoesNotExist` or `MaybeExists`. The third answer covers a submodule that has no line of its own but whose parent exists on that version. If the vendored file fails to parse, ty panics, because the file ships inside the binary and a test parses it ([`typeshed.rs` L13-20](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_module_resolver/src/typeshed.rs#L13-L20)).

A build script (`build.rs`, Rust code that Cargo runs before it compiles the crate) zips the whole typeshed folder, and the crate embeds the zip ([`ty_vendored/build.rs` L1-40](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_vendored/build.rs#L1-L40)). ty keeps one copy of typeshed for every Python version. The ranges and the `sys.version_info` checks choose what each version sees.

### Unknown versions

`environment.python-version` is a closed enum, `SupportedPythonVersion`, renamed `"3.7"` to `"3.15"` for serde ([`python_version.rs` L7-52](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/python_version.rs#L7-L52)). Any other value fails as a config error.

`requires-python` goes through `resolve_requires_python_lower_bound` ([`pyproject.rs` L72-129](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/pyproject.rs#L72-L129)). It takes the first supported version at or above the lower bound, so `>=3.6` becomes 3.7. A bound above every supported version, or a range with no lower bound, is an error. That error goes through a `MisconfigurationStrategy` ([`metadata.rs` L151-157](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata.rs#L151-L157), [`strategy.rs` L1-50](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_module_resolver/src/strategy.rs#L1-L50)). It fails under `FallibleStrategy`, and under `UseDefaultStrategy` it falls back and logs at debug level. The language server uses the second, so a bad setting doesn't break the editor. The trait's signature makes every fallible call choose between the two.

A version from the environment is checked last. `PythonVersionResolution` tells `Configured` from `Inferred`, and only an inferred version may be unsupported ([`options.rs` L737-765](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/options.rs#L737-L765)). Then ty warns "Ignoring unsupported inferred Python version `3.16`; ty will use Python 3.15 instead", lists the expected versions, and says how to set the option ([`options.rs` L787-812](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ty_project/src/metadata/options.rs#L787-L812)). The split makes sense. A user who typed a wrong value should fix it. A user whose virtual environment runs a Python newer than ty didn't choose anything, and blocking the run would not help them.

ty also has a third tier, versions you can select but ty doesn't fully support. It "officially supports type checking code that targets Python 3.10 and later". It accepts 3.7 to 3.9 but "may produce false positives or false negatives for standard-library APIs".

### Docs

The rules reference shows "Default level", then "Added in 0.0.64" with a link to the ty release, then links to related issues and the source ([`rules.md` L8-9](https://github.com/astral-sh/ty/blob/540d14e838b1dab1d098e40892816699bf9b33d4/docs/reference/rules.md#L8-L9)). Python versions appear only in examples. The Python version page explains the concept once for all rules.

## pyrefly

### Where the version comes from

`python-version` in `pyrefly.toml` or `[tool.pyrefly]`, or `--python-version`, is "a string of the format `<major>[.<minor>[.<micro>]]`" ([`configuration.mdx` L451-464](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/website/docs/configuration.mdx#L451-L464)). When it is unset, pyrefly finds a Python interpreter and reads its `sys.version_info[:3]` ([Environment Autoconfiguration, L1844-1891](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/website/docs/configuration.mdx#L1844-L1891)). It tries interpreter flags, interpreter config keys, the IDE's interpreter, an active venv or conda environment, a `.venv` near the project, then `python3` on `PATH`. The fallback is 3.13.0 ([`sys_info.rs` L57-65](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/crates/pyrefly_python/src/sys_info.rs#L57-L65)).

pyrefly doesn't read `requires-python` from a project's `pyproject.toml`. The only Rust file that mentions it reads PEP 723 script metadata to find an interpreter ([`script.rs`](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/crates/pyrefly_config/src/environment/script.rs)).

### How a rule uses the version

Like ty, pyrefly takes most version behavior from typeshed. `BundledTypeshedStdlib::find_for_python_version` returns no module when its `VERSIONS` range excludes the target ([`typeshed.rs` L324-353](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/pyrefly/lib/module/typeshed.rs#L324-L353)). A few checks are hard-coded. pyrefly looks up `types.UnionType` only when `version.at_least(3, 10)` and `string.templatelib.Template` only from 3.14 ([`stdlib.rs` L303-311](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/crates/pyrefly_types/src/stdlib.rs#L303-L311)). A t-string on an older target is then reported as "t-strings are only available in Python 3.14+" ([`expr.rs` L1685-1693](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/pyrefly/lib/alt/expr.rs#L1685-L1693)). Error kinds carry no version field.

### Version-tagged data

The build script packs the stubs into a `tar.zst` archive (zstd compression) and writes `VERSIONS` to a separate file. The crate embeds the archive, an uncompressed index of its paths, and `VERSIONS` "uncompressed so it can be read without touching the archive" ([`pyrefly_bundled/src/lib.rs` L18-27](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/crates/pyrefly_bundled/src/lib.rs#L18-L27)). The index lets pyrefly list files without unpacking. `preload` exists to decompress the stubs ahead of the first lookup. A custom `typeshed-path` is filtered by its own `VERSIONS` file, and one without that file isn't filtered at all, with a logged warning ([`configuration.mdx` L603-620](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/website/docs/configuration.mdx#L603-L620)).

### Unknown versions

`PythonVersion` is an open struct of three `u32` numbers. Parsing rejects only text it can't read and versions below `MINIMUM_SUPPORTED`, 3.5.0, because "the bundled typeshed does not define core classes such as `str` for older versions" ([`sys_info.rs` L51-110 and L165-169](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/crates/pyrefly_python/src/sys_info.rs#L51-L110)). There is no upper bound. Python 3.20 is accepted and acts as "newer than everything", since `3.0-` ranges and `>= (3, 15)` checks are all true for it. This works because new Python versions mostly add names, and the open ranges carry forward.

### Docs

pyrefly's docs mark their own changes with a `<Since version="1.5.0">` component that shows a badge and greys the text out on docs for older releases ([`Since.tsx`](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/website/src/components/Since.tsx)). The version is pyrefly's, not Python's. Python versions get their own page, [Typing Features and PEPs](https://github.com/facebook/pyrefly/blob/9af3f630d06d01419f103647b64c18e7d2ab4e92/website/docs/python-features-and-peps.mdx), a table of features with an "Introduced in" column.

## import-linter

import-linter has no target-version setting, and its contracts have no version field. It runs inside the Python interpreter of your project. It builds its graph with grimp ([`building.py` L9-21](https://github.com/seddonym/import-linter/blob/4a2827d8453d361a105d3772467c87509f8bcf36/src/importlinter/adapters/building.py#L9-L21)). grimp finds each root package with `importlib.util.find_spec`, which searches that interpreter's `sys.path` ([`packagefinder.py` L18-25](https://github.com/python-grimp/grimp/blob/dde21ee26acde02132a70220699657d3c1f05f93/src/grimp/adaptors/packagefinder.py#L18-L25)). grimp parses imports with ruff's `parse_module` ([`import_parsing.rs` L41](https://github.com/python-grimp/grimp/blob/dde21ee26acde02132a70220699657d3c1f05f93/rust/src/import_parsing.rs#L41)), which fails only on real syntax errors ([`lib.rs` L113-119 and L544-550](https://github.com/astral-sh/ruff/blob/123543c43b8b52bbc3737d1ea182c667a4b18811/crates/ruff_python_parser/src/lib.rs#L113-L119)). So import-linter reads code of any Python version.

It needs nothing more because its contracts are about the project's own modules, whose names don't depend on the Python version. The only versions in the repo are its own supported Pythons, kept in `pyproject.toml` classifiers and `requires-python` ([`contributing.md` L157-163](https://github.com/seddonym/import-linter/blob/4a2827d8453d361a105d3772467c87509f8bcf36/docs/contributing.md#L157-L163)). This is the closest match to gdarch's coupling and boundary rules, which reason about `res://` paths, not engine names.

## What maps to gdarch

### Rules

- No tool puts a version range in rule metadata, so a `godot` range in `Meta` would be gdarch's own design for #253. The closest prior art is ruff's `changed_version`, a function from an item to `Added(version)` or `Removed(version)`. A pair of `Option<GodotVersion>` bounds (first version, last version) would cover the same cases.
- The usual way to gate a rule is to have it ask the version-tagged data (a name table) instead of comparing version numbers. Most gdarch rules that care about the Godot version care because a class, member or virtual method exists or not, which the engine name tables already answer. A version check in `Meta` is only needed when a rule's meaning changes between versions, not just the names it looks up.
- Every surveyed tool skips an enabled check that doesn't apply, with no message. A `--select` or a preset that turns on such a rule is never an error. That points #253 towards "skip silently", maybe with a debug log, and away from a config error.
- `Meta::since` stays the gdarch release, as ruff's `stable_since`, ty's "Added in" and pyrefly's `<Since>` are.

### Presets

- No tool varies its default rule set or levels by language version. ruff's and ty's defaults are the same for 3.8 and 3.14. Nothing here supports per-version preset levels for #253.

### Engine name tables

- typeshed's `VERSIONS` and ruff's `known_stdlib.rs` keep one entry per name and attach versions only to the names that differ. For gdarch that means one shared table plus per-version additions and removals, or one table with a `4.7-` style range per name. Both fit the diff option of #255 and the measurements of #251.
- If gdarch compresses, pyrefly's layout shows how to keep startup cheap. It keeps the small index uncompressed and decompresses the large data once. ty zips in `build.rs`. gdarch's current `include_str!` of plain text (a macro that pastes a file's text into the binary as a string at compile time) is the simplest option, and every tool here starts from embedded data the same way.
- ruff generates its table with a script, as `just engine-names` does, and ty tests that its vendored `VERSIONS` file parses. A test that parses the embedded tables and checks them against the pinned JSON matches the test #179 lists as not yet specified.

### Learning the version and unknown versions

- ty's resolution order maps directly. An explicit key or flag comes first if #252 wants an override, then the project file, then a default. For gdarch the project file is `project.godot`'s `config/features`, whose exact format is #247's question. `requires-python` is a range and needs a lower-bound rule. If `config/features` names a single Godot version, gdarch needs none of that.
- Keep the source with the version, as ty's `PythonVersionWithSource` does, so a violation or a warning can say "Godot 4.7 was assumed because of `config/features` in `project.godot`".
- Treat a version the user typed and a version gdarch found differently, as ty does. A wrong value in `gdarch.toml` or on the command line is a config error. A `project.godot` from a Godot newer than gdarch knows gets a warning, and gdarch uses its newest version. Older than the minimum is closer to ty's `NoSupportedVersion` error, or ty's round-up to the oldest known version.
- Avoid ruff's quiet fallback for inferred versions. A `requires-python` it can't match gives a 3.11 run with only a debug log, and the user never learns why a rule didn't fire.
- Consider ruff's two defaults for a missing key. The parser and scene reader could accept the newest syntax, so no valid file fails to parse, while version-dependent rules use a stated default.
- ty's "selectable but not officially supported" tier (3.7 to 3.9) is one way to handle Godot 4.6 if it proves cheap but not fully audited. gdarch would accept it and document the gaps.
- Use a closed Rust enum for supported Godot versions, as ruff's and ty's config types are. serde rejects unknown names, and the compiler lists every `match` to update when 4.9 arrives. An open `{ major, minor }` struct is still useful for the raw value read from `project.godot`, before gdarch knows whether it supports it.

### Docs

- Rule pages in these tools show only the tool's own "since". A target version shows up in a rule's prose, in ruff's `## Options` list, or on a separate page such as ty's Python version page or pyrefly's PEPs table. For gdarch that suggests one guide page on Godot versions, plus a version line on a rule page only for rules that actually differ.

## What doesn't map

- Range parsing for `requires-python` (lower bound, `~=`, `>` without a patch number) exists because packaging specifiers are ranges. It matters only if `config/features` turns out to hold more than one version.
- `per-file-target-version` and PEP 723 inline script metadata. A Godot project runs on one engine version, and a single script can't target another.
- Interpreter and virtual environment discovery. gdarch doesn't run Godot, and asking a Godot binary for its version would add a dependency on an installed engine.
- ty's `MisconfigurationStrategy`. gdarch has no language server. The idea is still worth keeping if it gets one, since an editor should fall back where the CLI fails.
- `sys.version_info` branches in stubs. Godot's `extension_api.json` has one file per version and no conditionals, so per-version tables replace them.
- typeshed's caveat that ranges for old Python versions are "generally accurate" but not guaranteed. gdarch generates each table from that version's own `extension_api.json`, so each table is exact for its version.
