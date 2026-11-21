# Command line

Each section is what `--help` prints.

## `gdarch`

```text
Usage: gdarch [OPTIONS]
       gdarch <COMMAND>

Commands:
  check  Check a project's architecture
  init   Write a starter `gdarch.toml` next to `project.godot`
  rule   List the built-in rules, or print one rule's page
  help   Print this message or the help of the given subcommand(s)

Options:
      --schema-version  Print the version of the `--format json` document's schema
  -h, --help            Print help
  -V, --version         Print version
```

## `gdarch check`

```text
Check a project's architecture

Usage: gdarch check [OPTIONS] [PATHS]...

Arguments:
  [PATHS]...
          Files and folders to report on. The whole project is still analyzed

Options:
      --config <CONFIG>
          The config file to use instead of `gdarch.toml`

      --format <FORMAT>
          How to write the violations

          Possible values:
          - concise: One line per violation
          - full:    Snippets with carets, and every dependency inside a tangle
          - github:  GitHub Actions annotations
          - json:    One versioned document, with baselined violations kept
          
          [default: concise]

  -h, --help
          Print help (see a summary with '-h')

Analyzes the whole project, then reports the violations that touch the given
paths, or every violation with no path. Exits 1 when a violation is an error,
and 2 when the check can't run.

Examples:
  gdarch check                   Check the project in the current folder
  gdarch check scenes/player.gd  Report only what touches one file
  gdarch check --format github   Write GitHub Actions annotations
```

## `gdarch init`

```text
Write a starter `gdarch.toml` next to `project.godot`

Usage: gdarch init [PATH]

Arguments:
  [PATH]
          A path inside the project
          
          [default: .]

Options:
  -h, --help
          Print help (see a summary with '-h')

Writes `gdarch.toml` with `preset = "recommended"` next to the `project.godot`
that PATH is in. It never overwrites an existing file.

Examples:
  gdarch init             Write the config of the project in the current folder
  gdarch init ../my-game  Write the config of another project
```

## `gdarch rule`

```text
List the built-in rules, or print one rule's page

Usage: gdarch rule [ID]

Arguments:
  [ID]
          The rule to print, such as `dependency-cycle`

Options:
  -h, --help
          Print help (see a summary with '-h')

Reads no project and no config, so the list holds only the built-in rules.

Examples:
  gdarch rule                   List the built-in rules
  gdarch rule dependency-cycle  Print the page of one rule

Built-in rules:
  rule              family    presets              default
  dependency-cycle  coupling  recommended, strict  error
```
