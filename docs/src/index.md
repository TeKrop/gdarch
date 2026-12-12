# ![gdarch, the Godot architecture linter](assets/gdarch-banner.svg)

<p align="center">
<a href="https://godotengine.org/"><img src="https://shields.tekrop.fr/badge/Godot-4.7%20%7C%204.8-478cbf?logo=godotengine&logoColor=white" alt="Godot 4.7 and 4.8"></a>
<a href="https://github.com/TeKrop/gdarch/actions/workflows/ci.yml"><img src="https://shields.tekrop.fr/github/actions/workflow/status/TeKrop/gdarch/ci.yml?branch=main&label=CI" alt="CI"></a>
<a href="https://crates.io/crates/gdarch"><img src="https://shields.tekrop.fr/crates/v/gdarch" alt="crates.io"></a>
<a href="https://tekrop.itch.io/gdarch"><img src="https://shields.tekrop.fr/badge/itch.io-gdarch-fa5c5c?logo=itchdotio&logoColor=white" alt="itch.io"></a>
<a href="https://crates.io/crates/gdarch"><img src="https://shields.tekrop.fr/crates/msrv/gdarch" alt="MSRV"></a>
<a href="https://tekrop.github.io/gdarch/"><img src="https://shields.tekrop.fr/badge/documentation-yes-brightgreen" alt="Documentation"></a>
<a href="https://github.com/TeKrop/gdarch/blob/main/LICENSE"><img src="https://shields.tekrop.fr/crates/l/gdarch" alt="License: MIT"></a>
</p>

gdarch checks the architecture of a Godot 4.7 and 4.8 project. It reads the project's `.gd`, `.tscn` and `.tres` files and `project.godot`, builds the graph of which files depend on which, and flags the structure that published Godot advice warns against, such as files that depend on each other in a cycle. It never runs the game, and the same project always gives the same report.

Here an autoload, `events.gd`, preloads the HUD script, and the HUD script uses the autoload by its name, `Events`:

<div class="termy" markdown>

```console
$ gdarch check hud.gd
events.gd: error[dependency-cycle] 2 files depend on each other through 2 dependencies: events.gd -> hud.gd -> events.gd
    events.gd:2 -> hud.gd (preload)
    hud.gd:4 -> events.gd (autoload)

Checked 21 files (18 gd, 3 tscn) in 0.00s
Found 1 error
Read the rule with gdarch rule dependency-cycle
```

</div>

Naming `hud.gd` makes gdarch report only the violations that touch it, so this one sits on `events.gd`, the first file of the tangle. The check still reads the whole project.

## What gdarch means by architecture

gdarch looks at how a project's files depend on each other. A script depends on another when it extends it, names its `class_name`, preloads or loads it, or uses it as an autoload. A scene depends on the scripts it attaches, the scenes it instances and the resources it references. A node path and a signal connection made in code are dependencies too, which gdarch infers. Every dependency goes into one graph, and the rules read that graph.

The shape of that graph decides how far a change reaches. A change to a file that many others use can break them all, and files in a cycle can't be read, tested, reused or moved apart. Godot's [Scene organization](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) page asks for the opposite: "If at all possible, you should design scenes to have no dependencies."

## What gdarch checks

The built-in rules come in four families:

- [Coupling](rules/coupling/index.md) covers how files depend on each other. It flags cycles, files that many others use or that use many others, global state and deep inheritance.
- [Boundaries](rules/boundaries/index.md) covers which files may use which. It checks the layers, ports, protected files and forbidden uses that you declare in the rules' settings, uses of private members, and `res://` or `uid://` paths that name nothing.
- [Node access](rules/node-access/index.md) covers how a script reaches other nodes, and how much of the scene tree's shape it then depends on. Godot's docs warn that a node whose script refers to its parent can't easily move to another place in the scene tree.
- [Signals](rules/signals/index.md) covers how scripts connect and emit signals: by name instead of by the signal itself, re-emitted through two or more parents in a row, or declared on an event bus when only one scene and its child use it.

Each rule page says why the rule exists and which published advice it rests on. [Sources](sources.md) lists that advice by publisher.

## Where to go next

- [Getting started](getting-started.md): install gdarch, run it on a project, read its exit codes, and adopt it on a project with old violations.
- [Presets](presets.md): the rule sets you can start from.
- [Configuration](config.md): every key of `gdarch.toml`.
- [Suppressions and baseline](suppressions.md): accept a violation in place, for some files, or until the code changes.
- [Output formats and exit codes](output.md): every `--format`, the JSON schema and what each exit code means.
- [Command line](cli/index.md): every command and option.
- [Rules](rules/index.md): every built-in rule and its page.
- [How gdarch works](how-it-works/index.md): the stages of a check and every entity they pass along.
- [Sources](sources.md): the published advice each rule rests on, by publisher.
- [Contributor guide](contributing.md): the steps to add a built-in rule.
