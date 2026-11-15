# How to release a Rust CLI from PRs

Research for [#22](https://github.com/TeKrop/gdarch/issues/22). Checked on 2026-11-15 against current docs, tool repos and the GitHub API.

## Answer

Use two tools, each for the job it does best.

1. **release-plz** keeps one open "release PR" on `main`. Its `release-pr` command bumps the version in `Cargo.toml` and writes `CHANGELOG.md` from Conventional Commit messages, using git-cliff internally. gdarch never runs the `release-plz release` command, so a merge to `main`, including a merge of the release PR, never releases anything.
2. **dist** (formerly cargo-dist) owns the release. With `dispatch-releases = true`, its `Release` workflow runs only when someone starts it by hand with a tag such as `v0.2.0`. It builds the six binaries on native runners, writes SHA-256 checksums, creates the tag and the GitHub Release, and copies that version's section of `CHANGELOG.md` into the release notes.

The version bump goes through a PR like every other change, so no bot pushes to `main`. Merging changes the version in `Cargo.toml` and nothing else. A person releases by clicking "Run workflow". Skip crates.io for v1.

## How the user's projects do it today

### overfast-api (Python, public repo)

- `release.yaml` runs on every push to `main`. python-semantic-release reads Conventional Commits, bumps `project.version` in `pyproject.toml`, writes `CHANGELOG.md`, commits `v{version}` to `main`, tags it and creates a GitHub Release with no assets (`upload_to_vcs_release = false`). A second step commits a refreshed `uv.lock` straight to `main`, then a deploy job runs over SSH.
- The version comes from commit messages. `parse_squash_commits = false` stops PSR from reading the messages of the individual commits that a squash merge lists in its body.
- `build.yml` and `ci-startup-check.yml` run on PRs and on pushes to `main`.

### teklondike (Godot, private repo)

- `release.yml` runs only through `workflow_dispatch`. A comment notes that it used to release on every merge. semantic-release (Node) with the `conventionalcommits` preset picks the version, `@semantic-release/git` commits `CHANGELOG.md` to `main` with `[skip ci]`, and `@semantic-release/github` creates the release.
- If a release came out, it calls `build.yml` as a reusable workflow (`workflow_call`). That workflow exports the builds and attaches versioned zips to the release. You can also run `build.yml` by hand with a `tag` input to backfill an older release. It skips a release that already has assets. Deploy and itch.io jobs run after it.
- The version is not stored in git. `project.godot` keeps a `dev` placeholder that the build stamps at export time.
- `ci.yml` runs `just check` and `just test` on PRs and pushes to `main`.

### PR-only enforcement: neither project has any

All three repos (overfast-api, teklondike, gdarch) share the same merge settings, read from the GitHub API:

| Setting | Value |
| --- | --- |
| Merge methods | squash only (`allow_merge_commit` and `allow_rebase_merge` are false) |
| `squash_merge_commit_title` | `COMMIT_OR_PR_TITLE` |
| `squash_merge_commit_message` (gdarch) | `COMMIT_MESSAGES` |
| `delete_branch_on_merge` | true |

overfast-api's `main` has no branch protection and no rulesets. For teklondike and gdarch, the API answers 403 with "Upgrade to GitHub Pro or make this repository public to enable this feature." Both repos are private on the Free plan, so they can't have rulesets or branch protection. Neither project enforces PR-only changes. Neither lints PR titles either, so the version depends on commit messages that nothing checks.

Both release jobs also push commits straight to `main`: PSR's version commit and the `uv.lock` commit, and `@semantic-release/git`'s changelog commit. That works only because `main` has no protection. Once a ruleset requires PRs, those pushes fail unless the bot is on the bypass list. This is the main reason gdarch should make the version bump inside a PR, and not copy either release job.

## Tool survey

Latest releases, from the GitHub API on 2026-11-15:

| Tool | Latest | What it does | Fits gdarch? |
| --- | --- | --- | --- |
| release-plz | 0.4.3 (2026-11-02) | Rust-native. `release-pr` opens or updates a PR that bumps `Cargo.toml` and the changelog from Conventional Commits. `release` tags, creates a GitHub Release and runs `cargo publish`. | Yes, the `release-pr` half. |
| dist | 0.34.0 (2026-11-02) | Generates a GitHub Actions workflow that builds archives per target, checksums and installers, then creates the GitHub Release. Triggered by a tag push, or by `workflow_dispatch` with `dispatch-releases = true`. | Yes, the build and release half. |
| git-cliff | 2.14.2 (2026-09-18) | Changelog generator for Conventional Commits. `--bumped-version` prints the next version. | Indirectly. release-plz uses it for changelogs. |
| cargo-release | 1.1.7 (2026-10-21) | Runs bump, commit, tag, push and publish locally. You pass the level yourself (`cargo release minor`). Dry run unless `--execute`. | No. It doesn't infer versions, and it pushes the bump commit to `main` from a laptop. |
| semantic-release | 25.0.9 (2026-08-05) | Node. Infers the version, commits the changelog to the branch, creates the release. What teklondike uses. | No. It pushes to `main`, needs Node and a cargo plugin, and doesn't build binaries. |
| amannn/action-semantic-pull-request | 6.1.2 (2026-11-05) | Fails a PR whose title isn't a Conventional Commit. | Yes. |

### release-plz settings for this flow

- `git_only = true` reads the current version from git tags, not crates.io. The docs say `cargo publish` is skipped in that mode and `publish = true` together with `git_only` is an error.
- `git_tag_name` defaults to `v{{ version }}` for a single crate. dist accepts `v0.2.0` as a dispatch tag, so the two match with no config.
- Run only `release-pr` in the workflow, on push to `main`. Never run `release`, so `release_always`, `git_release_enable` and `git_tag_enable` have nothing to do. dist creates the tag instead.
- `semver_check` uses cargo-semver-checks, which only works on library crates. Turn it off for the binary.
- Version rules: Conventional Commits plus semver. Before 1.0, a breaking change bumps the minor version and a `feat` bumps the patch. `features_always_increment_minor = true` makes `feat` bump the minor version in 0.x too.
- If the release PR has merged but nobody has run dist yet, `Cargo.toml` says `0.2.0` and the newest tag is `v0.1.0`. release-plz's updater handles this case. It logs "local version > registry version. Only changelog will be updated." and adds new commits to the 0.2.0 changelog without bumping again (`crates/release_plz_core/src/command/update/updater.rs`). It's still simpler to run dist right after merging the release PR.

### The token problem with release PRs

release-plz's token docs say that when it uses the default `GITHUB_TOKEN`, "CI checks on the release PR (i.e. the PR opened by release-plz) won't run". GitHub never starts workflows from events that `GITHUB_TOKEN` causes. Once a ruleset requires status checks, the release PR can't merge. There are three ways out:

- **A GitHub App (release-plz recommends it).** It needs Contents and Pull requests read and write. Store its ID and private key as secrets, and mint a token in the job with `actions/create-github-app-token`. The PR author becomes `<app>[bot]`.
- **A fine-grained PAT** limited to gdarch. It's simpler, but the PR shows up as yours.
- **Close and reopen the release PR by hand**, which fires `pull_request` events from your account. It's free and annoying.

The repo also needs "Allow GitHub Actions to create and approve pull requests" switched on, which release-plz's quickstart lists.

### dist settings for this flow

- `dispatch-releases = true`. The generated workflow then has a `workflow_dispatch` trigger with a required `tag` input (default `dry-run`, which builds without releasing). Its plan step runs `dist host --steps=create --tag=<input>` and stops if the tag's version doesn't match the crate's version.
- The release creates the tag. dist's config reference says "creating a GitHub Release necessarily creates the git tag if it doesn't yet exist". No tag push is needed, so the `GITHUB_TOKEN` problem doesn't apply here.
- Release notes. dist reads `CHANGELOG.md` with taiki-e's parse-changelog, finds the heading that holds the version, and uses that section as the release body and the heading as the title. parse-changelog supports Keep a Changelog headings such as `## [0.2.0] - 2026-11-15`, which is release-plz's default format.
- `checksum` defaults to `"sha256"`. dist writes a `.sha256` file per archive and one `sha256.sum`, as ruff and uv releases show.
- `github-attestations = true` (default false, marked experimental) adds GitHub build provenance. It's cheap to turn on, and `gh attestation verify` can check the downloads.
- `installers = ["shell", "powershell"]` gives a `curl | sh` install line. It's optional, but ruff and uv ship it.
- `pr-run-mode = "plan"` (the default) runs only the plan step on PRs. That catches a broken `dist` config before release day without building anything.
- `dist init` writes `.github/workflows/release.yml` and `dist generate` rewrites it. You don't hand-edit it. dist checks that generated files are up to date with the config, and `allow-dirty = ["ci"]` turns that check off if you ever must.

A tag push would work as a trigger too, since it's dist's default. You'd create the tag locally and push it, but that makes the release step a git command. `workflow_dispatch` matches teklondike's manual release and keeps the whole release in one button.

## Targets and how to build them

Six targets, the same as GDQuest's GDScript-formatter, the tool this audience already installs:

| Target | dist default runner |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `ubuntu-22.04` |
| `aarch64-unknown-linux-gnu` | `ubuntu-22.04-arm` |
| `x86_64-apple-darwin` | `macos-15-intel` |
| `aarch64-apple-darwin` | `macos-15` |
| `x86_64-pc-windows-msvc` | `windows-2022` |
| `aarch64-pc-windows-msvc` | `windows-11-arm` |

What other Rust linters ship in their latest releases:

- **typos (crate-ci)** ships the six targets, but uses musl for Linux.
- **ruff and uv** ship all six plus musl, i686, armv7, ppc64le, riscv64 and s390x, all built with dist.
- **ripgrep** ships the same core set with musl for x86_64 Linux.
- **StyLua** ships gnu and musl for both Linux arches, but no Windows arm64.

musl is worth adding later only if someone runs gdarch in Alpine-based CI images. glibc builds on `ubuntu-22.04` run on any distro with glibc 2.35 or newer.

### Native runners, cross, or cargo-zigbuild

- **Native runners.** This is dist's default and the simplest choice. Each target builds on its own OS and architecture, so tests could also run there. GitHub's changelog (2026-01-29) says arm64 standard runners now work in private repos, with 2 vCPUs (4 in public repos), billed against included minutes. A 2026-09-03 GA post mentions Team and Enterprise Cloud. That post seems to be about larger runners, and GitHub's runner reference lists `ubuntu-24.04-arm` and `windows-11-arm` in the private-repo table. If an arm64 job won't start while the repo is private, that's why.
- **cargo-zigbuild** (0.24.1, 2026-11-04) cross-links Linux targets with Zig. dist uses it, or cargo-xwin for Windows, only when a target can't build on its host. gdarch compiles C through tree-sitter grammars, which zig handles too, but native runners skip the question.
- **cross** last released v0.2.5 on 2023-02-04. It builds in Docker images and isn't needed when native arm runners exist.

### Cost while the repo is private

Standard runners are free in public repos. On a private Free repo, GitHub's billing page lists $12 of monthly included usage at $0.006/min for Linux x64, $0.005 for Linux arm64, $0.010 for Windows, and $0.062 for macOS. One release costs roughly two macOS jobs of a few minutes each, so well under a dollar. It doesn't matter at gdarch's release rate, and it drops to zero once the repo goes public.

## PR-only enforcement for gdarch

### Merge settings (available today, free)

- Keep squash as the only merge method.
- Set `squash_merge_commit_title` to `PR_TITLE` (now `COMMIT_OR_PR_TITLE`). With the current value, a one-commit PR's squash commit takes the commit title and skips the linted PR title. amannn's README recommends this setting over its legacy `validateSingleCommit` option.
- Set `squash_merge_commit_message` to `PR_BODY` or `BLANK` (now `COMMIT_MESSAGES`). Today a stray `BREAKING CHANGE:` footer in one WIP commit lands in the squash body, and release-plz reads it as a major bump. This is the same problem overfast-api handles with `parse_squash_commits = false`.

### PR title lint

Run `amannn/action-semantic-pull-request@v6` on `pull_request` with types `opened`, `edited`, `synchronize` and `reopened`. Use `pull_request`, not `pull_request_target`. The README recommends plain `pull_request` when you only need validation. `pull_request_target` runs with write permissions, and GitHub blocks it by default in public repos from 2026-12-02. Limit `types` to the ones release-plz's changelog groups: `feat`, `fix`, `perf`, `refactor`, `docs`, `test`, `build`, `ci`, `chore` and `revert`.

### Ruleset on `main` (needs the repo public, or GitHub Pro)

The GitHub "available rules" page lists these rules:

- **Restrict deletions** and **Block force pushes**. Both are on by default.
- **Require a pull request before merging**, with 0 required approvals for a solo maintainer and allowed merge methods set to squash only.
- **Require status checks to pass**: CI, the PR-title check, and dist's plan job. Strict mode isn't needed with squash merges.
- **Require linear history.** It's redundant with squash-only, but costs nothing.
- **Bypass list.** Leave it empty, so the owner also goes through PRs. If an emergency fix needs a bypass, add the admin role in "pull requests only" mode.

None of this needs a bypass for bots, because the flow never pushes to `main`. release-plz pushes to its own `release-plz-*` branch, and dist creates a tag, not a commit. A ruleset on tags matching `v*` restricted to admins would stop anyone else from creating release tags. It's optional for a solo repo.

Until gdarch goes public, PR-only stays a habit, like in the user's other two projects. The merge settings and the PR-title check still work on the Free plan, because they're repo settings and workflows.

## crates.io

Don't publish in v1. The users are Godot developers who download a binary, and few of them have a Rust toolchain. Publishing adds a registry token or trusted publishing setup, a manual first publish (release-plz's docs say trusted publishing can't create a new crate), and a second release path to keep in sync. The name `gdarch` was free on 2026-11-15 (`crates.io/api/v1/crates/gdarch` returns "crate `gdarch` does not exist").

If it comes later, switch `git_only` off, set `publish = true`, publish 0.x by hand once, then add a custom dist publish job that runs `cargo publish` with a token from `rust-lang/crates-io-auth-action` (trusted publishing).

## The recommended flow

1. A contributor opens a PR. CI, the PR-title lint and dist's plan job run. The owner squash-merges, and the squash commit title is the PR title.
2. On every push to `main`, the `release-plz` workflow runs `release-plz release-pr` with an App token. It opens or updates `chore: release v0.2.0`, which changes `Cargo.toml`, `Cargo.lock` and `CHANGELOG.md`. CI runs on that PR because a non-`GITHUB_TOKEN` identity opened it.
3. The owner edits the changelog in the release PR if needed, then merges it. Nothing releases.
4. The owner runs the `Release` workflow from the Actions tab with `tag = v0.2.0`. dist checks the version, builds six archives on native runners, writes checksums and optional attestations, creates the `v0.2.0` tag on the merged commit, and publishes the GitHub Release with the 0.2.0 changelog section.
5. The next `release-plz release-pr` run sees the `v0.2.0` tag and starts counting from there.

### Files the implementation adds

- `release-plz.toml`, with `git_only = true` and `semver_check = false`.
- `dist-workspace.toml` (or `[workspace.metadata.dist]`), with the six targets, `dispatch-releases = true` and `github-attestations = true`.
- `.github/workflows/release-plz.yml`, which runs `release-pr` only on push to `main`.
- `.github/workflows/release.yml`, which `dist init` generates and nobody edits by hand.
- `.github/workflows/pr-title.yml`.
- Repo settings: squash title `PR_TITLE` and message `PR_BODY` or `BLANK`, "Allow GitHub Actions to create and approve pull requests", the App secrets, and the ruleset once the repo is public.

## Sources

- release-plz config reference (`git_only`, `git_tag_name`, `release_always`, `publish`, `semver_check`, `features_always_increment_minor`): https://release-plz.dev/docs/config
- release-plz GitHub quickstart: https://release-plz.dev/docs/github/quickstart
- release-plz token docs: https://release-plz.dev/docs/github/token
- release-plz FAQ, editing the release PR: https://github.com/release-plz/release-plz/blob/main/website/docs/faq.md
- release-plz updater, already-bumped case: https://github.com/release-plz/release-plz/blob/main/crates/release_plz_core/src/command/update/updater.rs
- dist config reference (`dispatch-releases`, `checksum`, `github-attestations`, `github-release`, `targets`): https://axodotdev.github.io/cargo-dist/book/reference/config.html
- dist CI customizing, default runners and cross-compilation: https://axodotdev.github.io/cargo-dist/book/ci/customizing.html
- dist release workflow template: https://github.com/axodotdev/cargo-dist/blob/main/cargo-dist/templates/ci/github/release.yml.j2
- dist release notes from changelogs: https://github.com/axodotdev/cargo-dist/blob/main/book/src/workspaces/simple-guide.md
- parse-changelog heading formats: https://github.com/taiki-e/parse-changelog
- git-cliff: https://git-cliff.org/docs/
- cargo-release: https://github.com/crate-ci/cargo-release
- action-semantic-pull-request: https://github.com/amannn/action-semantic-pull-request
- GitHub available rules for rulesets: https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-rulesets/available-rules-for-rulesets
- GitHub-hosted runner labels: https://docs.github.com/en/actions/reference/runners/github-hosted-runners
- arm64 standard runners in private repos (2026-01-29): https://github.blog/changelog/2026-01-29-arm64-standard-runners-are-now-available-in-private-repositories
- arm64 runners GA (2026-09-03): https://github.blog/changelog/2026-09-03-github-actions-arm64-linux-and-windows-runners-are-now-generally-available/
- GitHub Actions billing: https://docs.github.com/en/billing/concepts/product-billing/github-actions
- crates.io auth action: https://github.com/rust-lang/crates-io-auth-action
- Release assets of ruff, uv, typos, ripgrep, StyLua, taplo, selene and GDScript-formatter, from `gh api repos/<repo>/releases/latest`.
- Local workflows: `~/workspace/overfast-api/.github/workflows/`, `pyproject.toml` `[tool.semantic_release]`, `~/workspace/teklondike/.github/workflows/`, `.releaserc.json`.
