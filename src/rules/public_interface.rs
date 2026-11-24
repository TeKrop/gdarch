use std::collections::BTreeMap;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Setting, Source, Strength, declare_rule,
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
    /// `const`, `enum`, inner classes, inherited members and engine virtual
    /// methods such as `_ready` don't count. The violation reports the
    /// measured count.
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
        family: Family::Coupling,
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
                     [`class_name`](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#registering-named-classes) \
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
                title: "pylint, too-many-public-methods (R0904)",
                url: "https://pylint.readthedocs.io/en/stable/user_guide/messages/refactor/too-many-public-methods.html",
                quote: "Used when class has too many public methods, try to reduce this to get a simpler (and so easier to use) class.",
                strength: Strength::Loose,
                note: Some("A Python linter. Its `max-public-methods` defaults to 20."),
            },
            Source {
                title: "gdtoolkit, Linter",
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
        for (file, declarations) in &project.declarations {
            out.extend(self.script_violations(file, declarations));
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
        over.map(move |((class, count), found)| {
            self.violation(file, declarations, class, count, found)
        })
    }

    /// The violation of `file` for `found` public members of `count` in
    /// `class`, the inner class path or `None` for the file's class. An inner
    /// class's violation sits on its `class` line. The file's own is file-level.
    fn violation(
        &self,
        file: &str,
        declarations: &[Declaration],
        class: Option<&str>,
        count: Count,
        found: usize,
    ) -> Violation {
        let (owner, key) = match class {
            Some(class) => (
                format!("class `{class}`"),
                format!("{class}.{}", count.name()),
            ),
            None => ("the script".to_string(), count.name().to_string()),
        };
        Violation {
            rule: Self::META.id,
            path: file.to_string(),
            line: class.and_then(|class| class_line(declarations, class)),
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
    let public = declarations
        .iter()
        .filter(|d| d.public && !crate::engine::is_virtual_method(&d.name));
    for declaration in public {
        if let Some(count) = Count::of(declaration.kind) {
            *counts
                .entry((declaration.class.as_deref(), count))
                .or_default() += 1;
        }
    }
    counts
}

/// The line of the `class` declaration of the inner class at `path`, as in `Outer.Inner`.
fn class_line(declarations: &[Declaration], path: &str) -> Option<usize> {
    let (outer, name) = path
        .rsplit_once('.')
        .map_or((None, path), |(outer, name)| (Some(outer), name));
    let class = declarations.iter().find(|d| {
        d.kind == DeclarationKind::Class && d.name == name && d.class.as_deref() == outer
    });
    class.map(|class| class.line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_class_counts_its_own_public_members_and_keys_by_inner_class() {
        let source = "extends Node\nsignal a\nsignal b\nfunc _ready():\n\tpass\nclass Hud:\n\tsignal c\n\tsignal d\n\tclass Deep:\n\t\tsignal e\n\t\tsignal f\n\t\tsignal _g\n";
        let facts = crate::script::extract("a.gd", source.as_bytes());
        let project = Project {
            declarations: [("a.gd".to_string(), facts.declarations)].into(),
            ..Project::default()
        };
        let rule: PublicInterface = toml::from_str("max-signals = 1").unwrap();
        let mut found = Vec::new();
        rule.check(&project, &mut found);
        let found: Vec<_> = found
            .iter()
            .map(|v| format!("{:?} {} {:?} {}", v.line, v.key[0].1, v.value, v.message))
            .collect();
        assert_eq!(
            found,
            [
                "None signals Some(2) the script declares 2 public signals, more than the max of 1",
                "Some(6) Hud.signals Some(2) class `Hud` declares 2 public signals, more than the max of 1",
                "Some(9) Hud.Deep.signals Some(2) class `Hud.Deep` declares 2 public signals, more than the max of 1",
            ]
        );
    }
}
