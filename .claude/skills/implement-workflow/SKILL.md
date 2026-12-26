---
name: implement-workflow
description: The gdarch steps around /implement for Rust code (branch, reviews, benchmark, PR, CodeRabbit replies). Load before you run /implement on Rust work in this repo.
---

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Compare `just bench` on the PR's base commit and on the branch. Run them once every code change is committed, back to back, in the foreground. Run nothing else at the same time: no subagent, build or test, since load makes the numbers noisy. Check out the base in a git worktree in the scratchpad, with its own `CARGO_TARGET_DIR` and a symlink to `.corpora`. `just bench` overwrites `bench.md`, so copy each run's table to the session scratchpad. A slowdown counts when a corpus's mean time grows by more than 10%, beyond the ± ranges of both runs. Ignore speedups. If you find a slowdown, look for its root cause: profile it, or bisect the branch's commits. If the fix is obvious, commit it and compare again. If it isn't, stop before you open the PR, report what you found with the options, and wait for the user to decide.
6. Open a PR with its labels (see CLAUDE.md). Put one bench table in its description, with one row per corpus and the columns `Corpus`, `Before [ms]`, `After [ms]` and `Change`. Before and After hold each run's mean ± range. Change is the after mean against the before mean, in percent. Drop the `Change` and `Factor` columns from `bench.md`: hyperfine compares each corpus there with the first one, and corpora mustn't be compared with each other.
    Write a review page for the human reviewer as one self-contained HTML file in the session scratchpad: inline SVG diagrams of the before, the after and the key flow, light and dark themes, and no external assets. Once the PR is open, attach the page to it as a [pull request artifact](https://docs.github.com/en/pull-requests/how-tos/review-pull-requests/adding-artifacts-to-a-pull-request) with `gh pr-artifact publish <PR URL> --name review <file>.html` (install the command once with `gh extension install github/gh-pr-artifact`). Say near the top of the description that the review page is in the PR's Artifacts tab. When later commits change what the page shows, publish it again with the same `--name`, which updates the artifact.
7. Wait for the CodeRabbit review on the PR. Poll with `gh pr view` and `gh api repos/{owner}/{repo}/pulls/<n>/comments` until CodeRabbit has posted. Don't stop at the PR.
8. Assess each CodeRabbit comment against the code and put it in one of three groups:
    - Relevant: it names a real bug, a rule from CLAUDE.md or this skill, or a clear improvement. Fix it, then reply on the comment thread with `gh api` saying what changed and the commit.
    - Not relevant: it is wrong, already handled, or out of scope for the PR. Don't change the code. Reply on the thread with the reason.
    - Unsure: ask the user which group it belongs in. Don't fix it or reply until they decide.
9. Push the fixes in a new commit. Never force-push or resolve threads for the reviewer.

`.cargo/config.toml` makes Cargo skip crate versions published less than 7 days ago. When a dependency must move to a newer version for a security fix, run the update with `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow`, for example `CARGO_RESOLVER_INCOMPATIBLE_PUBLISH_AGE=allow cargo update -p <crate> --precise <version>`. Use it for security fixes only, and name the advisory in the commit and the PR.

Keep the main context small:

- `/code-review` already runs its two reviews in fresh sub-agents, so call it as is.
- `/beautiful-rust:rust-review` does not. Run it in a subagent with a fresh context. Pass it the branch name and the base to diff against, and have it return only the findings.
- Fix review findings (steps 2, 4 and 8) in a subagent too. Give it the findings and the branch, and have it return a short summary of what it changed.
- Read Rust code through CodeGraph, by symbol name. Print at most 150 lines per command: read the section you need of `SPEC.md`, the `justfile` or a doc page, and run `git diff --stat` before a diff. Send longer output to a file in the session scratchpad, and print only the exit code and the errors.
