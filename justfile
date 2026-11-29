# List every recipe in the order this file defines them.
help:
    just --list --unsorted

# Install the dev tools pinned in Cargo.toml into .bin/.
install-tools:
    cargo bin --install

# Build the gdarch binary in the given profile, debug or release.
[no-exit-message]
build profile="debug":
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ profile }}" in
        debug) cargo build --locked ;;
        release) cargo build --locked --release ;;
        *) echo "Unknown profile '{{ profile }}': use debug or release." >&2; exit 1 ;;
    esac

# Run gdarch with the given arguments.
run *args:
    cargo run --locked -- {{ args }}

# Run the built gdarch binary without building it. Start with `debug` or `release`; the default is release.
[no-exit-message]
exec *args:
    #!/usr/bin/env bash
    set -euo pipefail
    set -- {{ args }}
    profile=release
    case "${1:-}" in debug|release) profile=$1; shift ;; esac
    bin="${CARGO_TARGET_DIR:-target}/$profile/gdarch"
    [ -x "$bin" ] || { echo "No $profile binary at $bin. Build it with: just build $profile" >&2; exit 1; }
    exec "$bin" "$@"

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

# Fail on any function in src/ whose cognitive complexity is over 15, and on any
# file in src/ with more than 500 lines before its first top-level #[cfg(test)].
# rust-code-analysis exits 0 even when it can't parse a file. It may drop the file,
# which the file count catches, or keep it with functions missing, which nothing catches.
complexity:
    #!/usr/bin/env bash
    set -euo pipefail
    report=$(cargo bin rust-code-analysis-cli -m -O json -p src)
    files=$(find src -name '*.rs' | wc -l)
    scored=$(jq -s length <<<"$report")
    [ "$files" -eq "$scored" ] || { echo "rust-code-analysis could not parse $((files - scored)) file(s)"; exit 1; }
    over=$(jq -r '. as $f | .. | objects | select(.kind? == "function" and .name != "<anonymous>" and .metrics.cognitive.sum > 15) | "\($f.name):\(.start_line): \(.name) has cognitive complexity \(.metrics.cognitive.sum) (max 15)"' <<<"$report")
    # Tests next to the code don't count, so the limit doesn't push them out. Nor does
    # anything below the first top-level #[cfg(test)], so keep code above test helpers.
    long=$(find src -name '*.rs' | sort | while read -r file; do
        lines=$(awk '/^#\[cfg\(test\)\]/ { exit } { n++ } END { print n + 0 }' "$file")
        [ "$lines" -le 500 ] || echo "$file: $lines code lines (max 500)"
    done)
    [ -z "$over$long" ] || { printf '%s\n' "$over" "$long" | sed '/^$/d'; exit 1; }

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

# Rewrite the engine names in src/engine/ from the given Godot binary's extension API.
engine-names godot="godot":
    #!/usr/bin/env bash
    set -euo pipefail
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    (cd "$dir" && {{ godot }} --headless --dump-extension-api >/dev/null 2>&1)
    api="$dir/extension_api.json"
    jq -r '.header.version_full_name' "$api"
    # `Variant` is a GDScript type that the extension API never names.
    jq -r '(.classes, .builtin_classes, .global_enums, .native_structures)[].name, "Variant" | select(contains(".") | not)' "$api" | LC_ALL=C sort -u > src/engine/classes.txt
    jq -r '.singletons[].name' "$api" | LC_ALL=C sort -u > src/engine/singletons.txt
    jq -r '.classes[].methods[]? | select(.is_virtual) | .name' "$api" | LC_ALL=C sort -u > src/engine/virtual_methods.txt
    # One line per class: its name, its parent or `-`, then its members in byte order.
    jq -r '.classes[] | [.name, (.inherits // "-"), ([.methods[]?.name, .properties[]?.name, .signals[]?.name, .constants[]?.name, .enums[]?.name, .enums[]?.values[].name] | unique[])] | join(" ")' "$api" | LC_ALL=C sort > src/engine/members.txt
    jq -r '.global_constants[].name, .global_enums[].values[].name, .utility_functions[].name' "$api" | LC_ALL=C sort -u > src/engine/globals.txt

# Look for typos in the whole repo.
typos:
    cargo bin typos

# Check dependencies for advisories, licenses, duplicates and sources.
deps:
    cargo bin cargo-deny check

# Build the crate the way crates.io would receive it.
package:
    cargo package --locked

# Build the docs site and fail on any broken page link or anchor.
site:
    uv run zensical build --strict --clean -f docs/zensical.toml

# Build the docs site and check every link, external ones included.
site-links:
    just site
    cargo bin lychee --no-progress docs/site

# Serve the docs site locally and open it in the browser.
site-serve:
    uv run zensical serve -f docs/zensical.toml --open

# Clone material-maker and Pixelorama at their pinned commits into .corpora/.
corpora:
    #!/usr/bin/env bash
    set -euo pipefail
    clone() {
        dir=.corpora/$1
        [ "$(git -C "$dir" rev-parse HEAD 2>/dev/null)" = "$3" ] && return
        rm -rf "$dir"
        git init -q "$dir"
        git -C "$dir" fetch -q --depth 1 "https://github.com/$2.git" "$3"
        git -C "$dir" checkout -q FETCH_HEAD
    }
    clone material-maker RodZill4/material-maker 7d6daae3c74c09720afe4138ce09699ab3591ce1
    clone pixelorama Orama-Interactive/Pixelorama 6e76284b50d3e2948a423dcb37a96e3897fef3f5

# Check the corpora's expected results. Add teklondike with GDARCH_TEKLONDIKE=<path to 5fd4750>.
test-corpora: corpora
    cargo test --locked --test corpora -- --include-ignored {{ if env("GDARCH_TEKLONDIKE", "") == "" { "--skip teklondike" } else { "" } }}

# Time the release binary on both corpora with hyperfine, and write the table to bench.md.
# It reports times and never fails on one, since a laptop and a CI runner differ.
bench: corpora
    just build release
    cargo bin hyperfine --warmup 2 --ignore-failure --export-markdown bench.md \
        -n material-maker "target/release/gdarch check .corpora/material-maker" \
        -n pixelorama "target/release/gdarch check .corpora/pixelorama"

# Run everything CI runs. This recipe changes no files.
check:
    cargo fmt --all --check
    just lint
    just complexity
    just arch
    just doc
    just test --check
    just typos
    just deps
    just package
    just site
