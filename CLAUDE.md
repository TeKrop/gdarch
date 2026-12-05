# Project instructions

## Rust work with /implement

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Open a PR.
6. Wait for the Sourcery AI review on the PR. Poll with `gh pr view` and `gh api repos/{owner}/{repo}/pulls/<n>/comments` until Sourcery has posted. Don't stop at the PR.
7. Assess each Sourcery comment against the code and put it in one of three groups:
    - Relevant: it names a real bug, a rule from this file, or a clear improvement. Fix it, then reply on the comment thread with `gh api` saying what changed and the commit.
    - Not relevant: it is wrong, already handled, or out of scope for the PR. Don't change the code. Reply on the thread with the reason.
    - Unsure: ask the user which group it belongs in. Don't fix it or reply until they decide.
8. Push the fixes in a new commit. Never force-push or resolve threads for the reviewer.

Keep the main context small:

- `/code-review` already runs its two reviews in fresh sub-agents, so call it as is.
- `/beautiful-rust:rust-review` does not. Run it in a subagent with a fresh context. Pass it the branch name and the base to diff against, and have it return only the findings.
- Fix review findings (steps 2, 4 and 7) in a subagent too. Give it the findings and the branch, and have it return a short summary of what it changed.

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

The Zensical site in `docs/src` is the one place where icons are allowed, as an exception to unslop rule 18. It uses Lucide icons from the theme, never emoji. Most of its pages are generated, so change a title or icon in the generator (`src/docs/`, `tests/docs.rs`) and run `just generate`.

- A page with an icon sets it twice: `icon: lucide/<name>` in its front matter, which the sidebar shows, and `:lucide-<name>:` at the start of its `#` title. Nav titles in `docs/zensical.toml` stay plain text.
- The home page, `gdarch` in the nav, has no icon. Its `#` title is the banner image.
- The nav tabs (User guide, Rules, Internals, Sources, Release notes, Roadmap) have no icon, since the theme's tabs show none.
- Each guide page has one icon: `rocket` Getting started, `ruler` Rules, `package` Presets, `settings` Configuration, `eye-off` Suppressions and baseline, `file-output` Output formats and exit codes, `terminal` Command line, and under it `search-check` `gdarch check`, `archive` `gdarch baseline`, `file-plus` `gdarch init`, `book-open` `gdarch rule`, `keyboard` `gdarch completions`, `bot` AI agents, `brain` How gdarch works, `library` Sources, `pencil-ruler` Project rules, `git-pull-request` Contributor guide, `scroll-text` Release notes, `milestone` Roadmap. Under How gdarch works: `folder` The project, `file-code` Script facts, `network` The dependency graph, `compass` Resolution, `route` Node paths, `signal` Signal receivers and flows, `scale` The rule model, `clipboard-list` Results, `flask-conical` A worked example, `map` Where it lives in the code. A new page gets one too. The release notes and roadmap pages are copies of `CHANGELOG.md` and `ROADMAP.md`, so `just site-pages` in the justfile sets their icons.
- Each family page has one icon, set in `Family::icon`: `link` Coupling, `brick-wall` Boundaries, `list-tree` Node access, `radio` Signals. A new family gets one too. Its section heading on the rules index, which links to the family page, gets the same icon.
- Rule pages, section headings, bullets and prose get no icon, except a rule's level and its fix headings.
- A rule page's fix shows `### :lucide-circle-x:{ .fix-before } Before` and `### :lucide-circle-check:{ .fix-after } After`. `gdarch rule <id>` prints the same headings without the icons.
- A yes or no cell in a table shows `:lucide-circle-check:{ .fix-after } yes` or `:lucide-circle-x:{ .fix-before } no`, like the levels on the presets page.
- Notes, warnings and tips use callouts (`> [!NOTE]`, `> [!WARNING]`, `> [!TIP]`), with no icon inside.
- The README, SPEC, GLOSSARY, rustdoc and CLI output get no icons.
- Each page but the home page, the release notes and the roadmap has one Diataxis kind tag in its front matter: `Tutorial`, `How-to guide`, `Reference` or `Explanation`. Generated pages take it through `page_title` in `src/docs/pages.rs`, and hand-written pages set it in their front matter. A rule page also gets its family tag and one tag per preset that holds it, and `gdarch rule <id>` prints the page without that front matter. `just generate` writes `tags_allowed` in `docs/zensical.toml`, so a stray tag fails the build. Tags get no icon.
- The exit code table and the JSON field table live in `output.md` only. Other pages link to them.
- Address the reader as "you".
- Put a condition before the instruction it limits: "When the project is in a subfolder, pass that folder", not "Pass the folder when...".
- Introduce each code sample and each list of steps with a sentence.
- Give every image alt text, and every Mermaid diagram an `accDescr:` line right after its diagram type line.
- Don't pre-announce features in the user guide. The roadmap page is the place for plans.
- Where Google's developer documentation style guide disagrees, keep the repo's choices: no serial comma, code in config and CLI headings, clap's `<ID>` placeholders, and links in the family headings of the rules index.
