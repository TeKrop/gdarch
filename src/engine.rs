//! The class, singleton and virtual method names of Godot 4.7.2, from its
//! `extension_api.json`. `just engine-names` rewrites the lists in
//! `src/engine/`, one name per line in byte order.
use std::sync::LazyLock;

/// Engine classes, builtin types such as `Vector2`, global enums such as
/// `Error`, native structures, and `Variant`.
static CLASSES: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("engine/classes.txt").lines().collect());

/// The engine singletons, such as `Input`.
static SINGLETONS: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("engine/singletons.txt").lines().collect());

/// The virtual methods of every engine class, such as `_ready`.
static VIRTUAL_METHODS: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("engine/virtual_methods.txt").lines().collect());

/// Whether `name` is an engine class or type a script can name.
pub(crate) fn is_class(name: &str) -> bool {
    CLASSES.binary_search(&name).is_ok()
}

/// Whether `name` is an engine singleton.
pub(crate) fn is_singleton(name: &str) -> bool {
    SINGLETONS.binary_search(&name).is_ok()
}

/// Whether some engine class declares a virtual method `name`.
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "the script structure rules (#58) read it")
)]
pub(crate) fn is_virtual_method(name: &str) -> bool {
    VIRTUAL_METHODS.binary_search(&name).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lists_are_sorted_for_binary_search() {
        for list in [&CLASSES, &SINGLETONS, &VIRTUAL_METHODS] {
            assert!(list.is_sorted(), "run `just engine-names`");
        }
    }

    #[test]
    fn the_lists_hold_engine_names() {
        for name in ["Node2D", "Vector2", "Error", "Variant", "Input"] {
            assert!(is_class(name), "{name}");
        }
        assert!(is_singleton("Input"));
        assert!(!is_singleton("Node2D"));
        assert!(is_virtual_method("_ready"));
        assert!(!is_class("Player"));
        assert!(!is_virtual_method("ready"));
    }
}
