use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    class_owner_key, declare_rule,
};
use crate::model::{ClassDepth, Level, Project, Violation};

/// The default for `max`.
const fn default_max() -> usize {
    3
}

declare_rule! {
    /// Flags a class more than `max` project classes deep in its `extends`
    /// chain. A deep chain spreads one object's behavior over many files,
    /// and a change near the top reaches every class below it.
    ///
    /// The class counts itself and each project class it inherits, so a
    /// script that extends `Node` is 1 deep. Engine classes don't count,
    /// and neither do classes under `addons/`, whose chain the project
    /// can't shorten.
    /// Each inner class counts on its own. Only the class over `max` is
    /// flagged, not the classes it inherits. The violation is file-level
    /// and reports the measured depth.
    ///
    /// ```gdscript
    /// # flagged, Boss is 4 project classes deep
    /// class Actor:
    ///     var speed := 120.0
    ///
    /// class Mob extends Actor:
    ///     var health := 3
    ///
    /// class Enemy extends Mob:
    ///     var damage := 1
    ///
    /// class Boss extends Enemy:
    ///     var phase := 1
    /// ```
    ///
    /// ```gdscript
    /// # passes, Enemy is 3 project classes deep
    /// class Actor:
    ///     var speed := 120.0
    ///
    /// class Mob extends Actor:
    ///     var health := 3
    ///
    /// class Enemy extends Mob:
    ///     var damage := 1
    /// ```
    pub(crate) struct ScriptInheritanceDepth {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "script-inheritance-depth",
        summary: "A class more than `max` classes deep in its `extends` chain",
        help: "Move what the deepest class adds into a child node of its own",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "max",
            default: "3",
            doc: "The most project classes deep a class may be, itself included.",
            fields: &[],
        }],
        baseline: "A threshold entry with key `depth`, prefixed with the inner class \
                   and a `.` for an inner class, as in `Boss.depth`. It stores the \
                   measured depth, and the class passes while its depth stays at or below it.",
        why: "GDScript puts no limit on how long an `extends` chain gets. Each class \
              in it adds members that the classes below inherit and may override, so \
              reading one class means reading every file above it. Chidamber and \
              Kemerer's depth of inheritance measures how many ancestors can affect a \
              class, and the Gang of Four's advice is to favor composition over \
              inheritance. Godot builds behavior that way: a scene adds a child node \
              for each job. The .NET rule CA1501 flags a type five or more levels deep. Engine \
              classes such as `CharacterBody2D` are part of every chain, so gdarch \
              counts project classes only, and its default of 3 is its own choice.",
        diagram: None,
        examples: &[],
        fix: Fix {
            prose: "Move what the deepest class adds into a node of its own, and add \
                     that node as a child of the scene that needs it. The child reaches \
                     its owner through an \
                     [exported property](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html). \
                     Keep [inheritance](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#inheritance) \
                     for what every subclass shares.\n\n\
                     Below, `Boss` extends `Enemy`, which extends `Mob` and then \
                     `Actor`, so `Boss` is 4 deep. After the fix, `BossPhases` is a \
                     node that changes the `Enemy` it exports, and no class is more \
                     than 3 deep.",
            before: &[
                FixtureFile {
                    path: "enemy.gd",
                    text: include_str!("../../tests/fixtures/script-inheritance-depth-fix/before/enemy.gd"),
                },
                FixtureFile {
                    path: "boss.gd",
                    text: include_str!("../../tests/fixtures/script-inheritance-depth-fix/before/boss.gd"),
                },
            ],
            after: &[FixtureFile {
                path: "boss_phases.gd",
                text: include_str!("../../tests/fixtures/script-inheritance-depth-fix/after/boss_phases.gd"),
            }],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Shyam Chidamber and Chris F. Kemerer",
                title: "Towards a Metrics Suite for Object Oriented Design",
                url: "https://archive.org/stream/towardsmetricssu00chid/towardsmetricssu00chid_djvu.txt",
                quote: "DIT is a measure of how many ancestor classes can potentially affect this class.",
                strength: Strength::Verified,
                note: Some("The 1991 MIT working paper before the 1994 IEEE paper. It defines \
                            the depth and gives no number. Its depth counts ancestors, so it is \
                            one less than gdarch's."),
            },
            Source {
                publisher: "Bill Venners",
                title: "Design Principles from Design Patterns: A Conversation with Erich Gamma",
                url: "https://www.artima.com/articles/design-principles-from-design-patterns",
                quote: "Favor object composition over class inheritance.",
                strength: Strength::Loose,
                note: Some("The Gang of Four principle, as Gamma discusses it ten years on. No number."),
            },
            Source {
                publisher: "GDQuest",
                title: "Composition",
                url: "https://www.gdquest.com/library/glossary/composition/",
                quote: "Godot is built on composition and promotes it.",
                strength: Strength::Loose,
                note: Some("Backs composition, not a depth. No number."),
            },
            Source {
                publisher: "Microsoft",
                title: "CA1501: Avoid excessive inheritance",
                url: "https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1501",
                quote: "Deeply nested type hierarchies can be difficult to follow, understand, and maintain.",
                strength: Strength::Loose,
                note: Some("A .NET rule. It flags a type five or more levels deep."),
            },
        ],
    }
}

