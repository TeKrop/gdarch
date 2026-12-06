---
name: implement-workflow
description: The gdarch steps around /implement for Rust code (branch, reviews, benchmark, PR, Sourcery replies). Load before you run /implement on Rust work in this repo.
---

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Compare `just bench` on the PR's base commit and on the branch. Run them once every code change is committed, back to back, in the foreground. Run nothing else at the same time: no subagent, build or test, since load makes the numbers noisy. Check out the base in a git worktree in the scratchpad, with its own `CARGO_TARGET_DIR` and a symlink to `.corpora`. `just bench` overwrites `bench.md`, so copy each run's table to the session scratchpad. A slowdown counts when a corpus's mean time grows by more than 10%, beyond the ± ranges of both runs. Ignore speedups. If you find a slowdown, look for its root cause: profile it, or bisect the branch's commits. If the fix is obvious, commit it and compare again. If it isn't, stop before you open the PR, report what you found with the options, and wait for the user to decide.
6. Open a PR. Put the before and after bench tables in its description.
7. Wait for the Sourcery AI review on the PR. Poll with `gh pr view` and `gh api repos/{owner}/{repo}/pulls/<n>/comments` until Sourcery has posted. Don't stop at the PR.
8. Assess each Sourcery comment against the code and put it in one of three groups:
    - Relevant: it names a real bug, a rule from CLAUDE.md or this skill, or a clear improvement. Fix it, then reply on the comment thread with `gh api` saying what changed and the commit.
    - Not relevant: it is wrong, already handled, or out of scope for the PR. Don't change the code. Reply on the thread with the reason.
    - Unsure: ask the user which group it belongs in. Don't fix it or reply until they decide.
9. Push the fixes in a new commit. Never force-push or resolve threads for the reviewer.

Keep the main context small:

- `/code-review` already runs its two reviews in fresh sub-agents, so call it as is.
- `/beautiful-rust:rust-review` does not. Run it in a subagent with a fresh context. Pass it the branch name and the base to diff against, and have it return only the findings.
- Fix review findings (steps 2, 4 and 8) in a subagent too. Give it the findings and the branch, and have it return a short summary of what it changed.
