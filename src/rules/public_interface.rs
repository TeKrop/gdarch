use std::collections::{BTreeMap, BTreeSet};

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    class_owner_key, declare_rule,
};
use crate::model::{Declaration, DeclarationKind, Level, Project, Violation};

/// The default for `max-methods`.
const fn default_max_methods() -> usize {
    20
}

/// The default for `max-properties`.
const fn default_max_properties() -> usize {
    20
}

/// The default for `max-signals`.
const fn default_max_signals() -> usize {
    10
}

declare_rule! {
    /// Flags a class whose public members exceed a max: `func` and `static
    /// func` against `max-methods`, `var` against `max-properties`, with
    /// `@export` and `static` ones included, and `signal` against
    /// `max-signals`. Every public member is something other files can
    /// depend on, so a wide class is hard to change.
    ///
    /// A member is public when its name has no leading `_`. Each inner class
    /// counts its own members, and the file's class doesn't count them.
    /// `const`, `enum`, inner classes and inherited members don't count.
    /// A method that overrides one of a project base class doesn't count
    /// either, since the base already declares it. The base can be any number
    /// of levels up, or under `addons/`, and its method can be an `@abstract
    /// func`.
    ///
    /// Engine virtual methods such as `_ready` start with `_`, so they never
    /// count, and Godot reports an error by default when a script method
    /// overrides any other engine method. The violation is file-level and
    /// reports the measured count, and how many overrides it leaves out.
    ///
    /// The rule never flags a script that the top-level `test-files` lists,
    /// since a test suite has one public method per test.
    ///
    /// ```gdscript
    /// # flagged, 11 public signals
    /// signal started
    /// signal paused
    /// signal resumed
    /// signal stopped
    /// signal won
    /// signal lost
    /// signal scored
    /// signal died
    /// signal respawned
    /// signal leveled_up
    /// signal quit
    /// ```
    ///
    /// ```gdscript
    /// # passes, 10 public signals
    /// signal started
    /// signal paused
    /// signal resumed
    /// signal stopped
    /// signal won
    /// signal lost
    /// signal scored
    /// signal died
    /// signal respawned
    /// signal quit
    /// signal _debug_toggled
    /// const MAX_LIVES := 3
    /// enum Phase { PLAY, PAUSE }
    ///
    /// class Hud:
    ///     signal shown
    /// ```
    pub(crate) struct PublicInterface {
        #[serde(default = "default_max_methods", rename = "max-methods")]
        methods: usize,
        #[serde(default = "default_max_properties", rename = "max-properties")]
        properties: usize,
        #[serde(default = "default_max_signals", rename = "max-signals")]
        signals: usize,
    }
    meta: Meta {
        id: "public-interface",
        summary: "A class with too many public members",
        problem: "Other files can use every public method, property and signal of this class. The more it has, the harder it is to change without breaking them.",
        help: "Split the class by who uses it, or start names only it uses with `_`",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[
            Setting {
                name: "max-methods",
                default: "20",
                doc: "The most public `func` and `static func` a class may declare, \
                      without the overrides of a project base class's methods.",
                fields: &[],
            },
            Setting {
                name: "max-properties",
                default: "20",
                doc: "The most public `var` a class may declare.",
                fields: &[],
            },
            Setting {
                name: "max-signals",
                default: "10",
                doc: "The most public `signal` a class may declare.",
                fields: &[],
            },
        ],
        baseline: "A threshold entry per class and kind of member, with key `methods`, \
                   `properties` or `signals`, prefixed with the inner class and a `.` \
                   for an inner class, as in `Hud.signals`. It stores the measured \
                   count, and the class passes while its count stays at or below it.",
        why: "GDScript has no access control: every member without a leading `_` \
              is part of what other scripts may call, read or connect to. A class \
              with dozens of them is usually several classes in one file, and each \
              caller makes it harder to change. pylint and gdlint cap public \
              methods per class, at 20 in pylint. Nobody publishes a number for \
              signals, so the 10 is gdarch's choice.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Split the class by what its callers use. Move a group of members \
                     that one kind of caller needs to its own script, and give it a \
                     [`class_name`](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#registering-named-classes) \
                     or keep it as a node of its own. Make members that only the class \
                     uses private with a leading `_`.\n\n\
                     Below, with `max-methods = 3`, `inventory.gd` both holds the items \
                     and writes them to disk. After the fix, `inventory_file.gd` saves \
                     and loads an inventory, and `inventory.gd` keeps two methods.",
            before: &[FixtureFile {
                path: "inventory.gd",
                text: include_str!("../../tests/fixtures/public-interface-fix/before/inventory.gd"),
            }],
            after: &[
                FixtureFile {
                    path: "inventory.gd",
                    text: include_str!("../../tests/fixtures/public-interface-fix/after/inventory.gd"),
                },
                FixtureFile {
                    path: "inventory_file.gd",
                    text: include_str!("../../tests/fixtures/public-interface-fix/after/inventory_file.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "pylint",
                title: "too-many-public-methods (R0904)",
                url: "https://pylint.readthedocs.io/en/stable/user_guide/messages/refactor/too-many-public-methods.html",
                quote: "Used when class has too many public methods, try to reduce this to get a simpler (and so easier to use) class.",
                strength: Strength::Loose,
                note: Some("A Python linter. Its `max-public-methods` defaults to 20. It counts overrides, and gdarch doesn't."),
            },
            Source {
                publisher: "gdtoolkit",
                title: "Linter",
                url: "https://github.com/Scony/godot-gdscript-toolkit/wiki/3.-Linter",
                quote: "`max-public-methods` - validates maximum number of public methods (class-level functions).",
                strength: Strength::Loose,
                note: Some("No number on the page. No source gives one for properties or signals."),
            },
        ],
    }
}

/// A kind of public member that `public-interface` counts against its own max.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Count {
    Methods,
    Properties,
    Signals,
}

