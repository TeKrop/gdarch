---
icon: lucide/map
---

# :lucide-map: Where it lives in the code

gdarch is written in Rust. Each stage is one module under `src/`. The types
that pass between stages live in `src/model.rs`, which depends on no other
module, and every stage depends only on it. The one exception is
`src/text.rs`, the parser for the text format that scenes, resources and
`project.godot` share, which both readers import. The other is
`src/engine.rs`, the embedded engine names, which `graph` and `rules` read.
`just arch` checks this.

| Stage or domain | Module | Main types |
|---|---|---|
| Entry point and exit codes | `src/main.rs`, `src/lib.rs` | `Outcome`, `Summary` |
| Root and discovery | `src/discover.rs` | `SourceFile` |
| Extraction | `src/script/` | `ScriptFacts`, `Declaration`, `Reference`, `Target`, `Mechanism` |
| `project.godot` | `src/project.rs` | `ProjectSettings`, `Autoload` |
| Scene extraction | `src/scene/` | `SceneFacts`, `ExtResource`, `SubResource`, `SceneNode`, `Connection`, `NodePathValue` |
| Resolution and tangles | `src/graph.rs` | `Dependency`, `Confidence`, `Project` |
| Engine names | `src/engine.rs`, `src/engine/*.txt` | |
| Rules | `src/rules/` | `Rule`, `Meta`, `Source`, `Strength` |
| Results | `src/model.rs` | `Violation`, `Related`, `Level` |
| Output | `src/output.rs` | |
| Config | `src/config.rs` | `Config`, `Preset`, `RuleEntry`, `RuleLevel` |
| Errors | `src/model.rs` | `Error`, `PathProblem`, `Warning` |

## Not built yet

The spec plans these, and these pages will describe them once they exist:

- Project rules.
- Suppressions and per-rule exclusions.
- The baseline (#66).
