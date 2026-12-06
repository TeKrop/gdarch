---
icon: lucide/rocket
tags:
  - Tutorial
---

# :lucide-rocket: Getting started

This page installs gdarch and walks through a first run on a project that already exists.

<!-- godot-versions -->
gdarch checks projects made with Godot 4.7 and 4.8.
<!-- /godot-versions -->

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

You can also download the archive for your platform from the release page and put `gdarch` on your `PATH`.

## Shell completion

`gdarch completions <shell>` prints a script that completes gdarch's commands and options. In bash, zsh and fish it also completes paths, and in bash and zsh the rule IDs after `gdarch rule`. Save the script where your shell loads completions from, and write it again after you upgrade gdarch.

Bash, with the `bash-completion` package installed:

```sh
dir="${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions"
mkdir -p "$dir"
gdarch completions bash > "$dir/gdarch"
```

Zsh, with `fpath=(~/.zfunc $fpath)` in `~/.zshrc` before `compinit`:

```sh
mkdir -p ~/.zfunc
gdarch completions zsh > ~/.zfunc/_gdarch
```

Fish:

```fish
mkdir -p $__fish_config_dir/completions
gdarch completions fish > $__fish_config_dir/completions/gdarch.fish
```

PowerShell, in your `$PROFILE` file:

```powershell
gdarch completions powershell | Out-String | Invoke-Expression
```

Elvish, in `~/.config/elvish/rc.elv`:

```elvish
eval (gdarch completions elvish | slurp)
```

[`gdarch completions`](cli/completions.md) lists what each shell's script completes.

## First run

1. Run `gdarch check` in the folder that holds `project.godot`, or in any folder below it. With no `gdarch.toml`, gdarch runs the rules of the [`recommended` preset](presets.md#recommended).
2. Read a violation. Its first line gives the file, the level, the rule ID in brackets and a message. The indented lines below it are the dependencies involved, each with the file and line it comes from.
3. Open the rule's page to see why the rule exists and how to fix the violation. The last line of the output names the rules gdarch reported. `gdarch rule dependency-cycle` prints that rule's page in the terminal, and [Rules](rules/index.md) lists every page on this site.

To pick another preset or change a rule's level, write a starter config with `gdarch init` and edit it. [Configuration](config.md) lists every key.

## Leave out your tests

A test reaches into the scene it checks, for example `popup.get_node("%X")`, and that's fine in a test. Rules such as [`foreign-node-access`](rules/foreign-node-access.md) would flag it, so most projects leave their test folder out of the analysis. Put this in `gdarch.toml`:

```toml
exclude = ["tests"]
```

The top-level [`exclude`](config.md#exclude) removes the files from the whole analysis, so no rule reads them. A test no longer counts as a user of the code it calls, which matters for rules such as `fan-in`. To keep the tests in the analysis and silence one rule, use that rule's `exclude` instead:

```toml
[rules.foreign-node-access]
exclude = ["tests"]
```

[Suppressions and baseline](suppressions.md#per-rule-exclude) explains the difference.

## Run in GitHub Actions

This workflow installs the release named in `GDARCH_VERSION` and runs `gdarch check` on every push and pull request. `--format github` shows each violation as an annotation on its file and line:

```yaml
name: gdarch
on: [push, pull_request]
jobs:
  gdarch:
    runs-on: ubuntu-latest
    env:
      GDARCH_VERSION: 0.1.1
    steps:
      - uses: actions/checkout@v7
      - run: |
          curl --proto '=https' --tlsv1.2 -LsSf https://github.com/TeKrop/gdarch/releases/download/v${GDARCH_VERSION}/gdarch-installer.sh | sh
          echo "${CARGO_HOME:-$HOME/.cargo}/bin" >> "$GITHUB_PATH"
      - run: gdarch check --format github
```

The job fails when `gdarch check` exits with a code other than 0. [Exit codes](output.md#exit-codes) lists the cases. A new release can add rules or make one stricter, so the workflow pins the version and you upgrade by changing `GDARCH_VERSION`. When the project is in a subfolder of the repository, pass that folder, as in `gdarch check game --format github`. gdarch searches for `project.godot` in the folder it checks and the folders above it, not in subfolders. The installer puts `gdarch` in `~/.cargo/bin`, and the `echo` line puts that folder on the `PATH` of the next steps. To keep alerts open across runs in code scanning, upload a SARIF log instead, as [`sarif`](output.md#sarif) shows.

When the first run reports more violations than you can fix before CI passes, [adopt a baseline](suppressions.md#adopt-a-baseline).
