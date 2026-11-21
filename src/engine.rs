//! The class, singleton, member, global and virtual method names of Godot
//! 4.7.2, from its `extension_api.json`. `just engine-names` rewrites the
//! lists in `src/engine/`, one entry per line in byte order.
use std::collections::BTreeMap;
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

/// Each engine class's members, and the class it inherits, by class name.
static MEMBERS: LazyLock<BTreeMap<&str, Members>> = LazyLock::new(|| {
    include_str!("engine/members.txt")
        .lines()
        .filter_map(class_members)
        .collect()
});

/// The global constants, the values of the global enums, and the utility
/// functions, such as `KEY_ESCAPE`, `TYPE_INT` and `is_instance_valid`.
static GLOBALS: LazyLock<Vec<&str>> =
    LazyLock::new(|| include_str!("engine/globals.txt").lines().collect());

/// The constants and functions of `@GDScript`, which `extension_api.json`
/// leaves out, as `godot --doctool` lists them.
const GDSCRIPT_GLOBALS: [&str; 20] = [
    "Color8",
    "INF",
    "NAN",
    "PI",
    "TAU",
    "assert",
    "char",
    "convert",
    "dict_to_inst",
    "get_stack",
    "inst_to_dict",
    "is_instance_of",
    "len",
    "load",
    "ord",
    "preload",
    "print_debug",
    "print_stack",
    "range",
    "type_exists",
];

/// What one engine class declares itself.
struct Members {
    /// `None` for `Object`.
    parent: Option<&'static str>,
    /// Methods, properties, signals, constants, enums and enum values, in
    /// byte order.
    names: Vec<&'static str>,
}

/// A line of `members.txt`: the class name, its parent or `-`, then its
/// members.
fn class_members(line: &'static str) -> Option<(&'static str, Members)> {
    let mut words = line.split(' ');
    let class = words.next()?;
    let parent = words.next().filter(|&parent| parent != "-");
    let names = words.collect();
    Some((class, Members { parent, names }))
}

/// Whether `name` is an engine class or type a script can name.
pub(crate) fn is_class(name: &str) -> bool {
    CLASSES.binary_search(&name).is_ok()
}

/// Whether `name` is an engine singleton.
pub(crate) fn is_singleton(name: &str) -> bool {
    SINGLETONS.binary_search(&name).is_ok()
}

/// Whether the engine class `class` or a class it inherits declares a
/// member `name`. `false` for a name that is no engine class.
pub(crate) fn has_member(class: &str, name: &str) -> bool {
    let mut members = MEMBERS.get(class);
    while let Some(class) = members {
        if class.names.binary_search(&name).is_ok() {
            return true;
        }
        members = class.parent.and_then(|parent| MEMBERS.get(parent));
    }
    false
}

/// Whether `name` is a global constant, global enum value or utility
/// function of the engine, or a global name of `GDScript`.
pub(crate) fn is_global(name: &str) -> bool {
    GLOBALS.binary_search(&name).is_ok() || GDSCRIPT_GLOBALS.contains(&name)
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
        for list in [&CLASSES, &SINGLETONS, &VIRTUAL_METHODS, &GLOBALS] {
            assert!(list.is_sorted(), "run `just engine-names`");
        }
        for (class, members) in MEMBERS.iter() {
            assert!(
                members.names.is_sorted(),
                "{class}: run `just engine-names`"
            );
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

    #[test]
    fn has_member_walks_the_engine_class_chain() {
        // `position` is Node2D's, `queue_free` Node's, `connect` Object's.
        for name in [
            "position",
            "queue_free",
            "NOTIFICATION_READY",
            "connect",
            "ProcessMode",
        ] {
            assert!(has_member("Sprite2D", name), "{name}");
        }
        assert!(!has_member("Node", "position"));
        assert!(!has_member("Player", "position"));
    }

    #[test]
    fn is_global_holds_the_global_scope_and_gdscript_names() {
        for name in [
            "KEY_ESCAPE",
            "OK",
            "TYPE_INT",
            "is_instance_valid",
            "PI",
            "range",
        ] {
            assert!(is_global(name), "{name}");
        }
        assert!(!is_global("position"));
    }
}
