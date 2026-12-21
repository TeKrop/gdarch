# Pass project build inputs as parameters, not one struct

[Pass project-wide inputs to the Project build as one value](https://github.com/TeKrop/gdarch/issues/301) asked whether `analyze` should gather `on_disk`, the settings, `extension_classes`, `godot` and `wiring_scripts` in one value. It doesn't. Since the tests build a `Project` through `in_memory::check`, `build_project` has one caller, the pure half of `analyze`, and `graph::build` has one caller, `build_project`. A struct would only move the parameters: a new input would still touch the struct and the one place that builds it. Revisit this if a second function builds a `Project`.

`wiring_scripts` and `test_files` travel together as `ListedFiles`, since they have the same type and a swap of the two would compile. The other inputs stay parameters.
