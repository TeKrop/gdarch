---
icon: lucide/folder
tags:
  - Explanation
---

# :lucide-folder: The project {.domain .domain-project}

## Project root

The project root is the folder that holds `project.godot`. gdarch searches
upward from each path given on the command line, and from the current folder
when no path is given. Every path must exist and lead to the same root.

Inside gdarch, and in `--format json`, the baseline and the messages, every
path is relative to the project root, uses `/` separators on every OS, and
has no `res://` prefix. The text formats and `github` put the root as seen
from the current folder before the paths they print, so a terminal can open
them.

## Project file

A project file is a `.gd`, `.tscn` or `.tres` file under the root that
discovery keeps. Discovery skips:

- any file or folder whose name starts with `.`, on every OS;
- folders that contain a `.gdignore` file (gdarch never reads its contents,
  just as Godot doesn't);
- nested Godot projects, meaning subfolders with their own `project.godot`;
- the script templates folder: the one the `editor/script/templates_search_path`
  project setting names, or `script_templates/` when the setting is absent.
  Templates hold placeholders such as `extends _BASE_` that never resolve;
- the project data folder `godot/` at the root, when the
  `application/config/use_hidden_project_data_directory` project setting is
  `false`. Its default, `.godot/`, already falls to the dot rule.

Discovery ignores `.gitignore` files. Only Godot's own skip rules apply.

| Field | Meaning |
|---|---|
| path | Relative to the project root |
| content | The raw bytes, read once |

Project files come out sorted by path.

Discovery also reads `.uid` files. Since Godot 4.4, `player.gd.uid` holds the
uid of `player.gd`. A `.uid` file is not a project file: it only feeds the uid
table. An `.import` file isn't one either. `icon.png.import` holds the uid of
`icon.png` in its `[remap]` section, and feeds the uid table too.

`project.godot` is not a project file either. gdarch reads five things from
it: the `[autoload]` entries, the `[global_group]` names,
`application/run/main_scene`, `editor/script/templates_search_path` and
`application/config/use_hidden_project_data_directory`. An
autoload written `Name="*res://x.gd"` has the `*` singleton marker, so
scripts reach it by `Name`.

## External file

An external file is a project file under `addons/`. Rules count dependencies
into it, but gdarch never reports a violation on it: after every rule runs, it
drops each violation whose path is an external file. It also leaves out every
unresolved reference in an external file, since you can't fix the addon's code.
