# Project instructions

## Rust work with /implement

Before you run `/implement` for Rust code, load the `implement-workflow` skill and follow its steps.

## Rust style

- Keep a closure to one step: an expression, or a `let` or two that build the value it returns. When a closure needs an early `return` or several conditions, move it to a named `fn` with a doc comment and pass it by name (`.filter_entry(is_walked)`). A comment saying why is fine in a closure. No clippy lint catches a long closure: `excessive_nesting` counts the closure body as one level only.
- Keep a `let` value to one step too. When it is an `if`/`else if` chain, or an `if` or `match` whose arms run past a few lines, move it to a named `fn` with a doc comment that returns the value (`let lookup = lookup(node)?;`). No clippy lint catches a long `let`: `too_many_lines` and `cognitive_complexity` score the whole function.
- Name a closure parameter (`|used| used.id`) instead of destructuring a struct in it (`|Use { id, .. }| id`) when the pattern would not fit on one line. rustfmt keeps a struct pattern on one line only up to 18 characters, and splits a longer one into one field per line.

## Godot engine behaviour

When you are unsure how Godot behaves (how it resolves a node path, owns nodes, instances or inherits a scene, loads a resource), read the engine source before you write code, a test, SPEC text or an issue that depends on it. Don't rely on memory or a reviewer's recollection.

- Read the stable tag of every supported Godot version, which SPEC 1 lists: `4.7-stable`, and build commit `5ba7e0ac` for 4.8 until it is released (`4.8-rc2` is no tag in godotengine/godot). An example is `https://raw.githubusercontent.com/godotengine/godot/4.7-stable/scene/main/node.cpp`. Cite each version with its own lines, as SPEC 1 says. Download files to the session scratchpad.
- Cite the file, tag and line numbers in the commit, PR or issue that relies on the behaviour.
- If the source and the docs disagree, the source wins. Say so where you cite it.

## Docs style

Before you edit `docs/src`, `docs/zensical.toml`, `src/docs/` or `tests/docs.rs`, load the `docs-style` skill and follow its rules.

## Pull request labels

Give every PR you open one or more of these existing labels, by what it changes: `bug`, `enhancement`, `documentation`, `dependencies`. Pass them with `gh pr create --label`, or add them with `gh pr edit --add-label`.
