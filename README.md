# [![gdarch, the Godot architecture linter](docs/src/assets/gdarch-banner.svg)](https://tekrop.github.io/gdarch/)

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

```console
$ gdarch check hud.gd
events.gd: error[dependency-cycle] 2 files depend on each other through 2 dependencies: events.gd -> hud.gd -> events.gd
    events.gd:2 -> hud.gd (preload)
    hud.gd:4 -> events.gd (autoload)

Checked 21 files (18 gd, 3 tscn) in 0.00s
Found 1 error
Read the rule with gdarch rule dependency-cycle
```

Here the autoload `events.gd` preloads the HUD script, and the HUD script uses the autoload by its name, `Events`.

## Install

Install gdarch from [crates.io](https://crates.io/crates/gdarch) with Cargo:

```sh
cargo install gdarch
```

Or use a prebuilt binary from the [latest release](https://github.com/TeKrop/gdarch/releases/latest).

On Linux and macOS:

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/TeKrop/gdarch/releases/latest/download/gdarch-installer.sh | sh
```

On Windows:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/TeKrop/gdarch/releases/latest/download/gdarch-installer.ps1 | iex"
```

You can also download the archive for your platform from the release page (`.tar.gz` for Linux and macOS, `.zip` for Windows) and put `gdarch` on your `PATH`.

## Use

Run `gdarch check` in the folder that holds `project.godot`, or in any folder below it. With no `gdarch.toml`, it runs the `recommended` preset.

- `gdarch rule <id>` prints a rule's page: why it exists and how to fix a violation.
- `gdarch init` writes a starter `gdarch.toml`.
- `gdarch baseline` records today's violations in `gdarch-baseline.json`, so CI reports only new ones.

The exit code is 0 when no `error` is left, 1 when one is, and 2 when the check couldn't run.

## About this project

I'm a software engineer learning Godot, and gdarch is how I try to architect my own projects properly. It is opinionated, and I'm not a Godot expert.

- `recommended` holds the rules that rest on a recognized source: the Godot docs, GDQuest, Alistair Cockburn and similar. Each rule page quotes its source, and [Sources](https://tekrop.github.io/gdarch/sources.html) lists them all.
- `strict` is my personal setup. It adds the rules I use to keep dependencies tight, at `warn`. Some have a solid source but misfire too often on real projects to be an `error`.

If a rule is wrong, a source is misread, or Godot has a better idiom, please [open an issue](https://github.com/TeKrop/gdarch/issues). Feedback from people who know Godot better than I do is what will shape the rules.

## What it checks

The rules come in four families:

- [Coupling](https://tekrop.github.io/gdarch/rules/coupling/): cycles, large scripts that use many files, global state and deep inheritance.
- [Boundaries](https://tekrop.github.io/gdarch/rules/boundaries/): layers, ports, protected files and forbidden uses you declare, private members, and `res://` paths that name nothing.
- [Node access](https://tekrop.github.io/gdarch/rules/node-access/): scripts that reach up or across the scene tree.
- [Signals](https://tekrop.github.io/gdarch/rules/signals/): signals connected by name, bubbled through parents, or put on an event bus for one scene.

The [documentation](https://tekrop.github.io/gdarch/) has the full rule list, the [presets](https://tekrop.github.io/gdarch/presets.html), the [configuration](https://tekrop.github.io/gdarch/config.html) and how gdarch works.

## Use with AI agents

A coding agent can run gdarch and fix what it finds. Paste this into the `AGENTS.md`, `CLAUDE.md` or other instructions file of your project:

```markdown
## gdarch

This project checks its architecture with gdarch. After changing `.gd`, `.tscn`, `.tres` or `project.godot` files:

1. Run `gdarch check --format json`. Exit 0 passes, 1 means an `error` violation outside the baseline or a stale baseline entry, 2 means the check couldn't run. If it exits 0 with files in `summary.unparsed`, gdarch didn't check those files. Tell me instead of calling it a full pass.
2. Fix every violation that isn't `"baselined": true`, the `error` ones first, since they fail the run. Run `gdarch rule <rule>` and fix the code the way its page shows. A project rule has no `help`, and `gdarch rule` doesn't know it. Read its entry in `gdarch.toml` instead.
3. When `stale` lists entries, run `gdarch baseline` to drop them, and commit the file.
4. Run the check again until it exits 0.
5. Don't add a `# gdarch:allow` comment, an `exclude`, a `test-files` entry or a baseline entry, and don't run `gdarch baseline --add`, unless I ask.
6. After moving or renaming a file, its baseline entries go stale and its violations look new. Tell me, and say that `gdarch baseline --add` records them.
7. When I state a convention that a built-in rule or a [project rule](https://tekrop.github.io/gdarch/project-rules.html) can check, put it in `gdarch.toml`, not in this file. Break the rule on purpose once to see gdarch report it, then undo that. If the rule flags existing code, show me the list instead of narrowing the rule. When no tool can check the convention, write it in this file.
```

[AI agents](https://tekrop.github.io/gdarch/agents.html) explains the JSON report, has an Agent Skill to install, and links the site's `llms.txt`.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). For a security problem, follow [SECURITY.md](SECURITY.md).

## License

[MIT](LICENSE)
