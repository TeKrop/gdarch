---
icon: lucide/map
tags:
  - Explanation
---

# :lucide-map: Where it lives in the code

gdarch is written in Rust. Each stage is one module under `src/`. The types
that pass between stages live in `src/model/`, which depends only on
`src/engine.rs`, for the Godot version the analyzed project records. A stage
depends on `model` and on nothing else, with these exceptions:

- `scene` and `project` import `src/text.rs`, the parser for the text format
  that scenes, resources and `project.godot` share.
- `graph`, `rules`, `scene` and `build` read `src/engine.rs`: `GodotVersion`
  and the embedded engine names of each version.
- `rules` reads `config` to build each rule's settings, and calls `graph`'s
  Tarjan's algorithm for `folder-cycle`.
- `suppress` reads `config` for the per-rule `exclude` lists, and `rules` to
  warn on an inline allow that names an unknown rule.
- `docs` reads `config` and `rules` to render the rule pages and the config
  schema.

Tests may import any module. `strata.toml` lists these dependencies, and
`just arch` checks them.

| Stage or domain | Module | Main types |
|---|---|---|
| Entry point and exit codes | `src/main.rs`, `src/lib.rs` | `Outcome`, `Summary` |
| Root and discovery | `src/discover.rs` | `SourceFile` |
| Extraction | `src/script/` | `ScriptFacts`, `Declaration`, `Reference`, `Target`, `Mechanism`, `NodeAccess`, `SignalUse` |
| `project.godot` | `src/project.rs` | `ProjectSettings`, `Autoload` |
| Scene extraction | `src/scene/` | `SceneFacts`, `ExtResource`, `SubResource`, `SceneNode`, `Connection`, `NodePathValue` |
| Resolution and tangles | `src/graph/` | `Dependency`, `Confidence`, `Project` |
| Node paths and signals | `src/graph/node_paths/` | `SignalFlow`, `ComposedNode` |
| Missing paths | `src/graph/missing.rs` | `MissingPath`, in `src/model/analysis.rs` |
| Loaded files | `src/graph/loads.rs` | `Load`, in `src/model/analysis.rs` |
| Engine names | `src/engine.rs`, `src/engine/<version>/*.txt` | `GodotVersion` |
| Rules | `src/rules/` | `Rule`, `Meta`, `Source`, `Strength` |
| Project rules | `src/rules/forbid/`, `src/rules/require.rs`, `src/rules/companion.rs`, `src/config/forbid.rs`, `src/config/require.rs`, `src/config/companion.rs` | `ProjectRule`, `RequireRule`, `CompanionRule` |
| Results | `src/model/violation.rs` | `Violation`, `Related`, `Level` |
| Suppressions and exclusions | `src/suppress.rs`, `src/script/comments.rs` | `Suppression`, `Comments` |
| Baseline | `src/baseline.rs`, `src/model/baseline.rs` | `BaselineEntry`, `Amount`, `StaleEntry` |
| Output | `src/output/` | `Format`, `Report` |
| Config | `src/config/` | `Config`, `Preset`, `RuleEntry`, `RuleLevel` |
| Errors | `src/model/error.rs` | `Error`, `PathProblem`, `Warning` |
| Docs and `gdarch rule` | `src/docs/` | |

`src/graph/` splits resolution into parts. `resolver/` resolves one
reference through the class, autoload, uid and file tables. `node_paths/`
resolves node lookups against each scene's composed tree, and its
`signals.rs` builds the `signal-connect` dependencies and the signal flows.
`tangles.rs` finds tangles, `loads.rs` finds the file each load names, and
`missing.rs` finds resource paths that name nothing on disk. `receivers.rs`
resolves the member chains and elements that `member-by-name` reads.