impl Count {
    /// What a declaration of `kind` counts as, or `None` when it doesn't count.
    const fn of(kind: DeclarationKind) -> Option<Self> {
        match kind {
            DeclarationKind::Func | DeclarationKind::StaticFunc => Some(Self::Methods),
            DeclarationKind::Var | DeclarationKind::ExportVar | DeclarationKind::StaticVar => {
                Some(Self::Properties)
            }
            DeclarationKind::Signal => Some(Self::Signals),
            DeclarationKind::ClassName
            | DeclarationKind::Class
            | DeclarationKind::Const
            | DeclarationKind::Enum => None,
        }
    }

    /// The word the baseline key and the message use.
    const fn name(self) -> &'static str {
        match self {
            Self::Methods => "methods",
            Self::Properties => "properties",
            Self::Signals => "signals",
        }
    }
}

impl Rule for PublicInterface {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let scripts = project.scripts.iter();
        for (file, script) in scripts.filter(|(file, _)| !project.is_test(file)) {
            let overrides = project.overrides.get(file);
            out.extend(self.script_violations(file, counts(&script.declarations, overrides)));
        }
    }
}

impl PublicInterface {
    /// The max that applies to the members of `count`.
    const fn max(&self, count: Count) -> usize {
        match count {
            Count::Methods => self.methods,
            Count::Properties => self.properties,
            Count::Signals => self.signals,
        }
    }

    /// The violations of the script `file`, whose classes declare `counts`.
    fn script_violations<'p>(
        &'p self,
        file: &'p str,
        counts: BTreeMap<(Option<&'p str>, Count), Found>,
    ) -> impl Iterator<Item = Violation> + 'p {
        let over = counts
            .into_iter()
            .filter(|((_, count), found)| found.counted > self.max(*count));
        over.map(move |((class, count), found)| self.violation(file, class, count, found))
    }

    /// The file-level violation of `file` for the public members of `count`
    /// that `found` holds for `class`, the inner class path or `None` for the
    /// file's class.
    fn violation(&self, file: &str, class: Option<&str>, count: Count, found: Found) -> Violation {
        let (owner, key) = class_owner_key(class, count.name());
        Violation {
            rule: Self::META.id.into(),
            path: file.to_string(),
            message: format!(
                "{owner} declares {} public {}{}, more than the max of {}",
                found.counted,
                count.name(),
                left_out(found.overrides),
                self.max(count)
            ),
            key: vec![(file.to_string(), key)],
            value: Some(found.counted),
            ..Violation::default()
        }
    }
}

