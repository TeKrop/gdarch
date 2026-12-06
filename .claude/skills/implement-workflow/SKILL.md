---
name: implement-workflow
description: The gdarch steps around /implement for Rust code (branch, reviews, PR, Sourcery replies). Load before you run /implement on Rust work in this repo.
---

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Open a PR.
6. Wait for the Sourcery AI review on the PR. Poll with `gh pr view` and `gh api repos/{owner}/{repo}/pulls/<n>/comments` until Sourcery has posted. Don't stop at the PR.
7. Assess each Sourcery comment against the code and put it in one of three groups:
    - Relevant: it names a real bug, a rule from CLAUDE.md or this skill, or a clear improvement. Fix it, then reply on the comment thread with `gh api` saying what changed and the commit.
    - Not relevant: it is wrong, already handled, or out of scope for the PR. Don't change the code. Reply on the thread with the reason.
    - Unsure: ask the user which group it belongs in. Don't fix it or reply until they decide.
8. Push the fixes in a new commit. Never force-push or resolve threads for the reviewer.

Keep the main context small:

- `/code-review` already runs its two reviews in fresh sub-agents, so call it as is.
- `/beautiful-rust:rust-review` does not. Run it in a subagent with a fresh context. Pass it the branch name and the base to diff against, and have it return only the findings.
- Fix review findings (steps 2, 4 and 7) in a subagent too. Give it the findings and the branch, and have it return a short summary of what it changed.
