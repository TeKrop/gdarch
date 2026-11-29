# What to learn from godot-gdscript-architecture-guard and godot-project-doctor

Research for [issue #108](https://github.com/TeKrop/gdarch/issues/108), read on 2026-11-22. It builds on [What to learn from gdhealth](https://github.com/TeKrop/gdarch/blob/research/gdhealth/research/gdhealth.md) and [What to learn from broquel](https://github.com/TeKrop/gdarch/blob/research/broquel/research/broquel.md). Neither is repeated here.

I read godot-gdscript-architecture-guard ("guard" below) from its PyPI sdist [`godot_gdscript_architecture_guard-0.1.6.tar.gz`](https://files.pythonhosted.org/packages/cb/72/37c73601ee3ed426fdbfa1b13d94922908bc347a73d8ad79853e260eef1c/godot_gdscript_architecture_guard-0.1.6.tar.gz) (sha256 `abf5966a…`, uploaded 2026-07-14). Its home is the `godot-gdscript-architecture-guard/` folder of [NonniGB/godot-production-toolkit](https://github.com/NonniGB/godot-production-toolkit). At commit [`853277e2`](https://github.com/NonniGB/godot-production-toolkit/tree/853277e26dfbb119bc14745c17efb97bf204c57f/godot-gdscript-architecture-guard), the last one to touch that folder, `scanner.py`, `reporting.py`, `config.py`, `cli.py`, `rule_help.py` and `models.py` are byte-identical to the sdist.

I read godot-project-doctor ("doctor" below) from its PyPI sdist [`godot_project_doctor-0.8.3.tar.gz`](https://files.pythonhosted.org/packages/ac/4f/90cd7b78997e8a54e2cdf9d4cdedc556384d93b44747563f63c891eb384b/godot_project_doctor-0.8.3.tar.gz) (sha256 `d19b845b…`, uploaded 2026-06-01). Its README points to `github.com/chamcat97/godot-project-doctor`. That repo returns 404 through the GitHub API, and the account has one unrelated public repo. So I could check neither its history nor its GitHub Action, and every doctor citation below is an sdist path and line.

There is a name clash to keep apart. NonniGB's toolkit also ships `godot-production-doctor` 0.2.4, which installs a command named `godot-project-doctor` and a Python package named `godot_project_doctor`. That is a different tool by a different author from the PyPI package `godot-project-doctor` 0.8.3, whose command is `gdoctor`. The ticket describes the second one, and nothing from the toolkit's README is attributed to it here. Installing both in one environment would clash on the `godot_project_doctor` package name.

I treated both downloads as untrusted data. I read them and did not install, import or run either. I skipped gdscript-code-graph and crapola/godot_dependency_graph, because no comparison below needed them. For one claim about Godot's `.import` format, I read Godot's `editor/file_system/editor_file_system.cpp` at `4.7-stable`.

## Answer

Both tools are regex scanners written in Python. Neither parses GDScript. Neither is a competitor for gdarch's graph. Each one has a few ideas worth taking, and doctor has one parsing bug worth learning from.

- **Guard is a policy checker with a thin graph.** A module boundary edge comes only from `preload("res://…")` or `load("res://…")` with a literal `res://` path. `extends`, `class_name` use, relative paths, `uid://` and scenes make no boundary edge. It has no cycle check at all. Its policy is a whitelist per module (`may_depend_on`), which can say "ui and gameplay may not use each other, both may use shared". gdarch's planned ordered layers (#54) can't say that, though SPEC §5.3 cites import-linter's independence contract for `layer-dependency`. Project rules can work around it, but clumsily (change 1). That is the most useful finding here.
- **Guard's autoload rule is per module.** `allowed_autoloads` lists which autoloads one module may touch. gdarch's `allowed-autoloads` lists which autoloads may exist at all. The two don't overlap. Since `autoload` is a gdarch dependency mechanism, `layer-dependency` (#54) covers the direction and `[[forbid]]` (#63) covers a per-folder ban.
- **Doctor's cycle check reports false cycles and misses real ones.** It joins every `ext_resource` and every literal `load()` into one graph, with no scene factory drop. So `x.tscn` attaching `x.gd`, which loads `x.tscn`, is an ERROR. Its depth-first search keeps a global `visited` set, so it misses some cycles while its docstring claims "all simple cycles". A cycle issue has no file, so neither the `addons/` default nor `ignore` globs can hide one. gdarch's tangle model, with the scene factory drop and the external-file rule, already avoids all three problems.
- **Doctor's `.import` reader never works on real files.** It looks for `uid=` and `source_file=` inside `[remap]`. Godot writes `source_file=` under `[deps]`. The test fixtures put both keys in `[remap]`, so the tests pass. The idea is still right. gdarch can map `x.png.import`'s `uid=` to `x.png` from the file name, which lets #61 tell a dangling `uid://` from an imported asset.
- **Both tools report "unused" files.** Guard lists unused scripts and resources as advice. Doctor has `UNUSED_SCRIPT`, `UNUSED_AUTOLOAD` and `UNUSED_ASSET_CANDIDATE` at WARNING. Both count "no incoming reference" rather than reachability from the main scene and autoloads, so a dead island of files that use each other passes. Both name dynamic `load(variable)` as a known false positive. Guard counts every quoted `res://…` string as a use, which is the right input. gdarch has no unused rule and no open issue for one. SPEC §5.1 needs a published source for every built-in, and I found none, so this is a question for a new issue, not a v1 rule.
- **Output and suppression ideas are small.** Both emit SARIF with no real line numbers: guard emits no region and doctor writes line 1 for every result. Doctor's baseline matches code, file and full message text, and it has per-code severity overrides. gdarch's planned baseline (#66) keys on a stable text per rule, which is sturdier. SARIF stays in v1.x.
- **Neither tool cites a published source** for any rule or threshold. Guard's hotspot score (`2 × incoming + outgoing + autoload references`, top 10) and doctor's 2048 px and 10 MB limits are their authors' choices.

Both are MIT. Guard has 7 releases from 2026-06-09 to 2026-07-14, inside a 167-commit repo with one human author. Doctor has 3 releases, all on 2026-06-01, and no reachable repo. Each one complements gdarch rather than competing with it. Guard overlaps on policy, but its edges are too few to enforce a policy. Doctor's asset, input-action and export checks sit outside gdarch's scope.

## Area by area

### Guard

| Guard check | Severity | gdarch rule or issue | Notes |
|---|---|---|---|
| `module_boundary_violation` | error | `layer-dependency` (#54), partly | Guard uses a whitelist graph per module, gdarch uses ordered layers. Guard's edges come only from literal `res://` load and preload. See change 1. |
| `autoload_access_violation` | warning | `layer-dependency` (#54) through the `autoload` mechanism, or `[[forbid]]` (#63) | Not `allowed-autoloads`, which governs which autoloads exist. Guard matches `\bName\b` over the whole text, comments and strings included, and takes the names from its config rather than from `project.godot`. |
| `unresolved_resource` | error | `missing-resource-path` (#61) | Guard checks only `preload` and `load` with a literal `res://` path, and doesn't strip comments. #61 covers more. |
| `module_path_without_scripts` | warning | SPEC §7.6 config error | gdarch makes a layer path that matches no file a config error, which is stricter. |
| `unowned_script` | warning | none, by design | SPEC §7.6 makes a file in no layer unrestricted. See change 9. |
| hotspots (advisory) | none | `fan-in`, `fan-out` | Guard keeps the top 10 by `2 × in + out + autoload refs`, with no threshold and no failure. It counts only `.gd` targets. |
| possible unused scripts and resources (advisory) | none | new | See change 5. |
| owner summaries, Mermaid module graph | none | #30 (parked) | A report feature, not a rule. |

### Doctor

| Doctor code | Severity | gdarch rule or issue | Notes |
|---|---|---|---|
| `CIRCULAR_DEPENDENCY` | ERROR | `dependency-cycle` | One issue per cycle found, not per tangle. It misses cycles, has no scene factory drop and can't be ignored. |
| `MISSING_EXT_RESOURCE` | ERROR | `missing-resource-path` (#61) | It skips an unknown `uid://`, as gdarch does. |
| `MISSING_MAIN_SCENE` | ERROR | `missing-resource-path` (#61) | It skips a `uid://` main scene. Its uid map couldn't resolve one anyway: it doesn't read the `uid` in a scene's own header. |
| `MISSING_AUTOLOAD` | ERROR | `missing-resource-path` (#61) | It skips `uid://` too. |
| `NO_MAIN_SCENE` | INFO | reject | Library projects have none. |
| `DUPLICATE_UID` | WARNING | already a stderr warning | gdarch warns on a shared uid, as it does on a duplicate `class_name`. |
| `UNUSED_SCRIPT` | WARNING | new | Counts `class_name` use with one regex over every `.gd`, `.tscn` and `.tres`, comments and strings included. |
| `UNUSED_AUTOLOAD` | WARNING | new | A whole-word search for the name in `.gd` files. |
| `UNUSED_ASSET_CANDIDATE` | WARNING | reject | Images and audio aren't graph vertices in gdarch. |
| `BROKEN_SIGNAL_CONNECTION` | WARNING | none, see change 10 | Greps the target script for `func <method>(`. |
| `UNDEFINED_INPUT_ACTION` | WARNING | reject | Not architecture. |
| `LARGE_TEXTURE`, `LARGE_AUDIO` | WARNING | reject | SPEC §1 leaves performance rules out of v1. |
| `NO_EXPORT_PRESETS` | INFO | reject | SPEC §1 leaves export checks out of v1. |
| `graph` and `context` commands | none | #30 (parked), reject | `context` writes a Markdown digest for chat agents. |

### Edges

| Edge | Guard | Doctor | gdarch |
|---|---|---|---|
| `preload("res://…")` literal | boundary edge and use | edge | `preload` |
| `load("res://…")` literal | boundary edge and use | edge | `load` |
| `ResourceLoader.load("res://…")` | no | edge | no, see change 3 |
| Relative path in `preload` or `load` | no | no, the regex needs `res://` | yes, resolved the way Godot does |
| `uid://` in a script | no | no, the regex needs `res://` | yes, through the uid table |
| `load(variable)` | ignored | ignored | `load` reference, counted as unresolved |
| `extends "res://…"` | counts as a use, no boundary edge | no | `extends` |
| `extends Name`, type hints, `Name.new()`, `is`, `as` | `class_name` only exempts from "unused" | regex word match, for "unused" only | `extends`, `class-ref` |
| Autoload use | `\bName\b` over the text, names from config | `\bName\b`, for "unused" only | `autoload`, resolved by name with scopes |
| Scene `ext_resource` | no, `.gd` only | edge for every type, textures included | `attaches`, `instances`, `resource-ref`, by uid first |
| `instance_placeholder` | no | no | `instances` |
| Any quoted `res://…` string | counts as a use | no | planned for #61, as a check, not a dependency |
| Uid table sources | none | `.uid` files, `.import` files (broken, see Evidence), `.godot/uid_cache.bin` | `.uid` files and each scene's and resource's header `uid` |
| Comments and strings | not stripped | whole-line and inline `#` comments stripped | parse tree |

### Config, output, suppression

| Area | Guard | Doctor | gdarch |
|---|---|---|---|
| Config file | `--config` TOML, required | `--config`, else `[tool.gdoctor]` in `pyproject.toml`, else `.gdoctor.toml` | `gdarch.toml` next to `project.godot`, or `--config` |
| Bad config | argparse error, exit 2 | silently falls back to defaults | config error, exit 2 |
| Thresholds | `HOTSPOT_LIMIT = 10`, hard-coded | `large_texture_dim = 2048`, `large_audio_bytes = 10 MB` | `fan-in` `max = 8`, `fan-out` `max = 10` |
| Published sources | none | none | one or more per rule (SPEC §5.1) |
| Path patterns | `fnmatch`, where `*` also matches `/` | `fnmatch` on each issue's file | gitignore syntax |
| Module overlap | first module in alphabetical order | not applicable | deepest match wins, a tie is a config error |
| `addons/` | scanned | `addons/` and `script_templates/` hidden by default, `--include-addons` | external files: counted, never flagged |
| Discovery skips | any path with a `.godot` part | `.git`, `.godot`, `.import`, `build`, `dist`, `node_modules` and five more, by name | dot folders, `.gdignore` folders, nested projects |
| Formats | text, json, markdown, sarif, mermaid | text, json, markdown, sarif. `graph`: text, mermaid | concise, full, json, github. SARIF in v1.x |
| Line numbers | never set | none, SARIF writes line 1 | every dependency has a line |
| Exit codes | 1 for findings at `--fail-on`, 2 for usage | 1 for findings and for "no `project.godot`", 2 for a missing folder | 0, 1, 2 with one meaning each |
| Suppression | `[ignore] paths` | `ignore` globs, `severity.CODE = "none"`, `--fail-on` | `exclude`, per-rule `exclude` and inline allows (#65) |
| Baseline | none | `[[baseline]]` entries matching code, file and full message | `gdarch-baseline.json` with a stable key per rule (#66) |
| JSON | `metadata.schema_version` "1.1", plus rule help text in each finding | `schema_version` "1.2", with a history table in the README | versioned, may change until v1.0 |

### Known false positives

| Tool and check | False positive | Cause |
|---|---|---|
| Doctor `CIRCULAR_DEPENDENCY` | A script that loads its own scene | No scene factory drop |
| Doctor `CIRCULAR_DEPENDENCY` | Two scenes that `load()` each other at run time | Treats every `load()` as a hard edge. gdarch counts it too, but as `load`, which a reader can tell apart. |
| Doctor `CIRCULAR_DEPENDENCY` | A cycle inside `addons/` | The issue has no file, so the default ignore can't match it |
| Doctor `BROKEN_SIGNAL_CONNECTION` | `method="hide"` or an inherited method | Only the target script's own `func` lines are searched. Its docs call this a false negative, but it flags a working connection. |
| Doctor and guard "unused script" | A script loaded by `load(variable)`, an editor tool script, an export plugin | No graph path to it |
| Doctor `UNUSED_AUTOLOAD` | An autoload reached only by `get_node("/root/Name")` | Name search only, as its own docs say |
| Guard `autoload_access_violation` | An autoload's name in a comment, string or local variable | Whole-text regex |
| Guard `unresolved_resource` | A `load("res://…")` inside a comment | No comment stripping |

The two "unused" checks also miss real cases. Guard exempts every file that declares a `class_name`. Doctor counts a name in a comment as a use.

## Evidence

Guard paths are relative to the sdist root `godot_gdscript_architecture_guard-0.1.6/`. They match [`853277e2`](https://github.com/NonniGB/godot-production-toolkit/tree/853277e26dfbb119bc14745c17efb97bf204c57f/godot-gdscript-architecture-guard). Doctor paths are relative to the sdist root `godot_project_doctor-0.8.3/`.

### Guard

- `src/godot_architecture_guard/scanner.py` L12 is `RESOURCE_RE`, the only source of boundary edges: `(?:preload|load)\(\s*["'](res://[^"']+)["']\s*\)`. L196-L235 checks each such target: missing means `unresolved_resource`, another module not in `may_depend_on` means `module_boundary_violation`. No file mentions `extends` or cycles.
- L13 and L268-L274 count any quoted `res://….gd` string as a use, for hotspots and "unused". L281-L290 read `.gd`, `.tscn`, `.tres`, `.cfg` and `project.godot` for that. L15 and L390 exempt every file with a `class_name`.
- L238-L261 is the autoload check, `re.search(rf"\b{name}\b", text)` over the raw text. `config.py` L27-L28 reads the names from `[autoloads] names`, not from `project.godot`.
- L41 sets `HOTSPOT_LIMIT = 10`. L358 computes `score = incoming * 2 + outgoing + autoload_refs`.
- L53 and L328-L329 are discovery: `rglob("*.gd")`, skipping only a path with a `.godot` part. L505-L510 gives a file to the first matching module, and `config.py` L16 sorts modules by name.
- `models.py` L23 declares `line`, and no code sets it. `reporting.py` L214-L226 writes SARIF results with no `region`.
- `cli.py` L43 is `--fail-on none|warning|error` and L62-L68 the exit code. L22 sends a policy error to `parser.error`, which exits 2.

### Doctor

- `src/godot_project_doctor/graph.py` L42-L48 builds the graph from every ref, keyed on `ref.path`, so a resolved `uid://` stays a separate node. L56-L66 claims "all simple cycles". L96-L145 keeps one `visited` set across starts and skips a visited neighbour that isn't on the current path. With A→B, B→C, C→A and A→C, it finds one of A→B→C and A→C→A and misses the other, depending on edge order.
- `checks.py` L145-L173 makes one `CIRCULAR_DEPENDENCY` per cycle, with `file=None`. `config.py` L115-L121 returns "not ignored" for a missing file, so `ignore_addons` and `ignore` never hide a cycle.
- `indexer.py` L43-L93 parses `[ext_resource]` headers with a regex and keeps every type. `gdscript.py` L44-L50 matches `preload`, `load` and `ResourceLoader.load` with a literal `res://` path, after stripping comments (L70-L94, L152-L158).
- `uid_map.py` L173-L207 reads `uid=` and `source_file=` only inside `[remap]`. Godot writes `source_file=` after `[deps]` (`editor/file_system/editor_file_system.cpp` at [`4.7-stable`](https://github.com/godotengine/godot/blob/4.7-stable/editor/file_system/editor_file_system.cpp#L2940-L3002), L2940, L2951, L2987, L3002). `tests/test_doctor.py` L2054 and later write both keys under `[remap]`, and L2068-L2072 assert that `[deps]` is ignored.
- `checks.py` L103-L104 and L124-L125 skip a `uid://` main scene or autoload. No doctor module reads a `[gd_scene …]` or `[gd_resource …]` header, so a scene's own `uid` never enters the uid map. `parser.py` L74 only matches autoloads with a `res://` path.
- `checks.py` L605-L662 collects `class_name` use with one word regex over all scripts, scenes and resources. L665-L724 is `UNUSED_SCRIPT`, which needs only one incoming ref. L727-L784 is `UNUSED_AUTOLOAD`.
- `checks.py` L525-L530 is the signal check, `^\s*(?:static\s+)?func\s+<method>\s*\(` in the target script only. L482-L483 and README L258 call inherited methods "false-negatives".
- `config.py` L99-L113 applies severity overrides, L129-L138 matches a baseline entry on code, file and message, and L184-L189 turns any TOML error into defaults. L91-L95 and L123-L126 hide `addons/` and `script_templates/`.
- `cli.py` L170-L175: a missing folder exits 2, a folder with no `project.godot` exits 1, the same code as findings. `reporter.py` L244 and L280 write `startLine: 1` for every SARIF result.
- `checks.py` L31-L32 hold the 2048 px and 10 MB defaults, with no cited source.

### gdarch

- `src/script/mod.rs` L244-L259 makes a `load` reference only when the callee is the bare name `load`. `ResourceLoader.load(...)` makes none.
- `src/graph/resolver.rs` L195 and `src/graph/mod.rs` L571 note that gdarch doesn't read `.import` files.
- SPEC §7.6 orders layers, lets a layer use any layer listed after it, and lets folders in one layer use each other. SPEC §5.3 cites "import-linter layers and independence contracts (verified)" for `layer-dependency`.
- SPEC §6 `[[forbid]]` with `paths` and `scan = "identifiers"` can ban one autoload's name in one folder.

### Licence and activity

- Guard: MIT, "Copyright (c) 2026 Godot GDScript Architecture Guard contributors". Releases 0.1.0 (2026-06-09) to 0.1.6 (2026-07-14). The toolkit repo has 167 commits, 166 of them by NonniGB, 2 stars and 1 open issue. Its last commit is 2026-07-14, and the guard folder has 8 commits. The toolkit holds 20 tool folders, most of them about release and CI evidence.
- Doctor: MIT, "Copyright (c) 2024 godot-project-doctor contributors". 3 releases (0.8.1, 0.8.2, 0.8.3) on 2026-06-01. The README links a GitHub repo, an Action and a Korean README. None of them is reachable, and the Korean README isn't in the sdist. 294 tests in one file.

## Open risks

- **Nothing was run.** Every claim comes from reading the code. The missed cycle in doctor and the scene factory false positive come from tracing `graph.py` and `indexer.py` by hand, not from a test run.
- **Doctor's repo may be private, not gone.** A later public repo could hold fixes that aren't on PyPI. PyPI's latest is 0.8.3.
- **`script_templates/` in gdarch is unchecked.** Doctor hides it by default. Godot script templates use placeholders such as `_BASE_`. If a project keeps templates in `res://script_templates/` without a `.gdignore`, gdarch would read them as project files and could count the placeholders as unresolved names. I didn't test this.
- **No published source for an unused-file rule.** I didn't search hard for one. A Godot docs page on project organization or on export filters may exist.

## Concrete changes for gdarch

1. **Follow-up for #54: express independent modules.** Guard's whitelist can say that `ui` and `gameplay` may not use each other. SPEC §7.6 layers can't: two folders in one layer may use each other, and two layers are always ordered. SPEC §5.3 cites import-linter's independence contract, which forbids exactly this. A workaround exists. A `[vars]` capture of `^class_name (\w+)` over `scripts/gameplay/` (§6.3, #64) feeds a `[[forbid]]` on `scripts/ui/` in `identifiers` mode, and a second `[[forbid]]` in `code` mode bans the literal `res://scripts/gameplay/` path. That takes two rules per direction and still misses autoload dependencies. Options for the built-in are an `independent = true` flag on a layer, or a separate `[[rules.layer-dependency.independent]]` list. Settle it before #54 is built.
2. **Tweak #61: read uids from `.import` files.** Map `x.png.import`'s `[remap] uid=` to `x.png` by dropping `.import` from the name. Don't copy doctor's `source_file=` lookup, which misses on real files. #61 can then flag a `uid://` that names nothing, instead of treating every unknown uid as an imported file. `.import` files are committed and read without the editor. Reject `uid_cache.bin`. It sits in `.godot/`, which discovery skips, and it depends on editor state.
3. **Tweak extraction: treat `ResourceLoader.load("…")` as `load`.** Doctor catches it, and gdarch makes no dependency from it today (`src/script/mod.rs` L252). `ResourceLoader.load_threaded_request("…")` can join it. Keep `change_scene_to_file("res://…")` out of the graph: a menu that opens a level, and a level that returns to the menu, would form a tangle that fails `dependency-cycle` in `recommended`. Let it feed #61's literal check and change 5 instead.
4. **Keep the scene factory drop and the tangle model.** Doctor shows what happens without them: false cycles on the most common scene idiom, missed cycles, and cycles that can't be ignored. Add doctor's scene factory case to the `dependency-cycle` docs as a reason for the drop, if it helps a reader.
5. **New issue, a question: an unused-file rule.** Both tools have one, and users will ask. gdarch could do it better: reachability from `run/main_scene`, the autoloads and a configured entry list, so dead islands are caught. #61's every-literal extraction would count `change_scene_to_file("res://…")` as a mention, and a non-zero count of non-literal `load()` calls could warn that the result is weak. The blocker is SPEC §5.1: a built-in needs a published source, and neither tool cites one. The question to settle is whether a source exists, or whether this waits for v1.x.
6. **No `unused-autoload` rule.** It would be the same rule as 5, applied to autoload files. Fold it into 5 if 5 goes ahead.
7. **SARIF, when it comes in v1.x: real regions and fingerprints.** Guard emits no region and doctor writes line 1 for every result. gdarch has a line for every dependency. Put the baseline key in `partialFingerprints`, so code scanning tracks a finding across line moves.
8. **Reject a baseline that matches message text.** Doctor's `[[baseline]]` breaks when a message's wording changes. #66's stable key per rule already avoids that.
9. **Reject warning on unlayered files.** Guard's `unowned_script` forces every file into a module. SPEC §7.6 chose "a file in no layer is unrestricted" so a team can adopt layers one folder at a time. Keep it.
10. **Reject a broken-signal-method rule for v1.** Doctor's grep flags engine and inherited methods. gdarch could check this correctly with its member walk once #62 lands. It guards runtime correctness rather than structure, though. Revisit in v1.x if users ask.
11. **Reject the rest:** `UNDEFINED_INPUT_ACTION`, `LARGE_TEXTURE`, `LARGE_AUDIO`, `NO_EXPORT_PRESETS`, `NO_MAIN_SCENE`, unused assets, `--fail-on` (levels do this job), `--format mermaid` and Markdown reports (#30, parked), and doctor's `context` command. Each is out of v1 scope in SPEC §1, or is already covered by levels or by #30.
