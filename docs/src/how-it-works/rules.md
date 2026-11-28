---
icon: lucide/scale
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
| strength | `verified` when the source states the practice the rule checks. The spec also plans `loose`, for sources that only point in its direction. |

The one built-in today is `dependency-cycle`. It flags each tangle, and cites
Robert C. Martin's Acyclic Dependencies Principle and import-linter's acyclic
siblings contract.

```mermaid
classDiagram
    class rule["Rule"] {
        <<interface>>
        ID
        check(analyzed project) violations
    }
    class builtIn["Built-in rule"] {
        ID
        sources
        description
    }
    class cycle["dependency-cycle"]
    class source["Source"] {
        title
        URL
        quote
        strength
    }
    class strength["Strength"] {
        <<enumeration>>
        verified
        loose, planned
    }
    rule <|.. builtIn : is a
    builtIn <|-- cycle
    builtIn "*" --> "1..*" source : cites
    source --> strength
    cssClass "rule,builtIn,cycle,source,strength" dRules
```

Project rules are the other kind of rule. A team writes them as `[[forbid]]`
tables in `gdarch.toml`: a regex that no line of the files they cover may
match. They cite no source, start at `error`, and have no docs page.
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
`extension_classes`. A dump fills that list. Run it in the project folder once
the library is built and the project is imported:

```sh
godot --headless --dump-extension-api
jq -r '.classes[] | select(.api_type == "extension") | .name' extension_api.json
```

A `[presets.<name>]` table is a custom preset: rule entries like `[rules]`,
and an optional `extends` that names one other preset. Each rule setting resolves on its own, and a later step wins:
the rule's default, the `extends` chain from its root down, the chosen preset,
then `[rules]`. A list replaces the earlier list. A setting on a rule that
resolves to `off` gives a config warning. An excluded file isn't a project file.
An `exclude` entry that removes no file gives a config warning on stderr,
and the warning doesn't change the exit code. `gdarch init` writes a starter
file. `schema/config-v1.json` describes the file's keys.
