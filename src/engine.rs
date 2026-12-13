//! The Godot versions gdarch checks against, and the class, singleton,
//! member, global and virtual method names of each, from godot-cpp's
//! `extension_api.json`. `just engine-names <minor>` rewrites the lists in
//! `src/engine/<version>/`, one entry per line in byte order.
use std::collections::BTreeMap;
use std::str::FromStr;
use std::sync::LazyLock;
use std::{fmt, iter};

/// A Godot version gdarch checks a project against. The variant order is
/// the supported list: the first is the oldest supported version, and the
/// last, the default, is the newest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
#[non_exhaustive]
pub enum GodotVersion {
    /// Godot 4.7, with the names of 4.7.2.
    V4_7,
    /// Godot 4.8, with the names of 4.8-stable.
    #[default]
    V4_8,
}

/// The engine names of one Godot version.
struct Tables {
    /// Engine classes, builtin types such as `Vector2`, global enums such as
    /// `Error`, native structures, and `Variant`.
    classes: Vec<&'static str>,
    /// The engine singletons, such as `Input`.
    singletons: Vec<&'static str>,
    /// The virtual methods of every engine class, such as `_ready`.
    virtual_methods: Vec<&'static str>,
    /// Each engine class's members, and the class it inherits, by class name.
    members: BTreeMap<&'static str, Members>,
    /// The global constants, the values of the global enums, and the utility
    /// functions, such as `KEY_ESCAPE`, `TYPE_INT` and `is_instance_valid`.
    globals: Vec<&'static str>,
}

/// The [`Tables`] parsed from the files in `src/engine/<$dir>/`, on first use.
macro_rules! tables {
    ($dir:literal) => {
        LazyLock::new(|| Tables {
            classes: lines(include_str!(concat!("engine/", $dir, "/classes.txt"))),
            singletons: lines(include_str!(concat!("engine/", $dir, "/singletons.txt"))),
            virtual_methods: lines(include_str!(concat!(
                "engine/",
                $dir,
                "/virtual_methods.txt"
            ))),
            members: include_str!(concat!("engine/", $dir, "/members.txt"))
                .lines()
                .filter_map(class_members)
                .collect(),
            globals: lines(include_str!(concat!("engine/", $dir, "/globals.txt"))),
        })
    };
}

/// The engine names of Godot 4.7.
static TABLES_4_7: LazyLock<Tables> = tables!("4.7");

/// The engine names of Godot 4.8.
static TABLES_4_8: LazyLock<Tables> = tables!("4.8");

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

