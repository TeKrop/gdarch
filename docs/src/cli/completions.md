---
icon: lucide/keyboard
tags:
  - Reference
---

# :lucide-keyboard: `gdarch completions`

Prints the completion script for bash, zsh, fish, PowerShell or elvish.

<div class="termy" markdown>

```console
$ gdarch completions --help
Print the shell completion script for SHELL

Usage: gdarch completions <SHELL>

Arguments:
  <SHELL>
          The shell to write the script for

          [possible values: bash, elvish, fish, powershell, zsh]

Options:
  -h, --help
          Print help (see a summary with '-h')

Writes the script to stdout. Save it where your shell loads completions from.
The script completes commands and options. In bash and zsh it also completes
paths and the built-in rule IDs.

Examples:
  gdarch completions bash  Print the script for bash
  gdarch completions fish  Print the script for fish
```

</div>

## Arguments

### `<SHELL>`

The shell to write the script for: `bash`, `elvish`, `fish`, `powershell` or `zsh`.

## What the script completes

Every script completes the commands and the options. The rest depends on the script that `clap_complete` writes for each shell:

| Shell | `--format` values | Paths | Rule IDs after `gdarch rule` |
|---|---|---|---|
| bash | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-check:{ .fix-after } yes |
| zsh | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-check:{ .fix-after } yes |
| fish | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-check:{ .fix-after } yes | :lucide-circle-x:{ .fix-before } no |
| PowerShell | :lucide-circle-x:{ .fix-before } no | :lucide-circle-x:{ .fix-before } no | :lucide-circle-x:{ .fix-before } no |
| elvish | :lucide-circle-x:{ .fix-before } no | :lucide-circle-x:{ .fix-before } no | :lucide-circle-x:{ .fix-before } no |

The script lists the built-in rule IDs of the gdarch that wrote it, so write it again after you upgrade gdarch.

## Examples

Print the script for bash:

```console
$ gdarch completions bash
```

[Getting started](../getting-started.md#shell-completion) shows where each shell loads the script from.
