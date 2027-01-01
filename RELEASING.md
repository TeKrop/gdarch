# Releasing

Merging the release PR releases. No other merge does.

1. Merge PRs into `main` with Conventional Commit titles. In 0.x, `feat` and `fix` bump the patch version and a breaking change (`!`) bumps the minor.
2. `release-plz` keeps one release PR open. It bumps `Cargo.toml` and writes `CHANGELOG.md` from the PR titles. Read it, fix the version or the changelog if needed, then merge it.
3. The merge changes the package version, so the `Release PR` workflow runs `Release` with `tag = vX.Y.Z`. No other merge changes that version, so none releases anything.
4. dist builds the six targets, publishes to crates.io, creates the GitHub Release from that version's `CHANGELOG.md` section, then deploys the docs and pushes the archives to itch.io.

To build without releasing, run `Release` from the Actions tab with `tag = dry-run`. If the run after a merge fails, fix the cause and run `Release` by hand with `tag = vX.Y.Z`, since the version is already bumped.

To put an issue on the roadmap, give it the `roadmap` label and an `area:` label, whose description is its heading on the page. `ROADMAP.md` links to the open issues with that label, and the docs render it as the roadmap page. They render `CHANGELOG.md` as the release notes page.

Tools in `[package.metadata.bin]`, Zensical in `uv.lock` and butler in `itch.yml` (version and hash) are bumped by hand. Dependabot covers the rest.

See SPEC.md section 16 for the full pipeline, and 16.8 for the itch.io setup.