/// The lines of `text`.
fn lines(text: &'static str) -> Vec<&'static str> {
    text.lines().collect()
}

impl GodotVersion {
    /// Every supported version, oldest first.
    pub const ALL: &'static [Self] = &[Self::V4_7, Self::V4_8];

    /// The version that Godot docs and source links point to: the newest
    /// supported version with a stable Godot release. Move it to the next
    /// variant when that version is released.
    pub const LINK_VERSION: Self = Self::V4_8;

    /// The supported versions in prose, such as `4.7 and 4.8`.
    #[must_use]
    pub fn supported() -> String {
        let names: Vec<&str> = Self::ALL.iter().copied().map(Self::as_str).collect();
        match names.split_last() {
            Some((last, [])) => (*last).to_string(),
            Some((last, rest)) => format!("{} and {last}", rest.join(", ")),
            None => String::new(),
        }
    }

    /// The oldest supported version.
    pub(crate) const fn oldest() -> Self {
        Self::ALL[0]
    }

    /// The newest supported version, the default.
    pub(crate) const fn newest() -> Self {
        Self::ALL[Self::ALL.len() - 1]
    }

    // A new variant fails to compile here, a reminder to add it to `ALL`,
    // which `all_lists_every_variant` then checks.
    #[cfg(test)]
    const _ALL_IS_COMPLETE: () = match Self::V4_7 {
        Self::V4_7 | Self::V4_8 => (),
    };

    /// The version as `config/features` and `--godot-version` write it,
    /// such as `4.7`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::V4_7 => "4.7",
            Self::V4_8 => "4.8",
        }
    }

    /// The major and minor numbers, which order the version against one a
    /// project declares.
    pub(crate) const fn number(self) -> (u32, u32) {
        match self {
            Self::V4_7 => (4, 7),
            Self::V4_8 => (4, 8),
        }
    }

    /// The engine names of this version.
    fn tables(self) -> &'static Tables {
        match self {
            Self::V4_7 => &TABLES_4_7,
            Self::V4_8 => &TABLES_4_8,
        }
    }

    /// Whether a script's `extends` may name a `uid://` path.
    ///
    /// - 4.7: yes. `resolve_class_inheritance` passes any `extends_path` to
    ///   `get_depended_parser_for`, which loads a `uid://` path
    ///   (`modules/gdscript/gdscript_analyzer.cpp`, 4.7-stable, lines 437-444).
    /// - 4.8: no. It refuses to compile the script, since a path without the
    ///   `gd` extension "is not a `GDScript`"
    ///   (`modules/gdscript/gdscript_analyzer.cpp`, 4.8-stable, lines 443-446).
    pub(crate) const fn extends_takes_uid(self) -> bool {
        match self {
            Self::V4_7 => true,
            Self::V4_8 => false,
        }
    }

    /// Whether a `[node]` without a `name` makes Godot reject the scene.
    ///
    /// - 4.7: no. `_parse_node_tag` skips the missing name and reads on
    ///   (`scene/resources/resource_format_text.cpp`, 4.7-stable, lines 202-204).
    /// - 4.8: yes. It fails with `ERR_FILE_CORRUPT` and "Missing 'name' field
    ///   from node tag" (`scene/resources/resource_format_text.cpp`, 4.8-stable,
    ///   lines 201-207).
    pub(crate) const fn node_needs_name(self) -> bool {
        match self {
            Self::V4_7 => false,
            Self::V4_8 => true,
        }
    }

    /// Whether `name` is an engine class or type a script can name.
    pub(crate) fn is_class(self, name: &str) -> bool {
        self.tables().classes.binary_search(&name).is_ok()
    }

    /// Every engine class or type a script can name, in byte order.
    pub(crate) fn classes(self) -> &'static [&'static str] {
        &self.tables().classes
    }

    /// Whether `name` is an engine singleton.
    pub(crate) fn is_singleton(self, name: &str) -> bool {
        self.tables().singletons.binary_search(&name).is_ok()
    }

    /// Whether the engine class `class` or a class it inherits declares a
    /// member `name`. `false` for a name that is no engine class.
    pub(crate) fn has_member(self, class: &str, name: &str) -> bool {
        let all = &self.tables().members;
        let mut chain = iter::successors(all.get(class), |members| {
            members.parent.and_then(|parent| all.get(parent))
        });
        chain.any(|members| members.names.binary_search(&name).is_ok())
    }

    /// Whether `name` is a global constant, global enum value or utility
    /// function of the engine, or a global name of `GDScript`.
    pub(crate) fn is_global(self, name: &str) -> bool {
        self.tables().globals.binary_search(&name).is_ok() || GDSCRIPT_GLOBALS.contains(&name)
    }

    /// Whether some engine class declares a virtual method `name`.
    pub(crate) fn is_virtual_method(self, name: &str) -> bool {
        self.tables().virtual_methods.binary_search(&name).is_ok()
    }
}

impl fmt::Display for GodotVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The error [`GodotVersion::from_str`] returns for a name that is no
/// supported version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownGodotVersion;

impl fmt::Display for UnknownGodotVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("not a supported Godot version")
    }
}

impl std::error::Error for UnknownGodotVersion {}

impl FromStr for GodotVersion {
    type Err = UnknownGodotVersion;

    /// The supported version that [`as_str`](Self::as_str) writes as `name`.
    fn from_str(name: &str) -> Result<Self, Self::Err> {
        let mut versions = Self::ALL.iter().copied();
        versions
            .find(|godot| godot.as_str() == name)
            .ok_or(UnknownGodotVersion)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each supported version with each of `names`.
    fn every_version(
        names: &'static [&'static str],
    ) -> impl Iterator<Item = (GodotVersion, &'static str)> {
        GodotVersion::ALL
            .iter()
            .flat_map(|&godot| names.iter().map(move |&name| (godot, name)))
    }

