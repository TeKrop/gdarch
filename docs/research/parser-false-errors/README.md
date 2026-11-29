# Parser false errors on Godot's test scripts

Throwaway harness for ticket #10. It is never merged.

It parses every `.gd` file under Godot 4.7.2-stable's `modules/gdscript/tests/scripts` (commit `ed1daf0`), except `completion/`, with three parsers. `Cargo.lock` pins the versions:

- tree-sitter-gdscript at git rev `872e2e96905892c954da4101c74b884d0155f4d8` (the lock calls it 6.1.0, but it is the git revision, not the crates.io release), with tree-sitter 0.27.0.
- gdsyntax 0.1.5.
- gdscript-syntax 0.6.1.

`results.tsv` has one row per script: path, the first line of its `.out` file (`NO_OUT` if none), then each parser's first error as `err:<line>:<message>`, or `ok`.

To rerun:

    git clone --depth 1 --branch 4.7.2-stable --filter=blob:none --sparse https://github.com/godotengine/godot.git
    (cd godot && git sparse-checkout set modules/gdscript/tests/scripts)
    cargo run --release -- godot/modules/gdscript/tests/scripts > results.tsv
