---
icon: lucide/brain
---

# :lucide-brain: How gdarch works

This part of the site describes what happens during one `gdarch check`, and
names every entity involved along the way. It's for anyone who wants to
understand the tool or contribute to it.

> [!NOTE]
> These pages describe the code as it is today.
> [Not built yet](code.md#not-built-yet) lists the parts the spec plans that
> don't exist yet.

The terms follow the project glossary (`GLOSSARY.md` in the repository). The
full design is in the spec (`SPEC.md`).

It groups the entities into five domains, one page each. Each domain has a
color, and the diagrams use the same colors.

| Domain | Holds |
|---|---|
| :lucide-circle:{ .domain-project } [The project](project.md) | The project root and the project files |
| :lucide-circle:{ .domain-facts } [Script facts](facts.md) | What each script declares and the references it writes |
| :lucide-circle:{ .domain-graph } [The dependency graph](graph/index.md) | Dependencies, their [resolution](graph/resolution.md), [signal flows](graph/signals.md), tangles and the analyzed project |
| :lucide-circle:{ .domain-rules } [The rule model](rules.md) | Rules, their sources and levels |
| :lucide-circle:{ .domain-results } [Results](results.md) | Violations, the outcome, output, exit codes and errors |

## The pipeline

A check is a fixed sequence of stages. Each stage reads the output of the one
before it and never calls another stage. Only the entry point connects them.
In the chart, rectangles are stages, rounded boxes are what they produce,
and dashed boxes are what goes in and comes out.

```mermaid
flowchart TD
    paths[/"Paths on the<br>command line"/] --> findRoot["1 · Find the root"]
    findRoot --> root(["Project root"])
    root --> discovery["2 · Discovery"]
    discovery --> files(["Project files"])
    files -->|"only .gd files"| extraction["3 · Extraction<br>per script, in parallel"]
    extraction --> facts(["Script facts"])
    facts --> resolution["4 · Resolution"]
    files -->|"to resolve against"| resolution
    resolution --> dependencies(["Dependencies"])
    dependencies --> tangleDetection["5 · Tangle detection"]
    tangleDetection --> analyzed(["Analyzed project<br>files, dependencies, tangles"])
    analyzed --> rules["6 · Rules"]
    rules --> violations(["Violations"])
    violations --> counting["7 · Sorting<br>and counting"]
    counting --> outcome(["Outcome"])
    outcome --> output["8 · Output"]
    output --> result[/"Text on stdout<br>and an exit code"/]
    class findRoot,root,discovery,files dProject
    class extraction,facts dFacts
    class resolution,dependencies,tangleDetection,analyzed dGraph
    class rules,violations dRules
    class counting,outcome,output dResults
    class paths,result dNeutral
```

The same run, as the calls between the parts:

```mermaid
sequenceDiagram
    box rgb(from var(--neutral) r g b / 0.12) Entry point
        participant cli as Command line
        participant check as Check
    end
    box rgb(from var(--project) r g b / 0.16) The project
        participant discovery as Discovery
    end
    box rgb(from var(--facts) r g b / 0.16) Script facts
        participant extraction as Extraction
    end
    box rgb(from var(--graph) r g b / 0.16) Graph
        participant resolution as Resolution
    end
    box rgb(from var(--rules) r g b / 0.16) Rules
        participant rules as Rules
    end
    cli->>check: check game/
    check->>discovery: find the root
    discovery-->>check: project root
    check->>rules: build the rule list from gdarch.toml
    rules-->>check: rules and their levels
    check->>discovery: discover files, minus exclude
    discovery-->>check: project files
    rect rgb(from var(--error) r g b / 0.14)
        break no single root, an invalid config, or a file can't be read
            check-->>cli: error, exit code 2
        end
    end
    par each .gd file
        check->>extraction: path and bytes
        extraction-->>check: script facts
    end
    check->>resolution: files and facts
    resolution-->>check: analyzed project
    loop each rule
        check->>rules: analyzed project
        rules-->>check: violations
    end
    check->>check: sort and count
    check-->>cli: outcome
    Note over cli: output writes the text,<br>exit code 0 or 1
```

These properties hold across all stages:

- **Static.** gdarch reads files and never runs the game or the Godot editor.
- **Deterministic.** The same project always produces the same output, byte
  for byte. Every list is sorted before anyone reads it.
- **One reader per concern.** Only discovery touches the filesystem. Only
  extraction knows the GDScript parser. Only resolution looks across files.

## The model at a glance

Every entity of the five domains, and how many of each the others relate to.
Each domain's page describes the fields of its entities.

```mermaid
erDiagram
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
    class root,file dProject
    class facts,declaration,reference dFacts
    class dependency,tangle dGraph
    class rule,source dRules
    class violation,related,outcome,summary dResults
```

A tangle has at least two members, and a project file belongs to at most one
tangle. Only built-in rules cite sources. Each built-in cites at least one.

[A worked example](example.md) follows three scripts through every stage, and
[Where it lives in the code](code.md) maps each stage to its module.