/// The part of the message that gives the overrides, empty when there are none.
fn left_out(overrides: usize) -> String {
    match overrides {
        0 => String::new(),
        1 => " (1 override not counted)".to_string(),
        _ => format!(" ({overrides} overrides not counted)"),
    }
}

/// The public members of one kind that one class declares.
#[derive(Debug, Default, Clone, Copy)]
struct Found {
    /// Those that count against the max.
    counted: usize,
    /// The methods that override one of a project base class.
    overrides: usize,
}

/// How many public members of each kind each class of a script declares,
/// by inner class path (`None` for the file's class) and kind. `overrides`
/// holds the indexes of the declarations that are overrides.
fn counts<'p>(
    declarations: &'p [Declaration],
    overrides: Option<&BTreeSet<usize>>,
) -> BTreeMap<(Option<&'p str>, Count), Found> {
    let mut counts: BTreeMap<_, Found> = BTreeMap::new();
    let public = declarations
        .iter()
        .enumerate()
        .filter(|(_, declaration)| declaration.public);
    for (index, declaration) in public {
        let Some(count) = Count::of(declaration.kind) else {
            continue;
        };
        let found = counts
            .entry((declaration.class.as_deref(), count))
            .or_default();
        if overrides.is_some_and(|overrides| overrides.contains(&index)) {
            found.overrides += 1;
        } else {
            found.counted += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

    /// The message and value of each `public-interface` violation of `files`,
    /// with `max-methods` at 1 and the other maxes at 0.
    fn messages(files: &[(&str, &str)]) -> Vec<String> {
        let config = "[rules]\npublic-interface = { level = \"warn\", max-methods = 1, max-properties = 0, max-signals = 0 }\n";
        let checked = crate::in_memory::check(GodotVersion::V4_7, files, config);
        let violations = checked.expect("valid config").violations;
        violations
            .iter()
            .filter(|v| v.rule == PublicInterface::META.id)
            .map(|v| format!("{} {:?} {}", v.path, v.value, v.message))
            .collect()
    }

    const BASE: &str =
        "@abstract class_name Base\nextends Node\n@abstract func a()\nstatic func b():\n\tpass\n";

    #[test]
    fn an_override_of_a_project_method_does_not_count() {
        let base = "Some(2) the script declares 2 public methods, more than the max of 1";
        let child =
            "extends Base\nfunc a():\n\tpass\nstatic func b():\n\tpass\nfunc c():\n\tpass\n";
        assert_eq!(
            messages(&[("base.gd", BASE), ("child.gd", child)]),
            [format!("base.gd {base}")]
        );
    }

    #[test]
    fn the_message_gives_the_overrides_when_the_rest_is_over_the_max() {
        let child = "extends Base\nfunc a():\n\tpass\nfunc c():\n\tpass\nfunc d():\n\tpass\n";
        let found = messages(&[("base.gd", BASE), ("child.gd", child)]);
        assert_eq!(
            found[1],
            "child.gd Some(2) the script declares 2 public methods (1 override not counted), more than the max of 1"
        );
        let child = format!("{child}static func b():\n\tpass\n");
        let found = messages(&[("base.gd", BASE), ("child.gd", &child)]);
        assert_eq!(
            found[1],
            "child.gd Some(2) the script declares 2 public methods (2 overrides not counted), more than the max of 1"
        );
    }

    #[test]
    fn a_base_two_levels_up_or_under_addons_counts() {
        let middle = "class_name Middle\nextends Base\n";
        let child = "extends Middle\nfunc a():\n\tpass\nfunc c():\n\tpass\n";
        let found = messages(&[
            ("addons/lib/base.gd", BASE),
            ("child.gd", child),
            ("middle.gd", middle),
        ]);
        assert!(
            !found.iter().any(|v| v.starts_with("child.gd")),
            "{found:?}"
        );
    }

    #[test]
    fn an_inner_class_leaves_out_overrides_of_a_script_or_a_sibling() {
        let source = "extends Node\nclass Of extends Base:\n\tfunc a():\n\t\tpass\n\tfunc c():\n\t\tpass\nclass Sibling extends Of:\n\tfunc a():\n\t\tpass\n\tfunc c():\n\t\tpass\n\tfunc d():\n\t\tpass\n\tfunc e():\n\t\tpass\n";
        let found = messages(&[("a.gd", source), ("addons/base.gd", BASE)]);
        assert_eq!(
            found,
            [
                "a.gd Some(2) class `Sibling` declares 2 public methods (2 overrides not counted), more than the max of 1"
            ]
        );
    }

    #[test]
    fn an_engine_or_unresolved_parent_hides_no_method() {
        let methods = "func a():\n\tpass\nfunc queue_free():\n\tpass\n";
        let message = "Some(2) the script declares 2 public methods, more than the max of 1";
        let engine = format!("extends Node\n{methods}");
        let missing = format!("extends Missing\n{methods}");
        assert_eq!(
            messages(&[("engine.gd", &engine), ("missing.gd", &missing)]),
            [
                format!("engine.gd {message}"),
                format!("missing.gd {message}")
            ]
        );
    }

    #[test]
    fn a_looping_chain_ends_and_a_class_is_never_its_own_base() {
        let methods = "func a():\n\tpass\nfunc b():\n\tpass\n";
        let message = "Some(2) the script declares 2 public methods, more than the max of 1";
        let itself = format!("class_name Itself\nextends Itself\n{methods}");
        let left = format!("class_name Left\nextends Right\n{methods}");
        let right = "class_name Right\nextends Left\n";
        // Its chain loops without coming back to it.
        let into = "extends Left\nfunc a():\n\tpass\nfunc c():\n\tpass\n";
        assert_eq!(
            messages(&[
                ("into.gd", into),
                ("itself.gd", &itself),
                ("left.gd", &left),
                ("right.gd", right),
            ]),
            [format!("itself.gd {message}"), format!("left.gd {message}")]
        );
    }

    #[test]
    fn a_method_counts_when_the_base_declares_the_name_as_another_kind() {
        let base = "class_name Base\nextends Node\nvar _a\nconst c = 1\n";
        let child = "extends Base\nfunc c():\n\tpass\nfunc d():\n\tpass\n";
        assert_eq!(
            messages(&[("base.gd", base), ("child.gd", child)]),
            ["child.gd Some(2) the script declares 2 public methods, more than the max of 1"]
        );
    }

    #[test]
    fn each_class_counts_its_own_public_members_and_keys_by_inner_class() {
        let source = "extends Node\nsignal a\nsignal b\nfunc _ready():\n\tpass\nclass Hud:\n\tsignal c\n\tsignal d\n\tclass Deep:\n\t\tsignal e\n\t\tsignal f\n\t\tsignal _g\n";
        let config = "[rules]\npublic-interface = { level = \"warn\", max-signals = 1 }\n";
        let checked = crate::in_memory::check(GodotVersion::V4_7, &[("a.gd", source)], config);
        let violations = checked.expect("valid config").violations;
        let found: Vec<_> = violations
            .iter()
            .filter(|v| v.rule == PublicInterface::META.id)
            .map(|v| format!("{:?} {} {:?} {}", v.line(), v.key[0].1, v.value, v.message))
            .collect();
        assert_eq!(
            found,
            [
                "None Hud.Deep.signals Some(2) class `Hud.Deep` declares 2 public signals, more than the max of 1",
                "None Hud.signals Some(2) class `Hud` declares 2 public signals, more than the max of 1",
                "None signals Some(2) the script declares 2 public signals, more than the max of 1",
            ]
        );
    }
}
