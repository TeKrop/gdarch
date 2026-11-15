# List every recipe in the order this file defines them.
help:
    just --list --unsorted

# Install the dev tools pinned in Cargo.toml into .bin/.
install-tools:
    cargo bin --install

# Build the debug binary.
build:
    cargo build --locked

# Run gdarch with the given arguments.
run *args:
    cargo run --locked -- {{ args }}

# Format every Rust file in place.
format:
    cargo fmt --all

# Apply clippy's fixes, then format.
fix:
    cargo clippy --fix --allow-dirty --allow-staged --all-targets --all-features --locked
    cargo fmt --all

# Run clippy and fail on any warning in gdarch's own code.
lint:
    CARGO_BUILD_WARNINGS=deny cargo clippy --all-targets --all-features --locked

# Check that each module names only the modules strata.toml allows.
arch:
    cargo bin cargo-strata check

# Build the API docs and fail on any warning.
doc:
    CARGO_BUILD_WARNINGS=deny cargo doc --no-deps --locked

# Run every test, and fail on snapshot files that no test uses.
# cargo-insta has no --locked, so cargo fetch checks the lockfile first.
test *args:
    cargo fetch --locked
    cargo bin cargo-insta test --unreferenced reject {{ args }}

# Review new and changed snapshots one by one.
snapshots:
    cargo bin cargo-insta review

# Rewrite the generated docs pages and schemas.
generate:
    GDARCH_UPDATE_DOCS=1 cargo test --locked

# Look for typos in the whole repo.
typos:
    cargo bin typos

# Check dependencies for advisories, licenses, duplicates and sources.
deps:
    cargo bin cargo-deny check

# Build the crate the way crates.io would receive it.
package:
    cargo package --locked

# Build the docs site and check its links offline.
site:
    cargo bin mdbook build docs
    cargo bin lychee --offline --no-progress docs/book

# Build the docs site and check every link, external ones included.
site-links:
    cargo bin mdbook build docs
    cargo bin lychee --no-progress docs/book

# Serve the docs site locally and open it in the browser.
site-serve:
    cargo bin mdbook serve docs --open

# Build the release binary. Timing it on the corpora comes with the corpora ticket.
bench:
    cargo build --release --locked
    @echo "The corpora at pinned commits arrive with the corpora ticket (#70)."

# Run everything CI runs. This recipe changes no files.
check:
    cargo fmt --all --check
    just lint
    just arch
    just doc
    just test --check
    just typos
    just deps
    just package
    just site
