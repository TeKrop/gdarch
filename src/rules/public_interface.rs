use std::collections::BTreeMap;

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
    /// Engine virtual methods such as `_ready` start with `_`, so they never
    /// count, and Godot reports an error by default when a script method
    /// overrides any other engine method. The violation is file-level and reports the measured count.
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
        help: "Split the class by what its callers use, or make members private",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[
            Setting {
                name: "max-methods",
                default: "20",
                doc: "The most public `func` and `static func` a class may declare.",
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
                note: Some("A Python linter. Its `max-public-methods` defaults to 20."),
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
            out.extend(self.script_violations(file, &script.declarations));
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

    /// The violations of the script `file`, which declares `declarations`.
    fn script_violations<'p>(
        &'p self,
        file: &'p str,
        declarations: &'p [Declaration],
    ) -> impl Iterator<Item = Violation> + 'p {
        let counts = counts(declarations).into_iter();
        let over = counts.filter(|&((_, count), found)| found > self.max(count));
        over.map(move |((class, count), found)| self.violation(file, class, count, found))
    }

    /// The file-level violation of `file` for `found` public members of
    /// `count` in `class`, the inner class path or `None` for the file's class.
    fn violation(&self, file: &str, class: Option<&str>, count: Count, found: usize) -> Violation {
        let (owner, key) = class_owner_key(class, count.name());
        Violation {
            rule: Self::META.id.into(),
            path: file.to_string(),
            message: format!(
                "{owner} declares {found} public {}, more than the max of {}",
                count.name(),
                self.max(count)
            ),
            key: vec![(file.to_string(), key)],
            value: Some(found),
            ..Violation::default()
        }
    }
}

/// How many public members of each kind each class of a script declares,
/// by inner class path (`None` for the file's class) and kind.
fn counts(declarations: &[Declaration]) -> BTreeMap<(Option<&str>, Count), usize> {
    let mut counts = BTreeMap::new();
    let public = declarations.iter().filter(|declaration| declaration.public);
    for declaration in public {
        if let Some(count) = Count::of(declaration.kind) {
            *counts
                .entry((declaration.class.as_deref(), count))
                .or_default() += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;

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
