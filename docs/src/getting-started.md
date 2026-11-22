# 🚀 Getting started

This page walks through a first run on a project that already exists.

## First run

Run `gdarch check` in the folder that holds `project.godot`. With no `gdarch.toml`, gdarch runs the rules of the [`recommended` preset](presets.md#recommended). To pick another preset or change a rule's level, write a starter config with `gdarch init` and edit it. [Configuration](config.md) lists every key.

## Exit codes

CI can gate on the exit code of `gdarch check`:

| Code | Meaning |
|---|---|
| 0 | No `error`-level violation and, once the baseline lands, no stale baseline entry. Warnings don't fail the run. |
| 1 | At least one `error`-level violation, or, once the baseline lands, a stale baseline entry. |
| 2 | The check couldn't run, for example because no folder above the path holds a `project.godot`, or because `gdarch.toml` has an unknown key. |

gdarch prints a warning for a file it can't parse and counts the file as `unparsed` on the `Checked` line. The warning doesn't change the exit code. When you name files or folders, only the violations that touch them count. [Command line](cli.md#gdarch-check) lists the options of `gdarch check`.

## Adopt a baseline

> [!NOTE]
> The baseline arrives with [issue #66](https://github.com/TeKrop/gdarch/issues/66). The `gdarch baseline` command below doesn't exist yet.

A project that has run without gdarch often has many violations on its first run, and fixing them all before CI can pass isn't realistic. A baseline records the violations the project has today, so only new ones fail the run.

1. Run `gdarch baseline`. It writes every current violation to `gdarch-baseline.json`, next to the config file the run uses, or next to `project.godot` when there's no config file.
2. Commit `gdarch-baseline.json`.
3. Run `gdarch check` in CI. It hides the recorded violations and counts them on the summary line, as in `All checks passed (40 baselined)`.

The baseline only shrinks. When you fix a recorded violation, its entry becomes stale, and a stale entry fails the run with exit code 1 until you run `gdarch baseline` again to drop it. Once the file exists, `gdarch baseline` without `--add` never records a new violation, so new debt stays visible.
