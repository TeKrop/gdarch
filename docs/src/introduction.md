# 👋 Introduction

gdarch checks the architecture of a Godot 4.7+ project. It reads the project's `.gd`, `.tscn` and `.tres` files and `project.godot`, builds the graph of which files depend on which, and flags the structure that published Godot advice warns against, such as files that depend on each other in a cycle. It never runs the game, and the same project always gives the same report.

Here an autoload, `events.gd`, preloads the HUD script, and the HUD script uses the autoload by its name, `Events`:

<pre class="help">$ gdarch check hud.gd
<span class="path">events.gd</span><span class="placeholder">:</span> <span class="error">error[dependency-cycle]</span> 2 files depend on each other through 2 dependencies
    events.gd<span class="placeholder">:</span>2 <span class="dim">-&gt;</span> hud.gd <span class="dim">(preload)</span>
    hud.gd<span class="placeholder">:</span>4 <span class="dim">-&gt;</span> events.gd <span class="dim">(autoload)</span>

<span class="heading">Checked</span> 21 files (18 gd, 3 tscn) in 0.00s, <span class="caution">1 unresolved</span>
Found <span class="error">1 error</span>
<span class="dim">Read the rule with gdarch rule dependency-cycle</span>
</pre>

Naming `hud.gd` makes gdarch report only the violations that touch it, so this one sits on `events.gd`, the first file of the tangle. The check still reads the whole project.

## Install

gdarch isn't on crates.io yet. Install it from the repository with Cargo:

```sh
cargo install --git https://github.com/TeKrop/gdarch
```

## Start

1. Run `gdarch check` in the folder that holds `project.godot`, or in any folder below it.
2. Read a violation. Its first line gives the file, the level, the rule ID in brackets and a message. The indented lines below it are the dependencies involved, each with the file and line it comes from.
3. Open the rule's page to see why the rule exists and how to fix the violation. The last line of the output names the rules gdarch reported. `gdarch rule dependency-cycle` prints that rule's page in the terminal, and [Rules](rules/index.md) lists every page on this site.

## User guide

- [Getting started](getting-started.md): exit codes, and how to adopt gdarch on a project with old violations.
- [Rules](rules/index.md): every built-in rule and its page.
- [Presets](presets.md): the rule sets you can start from.
- [Configuration](config.md): every key of `gdarch.toml`.
- [Command line](cli.md): every command and option.
