# Docs quality review, tags and writing guides

Research for [Docs quality review, tags and writing guides](https://github.com/TeKrop/gdarch/issues/180), read on 2026-12-05. It covers the issue's first output, the note on what each source says that applies to gdarch. The tag vocabulary and any page moves are left for a decision with the maintainer, so this note lists options and their costs.

Sources:

- Diataxis: [home](https://diataxis.fr/), [compass](https://diataxis.fr/compass/), [tutorials](https://diataxis.fr/tutorials/), [how-to guides](https://diataxis.fr/how-to-guides/), [reference](https://diataxis.fr/reference/), [explanation](https://diataxis.fr/explanation/), [how to use Diataxis](https://diataxis.fr/how-to-use-diataxis/).
- Google developer documentation style guide: [highlights](https://developers.google.com/style/highlights), [headings](https://developers.google.com/style/headings), [procedures](https://developers.google.com/style/procedures), [command-line syntax](https://developers.google.com/style/code-syntax), [code samples](https://developers.google.com/style/code-samples), [future features](https://developers.google.com/style/future).
- Write the Docs: [guide index](https://www.writethedocs.org/guide/), [docs as code](https://www.writethedocs.org/guide/docs-as-code/), [documentation principles](https://www.writethedocs.org/guide/writing/docs-principles/), [how to write software documentation](https://www.writethedocs.org/guide/writing/beginners-guide-to-docs/), [style guides](https://www.writethedocs.org/guide/writing/style-guides/), [tools, testing and quality](https://www.writethedocs.org/guide/tools/#testing-and-quality).
- Zensical: [tags setup](https://zensical.org/docs/setup/tags/), [MkDocs plugin compatibility](https://zensical.org/docs/compatibility/mkdocs/plugins/), [search setup](https://zensical.org/docs/setup/search/), and the [Material for MkDocs tags plugin](https://squidfunk.github.io/mkdocs-material/plugins/tags/) that the Zensical page defers to. I also read the installed package, zensical 0.1.4, in `.venv/lib/python3.15/site-packages/zensical/config.py`, and the search bundle a local `just site` build writes to `docs/site/assets/javascripts/bundle.ef37db6d.min.js`.

## Answer

**Diataxis.** Most pages are reference, and the reference pages are clean. The mixing sits in the user guide, and it is worse in `getting-started.md` and `project-rules.md` than in the two pages the issue suspects:

| Page | Kind | Sections of another kind |
|---|---|---|
| `getting-started.md` | Tutorial in name, mostly how-to | Install and Shell completion offer several methods, which is how-to. Exit codes is reference and repeats `output.md`. Leave out your tests, Run in GitHub Actions and Adopt a baseline are how-to. Only First run is tutorial. |
| `suppressions.md` | Reference | The intro table's "Use it for" column and the "for good" versus "until the code changes" paragraph are explanation. Updating the baseline and the move or rename paragraph are how-to. |
| `output.md` | Reference | The intro repeats `-o`, `-q` and `--statistics` from `cli/check.md`, and its CI sentence is how-to. Exit codes repeats `cli/check.md`, `getting-started.md`, `agents.md` and `how-it-works/results.md`. |
| `project-rules.md` | Mixed | A first rule is tutorial. Examples and Variables are how-to. What the pattern sees and Fields are reference. The intro is explanation. |
| `agents.md` | How-to | The exit code and JSON field tables repeat `output.md`. |
| `config.md`, `presets.md` | Reference | `presets.md` has one sentence of explanation per preset. |
| `cli/*.md` | Reference | None. Examples are allowed in reference. |
| `rules/*.md` | Reference | How to fix is how-to and Why is explanation. |
| `rules/index.md`, family pages, `sources.md` | Reference | None. |
| `how-it-works/*.md` | Explanation | The field tables in `results.md`, `facts.md` and `project.md` are reference. `example.md` is a worked example, still explanation. |
| `contributing.md` | How-to | None. |
| `index.md` | Landing page | What gdarch means by architecture is explanation. |
| `release-notes.md`, `roadmap.md` | Outside Diataxis | Copies of `CHANGELOG.md` and `ROADMAP.md`. |

Diataxis itself says to fix pages in small steps and not to build four empty sections, so a full restructure is not what it asks for.

**Google style.** The repo's rules already cover sentence case, active voice, plain words and code font. Rules that apply and that the repo doesn't state: second person, conditions before instructions, one method per procedure, an intro sentence before each code sample or list of steps, alt text for images, and no pre-announcing. Conflicts: the repo leaves out the serial comma, puts code in headings (`config.md`, `cli/*.md`) and links in headings (`rules/index.md`), and writes placeholders as `<id>` where Google writes `ID`. The repo is stricter on em dashes and parentheses.

**Write the Docs.** gdarch already does what the docs-as-code page lists: docs in Git next to the code, Markdown, review in pull requests, and automated tests. Its tests go further than the guide: generated pages with a drift test, a CLI help drift test, rule examples run against the page that quotes them, a `--strict` build, a weekly link check and `typos` in CI. It lacks a prose linter such as Vale, so the unslop rules hold only by review. Exit codes appear on five pages, against the "unique" principle and within the "accept some repetition" one.

**Zensical tags.** Enable with `[project.plugins.tags]`, then add `tags:` as a YAML list in a page's front matter. No index page is required. A listing appears wherever a page holds `<!-- material/tags -->`, and that page needs a nav entry, which `src/docs/nav.rs` writes. `tags_file` is ignored. Search filters by tag with no setting: the bundle shows a "Filters, Tags" panel once any result has tags, and selected tags combine with AND. Tag icons exist, through `[project.extra.tags]` and `[project.theme.icon.tag]`, but they conflict with the repo's icon rules. `tags_allowed` stops the build on a tag outside a fixed list. Rule pages are the hard part: `gdarch rule <id>` prints the same text, and the terminal renderer doesn't strip front matter.

## Diataxis

The compass asks two questions: does the content inform action or cognition, and does it serve acquisition or application of a skill? Action and acquisition give a tutorial, action and application a how-to guide, cognition and application reference, cognition and acquisition explanation. The compass applies to a whole page or to one sentence.

What each kind's page says that matters here:

- A tutorial ignores "options and alternatives" and should work "for every user, every time". `getting-started.md` offers four install methods and five shells before the first run, so the tutorial starts at First run.
- A how-to guide is "action and only action". It links to reference for the full list of options and to explanation for background. `agents.md` mostly does this, except that it repeats the JSON fields.
- Reference should describe and only describe, and mirror the product's structure. `config.md` and the CLI pages mirror the config keys and commands one heading each. Diataxis also warns that generated reference alone is not enough, which gdarch's hand-written guides already answer.
- Explanation covers the reasons behind things and is titled "About ...". The "How gdarch works" pages fit, though none uses that title form.

Rule pages put description, a fix and the reason on one page. Splitting them would follow Diataxis, but two constraints stand against it. `use_directory_urls = false` in `docs/zensical.toml` keeps `rules/<id>.html` stable for the `docs_url` the binary prints, and `gdarch rule <id>` prints one page with all three parts. ruff and clippy use the same one-page layout, as `docs/research/docs-site.md` shows.

Options for page moves, not decided:

1. Leave pages as they are and only cut the repeats, such as the exit code tables. Cheapest, and it keeps every URL. The kinds stay mixed.
2. Split `getting-started.md`: keep Install and First run as the tutorial, and move Shell completion, Leave out your tests, Run in GitHub Actions and Adopt a baseline to how-to pages, for example one CI page and one adoption page. A clean tutorial, but more pages in the nav and new URLs.
3. Split `suppressions.md` and `project-rules.md` into a guide and a reference page each. This matches Diataxis best, but readers would jump between two pages, and the French docs issue would have more pages to translate.
4. Tag each page with its kind, without moving it. Readers can filter by kind in search, and no URL changes. It doesn't fix a page that mixes kinds.

## Google developer documentation style guide

Rules that apply to gdarch's docs, and whether the repo's own rules, the unslop skill and the Docs style section of `CLAUDE.md`, already cover them:

| Google rule | Covered by the repo? |
|---|---|
| Sentence case for titles and headings | Yes, unslop 17 |
| Active voice | Yes, unslop 29 |
| Plain words, no filler | Yes, unslop 23 and 31 |
| Code-related text in code font | In practice, not written down |
| Second person, "you" | In practice, not written down |
| Conditions before instructions | Not written down. Pages mostly follow it, as in `getting-started.md`'s "When the project is in a subfolder of the repository, pass that folder". |
| Task headings start with a bare verb, concept headings with a noun | Not written down. `agents.md` and `getting-started.md` follow it. |
| Number the steps, one action per step, intro sentence before them | Not written down. First run and Adopt a baseline follow it. |
| Give one method per procedure | Not written down. Install gives three. |
| Introduce each code sample with a sentence | Not written down. Most samples have one. |
| Descriptive link text | Not written down. Pages use page titles as link text. |
| Alt text for images | Not written down. The banner has alt text, the Mermaid diagrams have none. |
| Don't pre-announce features | Not written down. `project-rules.md` says `query` "arrives in a later release". |
| Wrap code at 80 columns | Partly. `tests/docs.rs` fails on a help line over 80 columns. |

Conflicts:

- Serial comma. Google requires it. The repo leaves it out, as in "by rule, file, family and level" in `output.md`.
- Code in headings. Google says to avoid it or add a noun. `config.md` and `cli/*.md` use one heading per key or option, such as `` `exclude` `` and `` `--format <FORMAT>` ``, and the anchors the binary and other pages link to come from them.
- Links in headings. Google says no. `rules/index.md` links each family heading to its family page, and `src/docs/pages.rs` writes those headings.
- Placeholders. Google writes `IMAGE_NAME`. The CLI pages show clap's `<ID>` and `<FORMAT>`, and `tests/docs.rs` checks that the pages match the help.
- Pre-announcing. The roadmap page is the opposite of this rule on purpose, as an open-source project's plan. The rule still applies to the user guide.
- Em dashes and parentheses. Google allows both. Unslop 13 bans them, so the repo is stricter, with no conflict in practice.

Google rules that don't apply: UI elements in bold, since gdarch has no UI; American spelling and the word list, beyond what `typos` catches; legal approval for announcements.

## Write the Docs

The docs-as-code page lists issue trackers, version control, plain text markup, code review, automated tests and shared workflows. gdarch does all six. Docs issues use the `documentation` label, pages are Markdown in the repo, and doc changes go through the same pull requests and `just check`.

What gdarch already does beyond the guide:

- Generated pages with a drift test. `assert_generated` in `src/docs/pages.rs:17` compares the rule pages, family pages, rules index, presets, sources, config page and config schema with the committed files. `src/docs/nav.rs:110` does the same for the nav block in `docs/zensical.toml`, and `src/docs/llms.rs:407` for `llms.txt`.
- A CLI drift test. `tests/docs.rs` checks that each CLI page shows its command's `--help`, and that each `docs_url` names a committed page.
- Tested examples. `src/rules/mod.rs:1385` runs each rule's before and after files and checks the rule flags the first and passes the second.
- Build and link checks. `just site` builds with `--strict`, which fails on a broken page link or anchor. `.github/workflows/links.yml` runs lychee weekly and opens an issue when it fails.
- `typos` runs in `just check`, which CI runs.

What gdarch lacks:

- A prose linter. The guide's testing page names Vale. The unslop rules and the Docs style rules hold only by review today. Vale would need a style written for them, and some rules, such as "say what it does", can't be checked by a pattern.
- A check that hand-written pages still say what the code does. `suppressions.md`, `output.md` and `getting-started.md` show sample output and exit codes that no test compares with a run, except the home page sample in `tests/docs.rs`.
- The "unique" principle. Exit codes are on `getting-started.md`, `output.md`, `cli/check.md`, `agents.md` and `how-it-works/results.md`. The "ARID" principle accepts some repetition, so the choice is between one table with links and short summaries that point to it.

Parts of the guide that don't apply: building documentation mindshare in a company, support team docs, and API documentation tools.

## Zensical tags

Facts, from the docs and from zensical 0.1.4:

- Enable the plugin with an empty `[project.plugins.tags]` table in `docs/zensical.toml`.
- Front matter takes a YAML list:

  ```yaml
  ---
  tags:
    - Coupling
    - warn
  ---
  ```

  `hide: [tags]` hides the tags on one page.
- No tags index page is required. `tags_file` and `tags_extra_files` are legacy options that Zensical ignores. A page that holds `<!-- material/tags -->` gets a listing of every tag and its pages, and `<!-- material/tags { include: [Coupling] } -->` limits it. With `scope: true`, a listing covers only its own section. The listing page needs a nav entry like any page.
- Search filters by tag without a setting. The search docs don't say so, but the built bundle does: once any result has tags, the search dialog shows a "Filters" panel titled "Tags", open by default on screens wider than 768 px. Selected tags combine with AND.
- Tag icons: `[project.extra.tags]` maps a tag to an identifier, and `[project.theme.icon.tag]` maps an identifier, or `default`, to an icon. The Docs style rules list where icons go, and tags are not in that list. Tags would show at the top of rule pages, which get no icon. That is a conflict, and choosing to use tag icons means changing `CLAUDE.md` first.
- `tags_allowed` takes a list, and the build stops on a page tag outside it. That catches a typo on a hand-written page.
- `tags_hierarchy` turns `Rules/Coupling` into a nested tag. Material for MkDocs marks it experimental.
- The issue points at `config.py` line 205. That table, lines 205 to 215, is the list of legacy options Zensical drops without a warning. The supported options are `_TAGS_SUPPORTED_OPTIONS` at lines 219 to 247, and an unknown option name fails at lines 2397 to 2399. The compatibility page lists fewer supported options than the source, for example no shadow tags. The source is what 0.1.4 runs.
- Limits: custom Python callables for sorting and slugs don't work, only the built-in ones. JSON export has no replacement.

How pages write front matter today:

- `page_title` in `src/docs/pages.rs:30-31` writes `---\nicon: lucide/{icon}\n---` and the `#` title. `src/docs/config_page.rs:156` and `src/docs/pages.rs:47`, `68`, `111` and `161` call it for the config page, rules index, family pages, presets and sources. Adding tags here means a `tags` argument.
- `rule_page` in `src/docs/mod.rs:70-72` writes no front matter and starts at `` # `{id}` ``. `docs::rule_docs` returns the same text, and `output::to_terminal` prints it for `gdarch rule <id>` without stripping front matter. Tags on rule pages would need front matter added in the writer loop at `src/docs/pages.rs:210-216`, or a strip step in `to_terminal`. `plain` in `src/docs/llms.rs:197` already drops front matter, so `llms-full.txt` is safe either way.
- The `site-pages` recipe in `justfile:147` writes the front matter of `release-notes.md` and `roadmap.md` with `printf`.
- The CLI pages, the user guide pages and the "How gdarch works" pages are written by hand, so their tags would be too.

Tag vocabulary options, not decided:

| Tag group | Pages it fits | For | Against |
|---|---|---|---|
| Rule family | Rule pages, family pages | The generator knows it from `Family`, so it never drifts. | The nav already groups rules by family. |
| Level or preset | Rule pages | Lets a reader find every `recommended` rule in search. | Duplicates the presets page table. A level changes with a preset, and the generator would follow, but the tag means little outside a preset. |
| Output format | `output.md`, `agents.md`, `cli/check.md` | Search for `sarif` or `json` across pages. | Few pages, and `output.md` already has a heading per format. |
| Diataxis kind | Every page | Filters by need, and records the classification above in the pages. | Readers may not know the terms. It hides a mixed page behind one tag. |
| Audience, such as user, contributor, agent | Every page | Matches the nav tabs and `agents.md`. | The nav tabs already split users from internals. |

Fewer tags filter better, since every tag shows in the search panel. A tag on all 26 rule pages also makes a long section on the listing page.
