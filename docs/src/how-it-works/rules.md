---
icon: lucide/scale
tags:
  - Explanation
---

# :lucide-scale: The rule model {.domain .domain-rules}

## Rule

A rule is one architectural check with a stable kebab-case ID, such as
`dependency-cycle`. A rule receives the whole analyzed project and adds the
violations it finds. Rules don't filter anything themselves, and they never
read files.

## Built-in rule, source and strength

A built-in rule ships with gdarch and cites at least one **source**: a
published reference that backs it. gdarch won't build if a built-in has no
source.

| Source field | Meaning |
|---|---|
| publisher | Who published the reference, such as Godot or GDQuest |
| title | The page or work, without the publisher |
| URL | Where to read it |
| quote | The sentence that states the practice |
| strength | `verified` when the source states the practice the rule checks, `loose` when it only points in its direction |
| note | What the reader should know about how the source backs the rule, such as "no number", or none |

Each built-in rule belongs to one family: coupling,
boundaries, node access or signals. [Rules](../rules/index.md) lists them by
family, and each rule's page shows its sources.

```mermaid
classDiagram
    accDescr: A built-in rule is a rule, which has an ID and a check from the analyzed project to violations. A built-in rule also has a family, presets and levels, and cites one or more sources. A family is coupling, boundaries, node access or signals. A source has a publisher, title, URL, quote and strength, which is verified or loose.
    class rule["Rule"] {
        <<interface>>
        ID
        check(analyzed project) violations
    }
    class builtIn["Built-in rule"] {
        ID
        family
        presets and levels
        sources
    }
    class family["Family"] {
        <<enumeration>>
        coupling
        boundaries
        node access
        signals
    }
    class source["Source"] {
        publisher
        title
        URL
        quote
        strength
    }
    class strength["Strength"] {
        <<enumeration>>
        verified
        loose
    }
    rule <|.. builtIn : is a
    builtIn --> family
    builtIn "*" --> "1..*" source : cites
    source --> strength
    cssClass "rule,builtIn,family,source,strength" dRules
```

Project rules are the other kind of rule. A team writes them as tables in
`gdarch.toml`: a `[[forbid]]` table names calls, class names, signal emits,
scene properties, field writes, methods, member variables and loads that the
files it covers must not hold, a `[[require]]` table names a call that each script which
declares a method or makes another call must also make, and a `[[companion]]`
table gives each source file a companion. They cite no source, start at
`error`, and have no docs page.
[Project rules](../project-rules.md) explains how to write one.

## Level

A level says how much a rule's violations count: `off`, `warn` or `error`.
Only `error` fails a check. Each rule's `Meta` lists the presets it's in and
its level in each one. A rule outside the chosen preset is `off`.

## Config

`gdarch.toml` sits next to `project.godot`, or at the path `--config` gives.
With no file, gdarch runs the `recommended` preset. The file sets the
`preset`, gives rules a level or settings under `[rules]`, and lists
gitignore patterns under `exclude` and GDExtension class names under
`extension-classes`.

> [!TIP]
> A dump fills `extension-classes`. Run it in the project folder once the
> library is built and the project is imported:
>
> ```sh
> godot --headless --dump-extension-api
> jq -r '.classes[] | select(.api_type == "extension") | .name' extension_api.json
> ```

A `[presets.<name>]` table is a custom preset: rule entries like `[rules]`,
and an optional `extends` that names one other preset. Each rule setting resolves on its own, and a later step wins:
the rule's default, the `extends` chain from its root down, the chosen preset,
then `[rules]`. A list replaces the earlier list. A setting on a rule that
resolves to `off` gives a config warning. An excluded file isn't a project file.
An `exclude` entry that removes no file gives a config warning on stderr,
and the warning doesn't change the exit code. `gdarch init` writes a starter
file. `schema/config-v4.json` describes the file's keys.