impl Rule for ScriptInheritanceDepth {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        for (file, script) in &project.scripts {
            let over = script.depths.iter().filter(|class| class.depth > self.max);
            out.extend(over.map(|class| self.violation(file, class)));
        }
    }
}

impl ScriptInheritanceDepth {
    /// The file-level violation of the script `file` for `class`.
    fn violation(&self, file: &str, class: &ClassDepth) -> Violation {
        let (owner, key) = class_owner_key(class.class.as_deref(), "depth");
        Violation {
            rule: Self::META.id.into(),
            path: file.to_string(),
            message: format!(
                "{owner} is {} project classes deep, more than the max of {}",
                class.depth, self.max
            ),
            key: vec![(file.to_string(), key)],
            value: Some(class.depth),
            ..Violation::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::engine::GodotVersion;

    #[test]
    fn a_class_counts_itself_and_its_project_parents_but_no_addon_class() {
        let enemy = "class_name Enemy\nextends Mob\n";
        let mob = "class_name Mob\nextends Node2D\n";
        let boss = "extends Enemy\nclass Phase:\n\tpass\nclass Final extends Phase:\n\tclass Last extends Phase:\n\t\tpass\n";
        let facts = [
            crate::script::extract("addons/mobs/mob.gd", mob.as_bytes()),
            crate::script::extract("enemy.gd", enemy.as_bytes()),
            crate::script::extract("boss.gd", boss.as_bytes()),
        ];
        let files = ["addons/mobs/mob.gd", "boss.gd", "enemy.gd"]
            .map(String::from)
            .to_vec();
        let existing = crate::model::OnDisk::with_existing(files.iter().cloned());
        let settings = crate::model::ProjectSettings::default();
        let none = std::collections::BTreeSet::new();
        let project = crate::graph::build(
            files,
            &existing,
            crate::model::Facts {
                scripts: facts.into(),
                ..crate::model::Facts::default()
            },
            &settings,
            &none,
            GodotVersion::default(),
            std::collections::BTreeSet::default(),
        );
        let depths: Vec<_> = project.scripts["boss.gd"]
            .depths
            .iter()
            .map(|class| (class.class.as_deref(), class.depth))
            .collect();
        assert_eq!(
            depths,
            [
                (None, 2),
                (Some("Phase"), 1),
                (Some("Final"), 2),
                (Some("Final.Last"), 2),
            ]
        );
    }

    #[test]
    fn a_chain_that_loops_counts_each_class_once() {
        let facts = [
            crate::script::extract("a.gd", b"class_name A\nextends B\n"),
            crate::script::extract("b.gd", b"class_name B\nextends A\n"),
        ];
        let files = vec!["a.gd".to_string(), "b.gd".to_string()];
        let existing = crate::model::OnDisk::with_existing(files.iter().cloned());
        let settings = crate::model::ProjectSettings::default();
        let none = std::collections::BTreeSet::new();
        let project = crate::graph::build(
            files,
            &existing,
            crate::model::Facts {
                scripts: facts.into(),
                ..crate::model::Facts::default()
            },
            &settings,
            &none,
            GodotVersion::default(),
            std::collections::BTreeSet::default(),
        );
        assert_eq!(project.scripts["a.gd"].depths[0].depth, 2);
    }
}
