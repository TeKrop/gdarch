# Pass project build inputs as parameters, not one struct

[Pass project-wide inputs to the Project build as one value](https://github.com/TeKrop/gdarch/issues/301) asked whether `analyze` should gather `on_disk`, the settings, `extension_classes`, `godot` and `wiring_scripts` in one value. It doesn't. Since the tests build a `Project` through `in_memory::check`, `build_project` has one caller, the pure half of `analyze`, and `graph::build` has one caller, `build_project`. A struct would only move the parameters: a new input would still touch the struct and the one place that builds it. `graph::build` takes 7 parameters, clippy's default `too_many_arguments` limit.

`build.rs` stays its own module: it extracts the facts and the parse warnings, and `graph` resolves references and finds tangles. `graph::build` takes `OnDisk` by value and moves its `files` into `Project.disk_files`, so `build_project` no longer patches that field after the build.

Revisit this if a second function builds a `Project`, or if `graph::build` needs an eighth parameter.
