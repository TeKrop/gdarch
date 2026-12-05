---
icon: lucide/brain
tags:
  - Explanation
---

# :lucide-brain: How gdarch works

This part of the site describes what happens during one `gdarch check`, and
names every entity involved along the way. It's for anyone who wants to
understand the tool or contribute to it.

The terms follow the project glossary (`GLOSSARY.md` in the repository). The
full design is in the spec (`SPEC.md`).

It groups the entities into five domains, one page each. Each domain has a
color, and the diagrams use the same colors.

| Domain | Holds |
|---|---|
| :lucide-circle:{ .domain-project } [The project](project.md) | The project root, the project files and `project.godot` |
| :lucide-circle:{ .domain-facts } [Script facts](facts.md) | What each script and scene declares and the references it writes |
| :lucide-circle:{ .domain-graph } [The dependency graph](graph/index.md) | Dependencies, their [resolution](graph/resolution.md), [node paths](graph/node-paths.md), [signal flows](graph/signals.md), tangles and the analyzed project |
| :lucide-circle:{ .domain-rules } [The rule model](rules.md) | Rules, their sources and levels, and the config |
| :lucide-circle:{ .domain-results } [Results](results.md) | Violations, suppressions, the baseline, the focus, output, exit codes and errors |

## The pipeline

A check is a fixed sequence of stages. Each stage reads the output of the one
before it and never calls another stage. Only the entry point connects them.
In the chart, rectangles are stages, rounded boxes are what they produce,
and dashed boxes are what goes in and comes out.

```mermaid
flowchart TD
    accDescr: The pipeline from the paths on the command line to the text on stdout and the exit code, in 8 steps: find the root, read the config and the baseline, discover files and project.godot, extract facts per file in parallel, build the graph, run the rules, select the violations, and print the output. The config feeds levels and settings to the rules, and exclude and baseline to the selection.
    paths[/"Paths on the<br>command line"/] --> findRoot["1 · Find the root"]
    findRoot --> root(["Project root"])
    root --> settings["2 · Read the config<br>and the baseline"]
    settings --> config(["Config and<br>baseline entries"])
    config --> discovery["3 · Discovery<br>and project.godot"]
    discovery --> files(["Project files<br>and project settings"])
    files --> extraction["4 · Extraction<br>per file, in parallel"]
    extraction --> facts(["Script facts,<br>scene facts and uids"])
    facts --> building["5 · Graph building<br>resolution, node paths,<br>signals, tangles"]
    building --> analyzed(["Analyzed project"])
    analyzed --> rules["6 · Rules"]
    config -->|"levels and settings"| rules
    rules --> violations(["Violations"])
    violations --> selection["7 · Selection<br>exclude, allows,<br>baseline, focus"]
    config -->|"exclude and baseline"| selection
    selection --> outcome(["Outcome"])
    outcome --> output["8 · Output"]
    output --> result[/"Text on stdout<br>and an exit code"/]
    class findRoot,root,discovery,files dProject
    class extraction,facts dFacts
    class building,analyzed dGraph
    class settings,config,rules,violations dRules
    class selection,outcome,output dResults
    class paths,result dNeutral
```

These properties hold across all stages:

- **Static.** gdarch reads files and never runs the game or the Godot editor.
- **Deterministic.** The same project always produces the same output, byte
  for byte. Every list is sorted before anyone reads it.
- **One reader per concern.** Only discovery walks the project folder, and
  the config and baseline modules each read their own file. Only extraction
  knows the GDScript parser. Only graph building looks across files.

## The calls

The same run, as the calls between the parts. The entry point, `check` in
`src/lib.rs`, makes every call. It hands the middle of the run to `analyze`,
which the next two charts show step by step.

```mermaid
sequenceDiagram
    accDescr: The command line calls Check on game/. Check finds the root, reads the baseline entries, and asks Analyze for the violations and warnings of the project root. If any of these steps fails, Check returns an error and exit code 2. Otherwise the baseline splits the violations into accepted and stale, Check applies the focus and counts, and Output prints the text with exit code 0 or 1.
    box rgb(from var(--neutral) r g b / 0.12) Entry point
        participant cli as Command line
        participant check as Check
    end
    box rgb(from var(--neutral) r g b / 0.12) Analysis
        participant analyze as Analyze
    end
    box rgb(from var(--results) r g b / 0.16) Results
        participant baseline as Baseline
        participant output as Output
    end
    cli->>check: check game/
    check->>check: find the root
    check->>baseline: read the file
    baseline-->>check: entries
    check->>analyze: project root
    analyze-->>check: violations, warnings
    rect rgb(from var(--error) r g b / 0.14)
        break any step above fails
            check-->>cli: error, exit 2
        end
    end
    check->>baseline: violations
    baseline-->>check: accepted, stale
    check->>check: focus, counts
    check->>output: outcome
    output-->>cli: text, exit 0 or 1
```

### Reading the project

