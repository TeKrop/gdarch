---
name: docs-style
description: Style rules for the gdarch Zensical docs site (Lucide icons, Diataxis tags, callouts, wording). Load before you edit docs/src, docs/zensical.toml, src/docs/ or tests/docs.rs.
---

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
