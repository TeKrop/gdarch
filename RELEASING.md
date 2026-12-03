# Releasing

A release is two merges and one manual run. Nothing releases on its own.

1. Merge PRs into `main` with Conventional Commit titles. In 0.x, `feat` and `fix` bump the patch version and a breaking change (`!`) bumps the minor.
2. `release-plz` keeps one release PR open. It bumps `Cargo.toml` and writes `CHANGELOG.md` from the PR titles. Read it, fix the version or the changelog if needed, then merge it.
3. In the Actions tab, run `Release` with `tag = vX.Y.Z`, the version in `Cargo.toml`. Use `tag = dry-run` first to build without releasing.
4. dist builds the six targets, publishes to crates.io, creates the GitHub Release from that version's `CHANGELOG.md` section, then deploys the docs.

Edit `ROADMAP.md` when a post-0.1 issue opens or closes. The docs render it as the roadmap page. They render `CHANGELOG.md` as the release notes page.

Tools in `[package.metadata.bin]` and Zensical in `uv.lock` are bumped by hand. Dependabot covers the rest.

See SPEC.md section 16 for the full pipeline.
