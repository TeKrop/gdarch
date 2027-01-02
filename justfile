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

# Install the completion script of the current source for bash, zsh or fish in your home folder.
[no-exit-message]
completions shell:
    #!/usr/bin/env bash
    set -euo pipefail
    case "{{ shell }}" in
        bash) file="${XDG_DATA_HOME:-$HOME/.local/share}/bash-completion/completions/gdarch" ;;
        zsh) file="$HOME/.zfunc/_gdarch" ;;
        fish) file="${XDG_CONFIG_HOME:-$HOME/.config}/fish/completions/gdarch.fish" ;;
        *) echo "Unknown shell '{{ shell }}': use bash, zsh or fish, or see \`gdarch completions --help\`." >&2; exit 1 ;;
    esac
    script=$(cargo run --quiet --locked -- completions "{{ shell }}")
    mkdir -p "$(dirname "$file")"
    printf '%s\n' "$script" > "$file"
    echo "Wrote $file"
    if [ "{{ shell }}" = zsh ]; then echo "Put fpath=(~/.zfunc \$fpath) in ~/.zshrc before compinit."; fi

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
    # llms-full.txt copies the other pages, so write it again once they are written.
    GDARCH_UPDATE_DOCS=1 cargo test --locked --lib docs::llms

# godot-cpp commit that the engine name tables are generated from.
godot_cpp_commit := "7d69bf214ce5f4bd2a75ce9047f606bdd536e679"

# Write the engine names of Godot 4.<minor> into the given folder, from godot-cpp's extension API.
[private]
engine-names-into minor out:
    #!/usr/bin/env bash
    set -euo pipefail
    # SHA-256 of godot-cpp's gdextension/extension_api-4-<minor>.json at the pinned commit.
    case "{{ minor }}" in
        7) want=53d37f85be32b6d10fb2266ca51f6ef0c3a55728acdb7c8301b1458a93c00943 ;;
        8) want=c0be5e2f1eaf3243e32acaf7bce04c591bcae6a6cab1246c446db9c6e3e81af5 ;;
        *) echo "engine-names has no pinned godot-cpp file for Godot 4.{{ minor }}." >&2; exit 1 ;;
    esac
    api=$(mktemp)
    trap 'rm -f "$api"' EXIT
    curl -sSfL "https://raw.githubusercontent.com/godotengine/godot-cpp/{{ godot_cpp_commit }}/gdextension/extension_api-4-{{ minor }}.json" -o "$api"
    got=$(sha256sum "$api" | cut -d' ' -f1)
    [ "$got" = "$want" ] || { echo "extension_api-4-{{ minor }}.json has SHA-256 $got, expected $want." >&2; exit 1; }
    out="{{ out }}"
    mkdir -p "$out"
    # `Variant` is a GDScript type that the extension API never names.
    jq -r '(.classes, .builtin_classes, .global_enums, .native_structures)[].name, "Variant" | select(contains(".") | not)' "$api" | LC_ALL=C sort -u > "$out/classes.txt"
    jq -r '.singletons[].name' "$api" | LC_ALL=C sort -u > "$out/singletons.txt"
    jq -r '.classes[].methods[]? | select(.is_virtual) | .name' "$api" | LC_ALL=C sort -u > "$out/virtual_methods.txt"
    # One line per class: its name, its parent or `-`, then its members in byte order.
    jq -r '.classes[] | [.name, (.inherits // "-"), ([.methods[]?.name, .properties[]?.name, .signals[]?.name, .constants[]?.name, .enums[]?.name, .enums[]?.values[].name] | unique[])] | join(" ")' "$api" | LC_ALL=C sort > "$out/members.txt"
    jq -r '.global_constants[].name, .global_enums[].values[].name, .utility_functions[].name' "$api" | LC_ALL=C sort -u > "$out/globals.txt"

