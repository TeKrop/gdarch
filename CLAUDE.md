# Project instructions

## Rust work with /implement

When you write Rust code through `/implement`:

1. Create a branch before you invoke the skill.
2. When the skill finishes, fix every code review finding it left open.
3. Run `/beautiful-rust:rust-review` on the branch's changes.
4. Fix every finding from that review and put the fixes in a new commit.
5. Open a PR.

## Rust style

- Name a closure parameter (`|used| used.id`) instead of destructuring a struct in it (`|Use { id, .. }| id`) when the pattern would not fit on one line. rustfmt keeps a struct pattern on one line only up to 18 characters, and splits a longer one into one field per line.