`analyze` first reads every file it needs. `gdarch baseline` calls it too,
with no focus.

```mermaid
sequenceDiagram
    accDescr: Analyze loads gdarch.toml from Config, then asks Discovery for the project settings in project.godot and for the project files. Extraction turns each .gd file into script facts and each .tscn and .tres file into scene facts, in parallel, and reads the uid of each .uid and .import file.
    box rgb(from var(--neutral) r g b / 0.12) Analysis
        participant analyze as Analyze
    end
    box rgb(from var(--rules) r g b / 0.16) Rules
        participant config as Config
    end
    box rgb(from var(--project) r g b / 0.16) The project
        participant discovery as Discovery
    end
    box rgb(from var(--facts) r g b / 0.16) Script facts
        participant extraction as Extraction
    end
    analyze->>config: load gdarch.toml
    config-->>analyze: config
    analyze->>discovery: read project.godot
    discovery-->>analyze: project settings
    analyze->>discovery: walk the root
    discovery-->>analyze: project files
    par each .gd file
        analyze->>extraction: bytes
        extraction-->>analyze: script facts
    end
    par each .tscn and .tres file
        analyze->>extraction: bytes
        extraction-->>analyze: scene facts
    end
    loop each .uid and .import file
        analyze->>extraction: bytes
        extraction-->>analyze: its uid
    end
```

With no `gdarch.toml`, the config is the `recommended` preset. The walk
skips what `exclude` removes, and also returns every path on disk, so
resolution can tell a missing file from one that isn't a project file.

### Running the rules

Then `analyze` builds the graph, runs every enabled rule on it, and hides
what the suppressions cover.

```mermaid
sequenceDiagram
    accDescr: Analyze passes the files, facts and uids to Graph building and gets the analyzed project back. Rules returns the enabled rules and their levels, then each enabled rule returns its violations. Analyze drops violations in external files, sorts them, and passes them to Suppressions, which returns what no suppression hides.
    box rgb(from var(--neutral) r g b / 0.12) Analysis
        participant analyze as Analyze
    end
    box rgb(from var(--graph) r g b / 0.16) Graph
        participant graph as Graph building
    end
    box rgb(from var(--rules) r g b / 0.16) Rules
        participant rules as Rules
    end
    box rgb(from var(--results) r g b / 0.16) Results
        participant suppress as Suppressions
    end
    analyze->>graph: files, script and scene facts, uids
    graph-->>analyze: analyzed project
    analyze->>rules: config, project
    rules-->>analyze: enabled rules, levels
    loop each enabled rule
        analyze->>rules: project
        rules-->>analyze: violations
    end
    analyze->>analyze: drop external files, sort
    analyze->>suppress: violations
    suppress-->>analyze: what no suppression hides
```

Before any rule runs, each rule reviews its settings against the project. A
glob that matches no file is an error or a warning there. [The dependency
graph](graph/index.md#building-the-graph) breaks graph building down the same
way, and [Results](results.md#selection) shows selection in order.

## The model at a glance

Every entity of the five domains, and how many of each the others relate to.
Each domain's page describes the fields of its entities.

```mermaid
erDiagram
    accDescr: The domain model. A project root holds project files. A script file has script facts, which declare declarations and write references. A reference may resolve to a dependency from one file to another, and a tangle has several files as members. A rule cites sources and reports violations on a file, each pointing to related places that may show a dependency. An outcome lists the violations and has a summary, and baseline entries accept violations.
    root["Project root"]
    file["Project file"]
    facts["Script facts"]
    declaration["Declaration"]
    reference["Reference"]
    dependency["Dependency"]
    tangle["Tangle"]
    rule["Rule"]
    source["Source"]
    violation["Violation"]
    related["Related place"]
    outcome["Outcome"]
    summary["Summary"]
    entry["Baseline entry"]
    root ||--o{ file : holds
    file ||--o| facts : "has, when it's a script"
    facts ||--o{ declaration : declares
    facts ||--o{ reference : writes
    reference ||--o| dependency : "resolves to"
    file ||--o{ dependency : "is the from of"
    dependency }o--|| file : "has as its to"
    tangle |o--|{ file : "has as members"
    rule }|--o{ source : cites
    rule ||--o{ violation : reports
    violation }o--|| file : "is reported on"
    violation |o--o| tangle : flags
    violation ||--o{ related : "points to"
    related |o--o| dependency : shows
    outcome ||--o{ violation : lists
    outcome ||--|| summary : has
    entry }o--o{ violation : accepts
    class root,file dProject
    class facts,declaration,reference dFacts
    class dependency,tangle dGraph
    class rule,source dRules
    class violation,related,outcome,summary,entry dResults
```

A tangle has at least two members, and a project file belongs to at most one
tangle. Only built-in rules cite sources. Each built-in cites at least one.

[A worked example](example.md) follows three scripts through every stage, and
[Where it lives in the code](code.md) maps each stage to its module.
