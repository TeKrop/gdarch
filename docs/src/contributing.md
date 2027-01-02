---
icon: lucide/git-pull-request
tags:
  - How-to guide
---

# :lucide-git-pull-request: Contributor guide

This page lists the steps to add a built-in rule. [How gdarch works](how-it-works/index.md) explains what a rule reads, and [Where it lives in the code](how-it-works/code.md) maps each stage to its module.

## Set up

Install [`just`](https://just.systems/), [`cargo-run-bin`](https://github.com/dustinblackman/cargo-run-bin) and [`uv`](https://docs.astral.sh/uv/), then fetch the pinned dev tools:

```sh
just install-tools
```

`just` with no recipe lists the others. `just check` runs the main checks of CI and changes no files. `just completions bash`, `zsh` or `fish` builds gdarch from the source and installs its completion script in your home folder.

## Add a rule

1. Copy a similar rule to `src/rules/<id>.rs`, with dashes in the ID changed to underscores, and add its `mod` line at the top of `src/rules/mod.rs`. Fill in `declare_rule!`:
    - The `///` doc comment says what the rule flags. A `gdscript` block in it marks each example `# flagged` or `# passes`, and a test checks that the rule agrees. Give at least one of each.
    - `summary`, `problem` and `help` say what the rule flags, what is wrong and what it costs, and how to fix it. Write them in plain words, for a reader who doesn't know the glossary. A test checks their lengths, their words and that backticks are their only markup.
    - `why` says what Godot does or doesn't prevent, what the sources mean for a Godot project, and gdarch's opinion.
    - `sources` holds at least one source. Each source that isn't about Godot gets a `note` saying so.
    - `baseline` says what the rule's [baseline key](suppressions.md#the-file) is.
    - `fix` holds prose that names the Godot feature and links its 4.7 docs page, then the files before and after the fix.

    The rule doesn't compile without a source, a `problem`, a `help`, a `why` and a fix.

2. Add the fix's fixture projects, `tests/fixtures/<id>-fix/before/` and `tests/fixtures/<id>-fix/after/`. A test checks that the rule flags the first and passes the second, and that the page quotes their files as they are.
3. Write `check`. It reads the whole analyzed project and pushes a violation for each problem. It filters nothing, except that it may read the files that the top-level `wiring-scripts` and `test-files` list. gdarch applies `exclude`, allows and the baseline afterwards.
4. Add one line for the rule to `builtins()` in `src/rules/mod.rs`.
5. If the rule needs more than one script to test, such as a rule on the dependency graph, add a fixture project in `tests/fixtures/<id>/` and a test in `tests/rules.rs`. Then accept its snapshot with `just snapshots`. A unit test in the rule's file can instead build a small project in memory with `in_memory::check`, the crate's test helper in `src/in_memory.rs`. A case that needs a `.gdignore` folder, a nested project or an `exclude` still needs a fixture project on disk.
6. Run `just generate` and commit the regenerated pages and schemas. It writes the rule's page, its row in the rules and presets tables, the sources page and the site's nav.

`just test` catches a missed step. A test checks that every file in `src/rules/` except `mod.rs`, the project rules and the helpers that rules share is in `builtins()`, and that IDs are unique and kebab-case. A missing snapshot fails, and so does a page that `just generate` would change.

## Before you open a pull request

Run `just check`. It runs `cargo fmt --check`, clippy, the complexity and module checks, the tests, the typo check, the dependency check, the package build and a strict build of this site. CI runs the same recipe, and one more step, `just engine-names-check`, which downloads godot-cpp's extension API files to confirm the engine name tables are unedited. `just check` makes no network request.

When your change touches `editor/`, which holds the Godot editor plugin, run its two recipes too. `just check` leaves them out because they need tools it doesn't install:

- `just plugin-test` runs the plugin's tests in Godot. When `godot` isn't on your `PATH`, set `GODOT` to the path of a Godot 4.7 or 4.8 editor.
- `just plugin-lint` checks the plugin's code with gdarch's `strict` preset and [`gdscript-formatter`](https://github.com/GDQuest/GDScript-formatter). The recipe names the version to install.

CI runs them on Linux, and runs the tests on Windows and macOS too.