# Rewrite src/engine/4.<minor>/ from godot-cpp's extension API, after checking the file's SHA-256.
engine-names minor:
    #!/usr/bin/env bash
    set -euo pipefail
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    just engine-names-into "{{ minor }}" "$tmp"
    rm -rf "src/engine/4.{{ minor }}"
    mkdir -p "src/engine/4.{{ minor }}"
    cp "$tmp"/*.txt "src/engine/4.{{ minor }}/"

# Fail when a table in src/engine/ differs from what `just engine-names` generates. Needs the network.
engine-names-check:
    #!/usr/bin/env bash
    set -euo pipefail
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    count=0
    for dir in src/engine/4.*/; do
        minor=$(basename "$dir"); minor=${minor#4.}
        just engine-names-into "$minor" "$tmp/4.$minor"
        diff -r "$tmp/4.$minor" "$dir" || { echo "src/engine/4.$minor is stale or edited by hand. Run: just engine-names $minor" >&2; exit 1; }
        echo "4.$minor: SHA-256 matches the pin and the tables match godot-cpp {{ godot_cpp_commit }}"
        count=$((count + 1))
    done
    echo "engine-names-check: $count version(s) up to date"

# Look for typos in the whole repo.
typos:
    cargo bin typos

# Check dependencies for advisories, licenses, duplicates and sources.
deps:
    cargo bin cargo-deny check

# Build the crate the way crates.io would receive it.
package:
    cargo package --locked

# Copy CHANGELOG.md and ROADMAP.md into docs/src as the release notes and roadmap
# pages, with front matter and an icon in the title. Git ignores the copies.
[private]
site-pages:
    #!/usr/bin/env bash
    set -euo pipefail
    page() {
        local src=$1 icon=$2 title=$3 page=$4
        printf -- '---\nicon: lucide/%s\nhide:\n  - navigation\n---\n\n' "$icon" > "docs/src/$page"
        awk -v title="# :lucide-$icon: $title" '!done && /^# / { print title; done = 1; next } 1' "$src" >> "docs/src/$page"
    }
    page CHANGELOG.md scroll-text "Release notes" release-notes.md
    page ROADMAP.md milestone Roadmap roadmap.md

# Build the docs site and fail on any broken page link or anchor.
site: site-pages
    uv run zensical build --strict --clean -f docs/zensical.toml

# Build the docs site and check every link, external ones included.
site-links:
    just site
    cargo bin lychee --no-progress docs/site

# Restart `just site-serve` after editing CHANGELOG.md or ROADMAP.md, which it copies only at start.
# Serve the docs site locally and open it in the browser.
site-serve: site-pages
    uv run zensical serve -f docs/zensical.toml --open

# Clone the corpora at their pinned commits into .corpora/, each only when missing. A corpus
# that can't be cloned gives a warning and is skipped. Set
# GDARCH_TEKLONDIKE=<path to the private repo> to add teklondike, cloned from its HEAD.
corpora:
    #!/usr/bin/env bash
    set -euo pipefail
    clone() {
        dir=.corpora/$1
        [ -d "$dir" ] && return
        git init -q "$dir" && git -C "$dir" fetch -q --depth 1 "$2" "$3" && git -C "$dir" checkout -q FETCH_HEAD && return
        # Remove the partial clone, or the next run would take it for a complete one.
        rm -rf "$dir"
        echo "${GITHUB_ACTIONS:+::warning::}Skipped corpus $1: could not clone $2"
    }
    clone material-maker https://github.com/RodZill4/material-maker.git 842d7e17cdf1060793b4ae57d70d98f1b7b972a6
    clone pixelorama https://github.com/Orama-Interactive/Pixelorama.git dbeabd784aabd960313c0b0cad45ea9eef868497
    clone godot-game-template https://github.com/Maaack/Godot-Game-Template.git d6ea8878f9ed8c40ace003b12ce0d00af68415ea
    clone godot-open-rpg https://github.com/gdquest-demos/godot-open-rpg.git d59f2f71bc046ac53239a4e590861269e7100a36
    clone godsvg https://github.com/MewPurPur/GodSVG.git adb33da236ab5bcd19996ea4a381a3d47aa3f59f
    clone gozen https://codeberg.org/gozen/gozen.git c8bf81a57f902915815500c43bfb9b61599bbb20
    clone tps-demo https://github.com/godotengine/tps-demo.git a82f15448e9b015440d3bbdf5e10801b260c4e9f
    if [ -n "${GDARCH_TEKLONDIKE:-}" ] && [ ! -d .corpora/teklondike ]; then
        git clone -q "$GDARCH_TEKLONDIKE" .corpora/teklondike
    fi

# Check the corpora's expected results. Teklondike runs when GDARCH_TEKLONDIKE is set.
test-corpora: corpora
    cargo test --locked --test corpora -- --include-ignored {{ if env("GDARCH_TEKLONDIKE", "") == "" { "--skip teklondike" } else { "" } }}

# Time the release binary on every corpus with hyperfine, and write the table to bench.md.
# It reports times and never fails on one, since a laptop and a CI runner differ.
bench: corpora
    #!/usr/bin/env bash
    set -euo pipefail
    just build release
    args=()
    for dir in .corpora/*/; do
        # gozen keeps its project.godot in src/.
        root=$(dirname "$(find "$dir" -maxdepth 2 -name project.godot | head -1)")
        args+=(-n "$(basename "$dir")" "target/release/gdarch check $root")
    done
    cargo bin hyperfine --warmup 2 --ignore-failure --export-markdown bench.md "${args[@]}"

# GODOT names the Godot to run; the default is the `godot` on PATH.
# Run the editor plugin's tests in a headless Godot editor, with this repo's gdarch.
plugin-test:
    #!/usr/bin/env bash
    set -euo pipefail
    cargo build --locked
    bin=$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)
    # Git Bash can give `D:/...` here, and the colon would split it in PATH.
    if command -v cygpath > /dev/null; then bin=$(cygpath -u "$bin"); fi
    # The plugin looks in the cargo folder first, so an empty one hides an installed gdarch.
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    CARGO_HOME="$tmp" PATH="$bin:$PATH" "${GODOT:-godot}" --headless --editor --path editor --script res://tests/run.gd

# The gdscript-formatter release that `just plugin-lint` accepts. ci.yml has its SHA-256.
gdscript_formatter_version := "0.28.0"

# Check the editor plugin's code with gdarch's strict preset and gdscript-formatter.
plugin-lint:
    #!/usr/bin/env bash
    set -euo pipefail
    got=$(gdscript-formatter --version) || { echo "Install gdscript-formatter {{ gdscript_formatter_version }} from https://github.com/GDQuest/GDScript-formatter/releases" >&2; exit 1; }
    [ "$got" = "gdscript-formatter {{ gdscript_formatter_version }}" ] || { echo "Found $got, expected {{ gdscript_formatter_version }}." >&2; exit 1; }
    gdscript-formatter --check editor
    # gdarch flags nothing under addons/, so check a copy at the root of its own project.
    tmp=$(mktemp -d)
    trap 'rm -rf "$tmp"' EXIT
    cp -r editor/addons/gdarch/. "$tmp"
    touch "$tmp/project.godot"
    echo 'preset = "strict"' > "$tmp/gdarch.toml"
    cargo run --quiet --locked -- check --error all "$tmp"

# Run everything the `check` job of CI runs. This recipe changes no files.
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
