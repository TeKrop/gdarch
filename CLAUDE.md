# Project instructions

## Rust work with /implement

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Open a PR.

## Rust style

- Keep a closure to one step: an expression, or a `let` or two that build the value it returns. When a closure needs an early `return` or several conditions, move it to a named `fn` with a doc comment and pass it by name (`.filter_entry(is_walked)`). A comment saying why is fine in a closure. No clippy lint catches a long closure: `excessive_nesting` counts the closure body as one level only.
- Keep a `let` value to one step too. When it is an `if`/`else if` chain, or an `if` or `match` whose arms run past a few lines, move it to a named `fn` with a doc comment that returns the value (`let lookup = lookup(node)?;`). No clippy lint catches a long `let`: `too_many_lines` and `cognitive_complexity` score the whole function.
- Name a closure parameter (`|used| used.id`) instead of destructuring a struct in it (`|Use { id, .. }| id`) when the pattern would not fit on one line. rustfmt keeps a struct pattern on one line only up to 18 characters, and splits a longer one into one field per line.

## Godot engine behaviour

When you are unsure how Godot behaves (how it resolves a node path, owns nodes, instances or inherits a scene, loads a resource), read the engine source before you write code, a test, SPEC text or an issue that depends on it. Don't rely on memory or a reviewer's recollection.

- Read the `4.7-stable` tag, the version gdarch targets, for example `https://raw.githubusercontent.com/godotengine/godot/4.7-stable/scene/main/node.cpp`. Download files to the session scratchpad.
- Cite the file, tag and line numbers in the commit, PR or issue that relies on the behaviour.
- If the source and the docs disagree, the source wins. Say so where you cite it.

## Docs style

The Zensical site in `docs/src` is the one place where emoji are allowed, as an exception to unslop rule 18. Most of its pages are generated, so change a title in the generator (`src/docs/`, `tests/docs.rs`) and run `just generate`.

- The home page, `gdarch` in the nav, has no emoji. Its `#` title is the banner image.
- Each tab of the nav has one emoji: 📖 User guide, 📏 Rules, 🛠️ Internals, 📚 Sources.
- Each guide page has one emoji, in its `#` title and in its `nav` entry in `docs/zensical.toml`: 🚀 Getting started, 📏 Rules, 📦 Presets, ⚙️ Configuration, 💻 Command line, 🧠 How gdarch works, 📚 Sources. Under How gdarch works: 📁 The project, 📝 Script facts, 🕸️ The dependency graph, 🧭 Resolution, 📶 Signal receivers and flows, ⚖️ The rule model, 📋 Results, 🧪 A worked example, 🗺️ Where it lives in the code. A new page gets one too.
- Each family page has one emoji, in its `#` title and in its `nav` entry: 🔗 Coupling, 🧱 Boundaries, 🌳 Node access, 📡 Signals. A new family gets one too, set in `Family::emoji`. Its section heading on the rules index, which links to the family page, gets the same emoji.
- Rule pages, section headings, bullets and prose get no emoji.
- A rule page's fix shows `### ❌ Before` and `### ✅ After`. `gdarch rule <id>` prints the same headings without the marks.
- Notes, warnings and tips use callouts (`> [!NOTE]`, `> [!WARNING]`, `> [!TIP]`), with no emoji inside.
- The README, SPEC, GLOSSARY, rustdoc and CLI output get no emoji.