    #[test]
    fn the_newest_version_is_the_default() {
        assert_eq!(GodotVersion::newest(), GodotVersion::default());
        assert!(GodotVersion::ALL.is_sorted());
    }

    #[test]
    fn a_version_parses_from_its_name() {
        for &godot in GodotVersion::ALL {
            assert_eq!(godot.as_str().parse(), Ok(godot));
        }
        for name in ["4.6", "4.7.2"] {
            assert_eq!(
                name.parse::<GodotVersion>(),
                Err(UnknownGodotVersion),
                "{name}"
            );
        }
    }

    #[test]
    fn a_version_number_matches_its_name() {
        for godot in GodotVersion::ALL {
            let (major, minor) = godot.number();
            assert_eq!(godot.as_str(), format!("{major}.{minor}"));
        }
    }

    #[test]
    #[expect(
        clippy::as_conversions,
        reason = "only `as` reads a fieldless enum's discriminant"
    )]
    fn all_lists_every_variant() {
        // Variants count up from 0 in declaration order, and the newest, the default, comes last.
        let variants = GodotVersion::default() as usize + 1;
        assert_eq!(
            GodotVersion::ALL.len(),
            variants,
            "add the new variant to `GodotVersion::ALL`"
        );
    }

    #[test]
    fn the_lists_are_sorted_for_binary_search() {
        for godot in GodotVersion::ALL {
            let tables = godot.tables();
            let lists = [
                &tables.classes,
                &tables.singletons,
                &tables.virtual_methods,
                &tables.globals,
            ];
            assert!(
                lists.iter().all(|list| list.is_sorted()),
                "{godot:?}: run `just engine-names`"
            );
            let unsorted: Vec<_> = tables
                .members
                .iter()
                .filter(|(_, members)| !members.names.is_sorted())
                .map(|(class, _)| class)
                .collect();
            assert!(
                unsorted.is_empty(),
                "{godot:?} {unsorted:?}: run `just engine-names`"
            );
        }
    }

    #[test]
    fn the_lists_hold_engine_names() {
        for (godot, name) in every_version(&["Node2D", "Vector2", "Error", "Variant", "Input"]) {
            assert!(godot.is_class(name), "{godot:?} {name}");
        }
        for godot in GodotVersion::ALL {
            assert!(godot.is_singleton("Input"), "{godot:?}");
            assert!(!godot.is_singleton("Node2D"), "{godot:?}");
            assert!(godot.is_virtual_method("_ready"), "{godot:?}");
            assert!(!godot.is_class("Player"), "{godot:?}");
            assert!(!godot.is_virtual_method("ready"), "{godot:?}");
        }
    }

    #[test]
    fn has_member_walks_the_engine_class_chain() {
        // `position` is Node2D's, `queue_free` Node's, `connect` Object's.
        let names = &[
            "position",
            "queue_free",
            "NOTIFICATION_READY",
            "connect",
            "ProcessMode",
        ];
        for (godot, name) in every_version(names) {
            assert!(godot.has_member("Sprite2D", name), "{godot:?} {name}");
        }
        for godot in GodotVersion::ALL {
            assert!(!godot.has_member("Node", "position"), "{godot:?}");
            assert!(!godot.has_member("Player", "position"), "{godot:?}");
        }
    }

    #[test]
    fn is_global_holds_the_global_scope_and_gdscript_names() {
        let names = &[
            "KEY_ESCAPE",
            "OK",
            "TYPE_INT",
            "is_instance_valid",
            "PI",
            "range",
        ];
        for (godot, name) in every_version(names) {
            assert!(godot.is_global(name), "{godot:?} {name}");
        }
        for godot in GodotVersion::ALL {
            assert!(!godot.is_global("position"), "{godot:?}");
        }
    }
}
