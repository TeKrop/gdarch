use std::collections::BTreeSet;

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, distinct_others, fan_violation,
};
use crate::model::{Level, Project, Violation};

/// The fixture's three users with `max = 2`. A link's id starts with its
/// mechanism group, which `docs/src/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: hud.gd, menu.gd and level.gd all preload score.gd, which has 3 users and is flagged. hud.gd and level.gd preload lives.gd, which has 2 users and passes.
    hud["hud.gd"]:::script
    menu["menu.gd"]:::script
    level["level.gd"]:::script
    subgraph flagged["Flagged, 3 users"]
        score["score.gd"]:::script
    end
    subgraph clean["Passes, 2 users"]
        lives["lives.gd"]:::script
    end
    hud compile1@-->|preload| score
    menu compile2@-->|preload| score
    level compile3@-->|preload| score
    hud compile4@-->|preload| lives
    level compile5@-->|preload| lives
"#;

/// The default for `max`.
const fn default_max() -> usize {
    8
}

declare_rule! {
    /// Flags a project file that more than `max` distinct project files
    /// depend on. Every change to such a file can break all of them, so it
    /// is hard to change.
    ///
    /// Each user counts once, however many times it uses the file, and a
    /// file using itself doesn't count. A file that the top-level `test-files`
    /// lists is no user either, since a test of a file is no reason to split
    /// it. The rule never flags a file under
    /// `addons/`. It never flags an event bus, an autoload whose script
    /// declares only signals, since every node that talks through it uses it by
    /// design. The violation reports the measured count.
    ///
    /// For example, with `max = 2`, a file that three files use is flagged,
    /// and a file that two files use passes.
    pub(crate) struct FanIn {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "fan-in",
        summary: "A file that more than `max` files depend on",
        help: "Split the file so each part serves fewer files, or raise `max`",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "max",
            default: "8",
            doc: "The most distinct project files that may depend on a file.",
            fields: &[],
        }],
        baseline: "A threshold entry with key `fan-in` that stores the measured \
                   count. The file passes while its count stays at or below the stored one.",
        why: "Godot puts no limit on how many files use one script or scene. \
              Martin counts a package's afferent couplings, the classes outside it \
              that depend on it, and calls a heavily used package responsible. \
              Such a package is hard to change, since every change reaches its users. He also calls \
              that fine for code that rarely changes, so a high count isn't always \
              a fault. The source backs the measure only loosely and gives no \
              number, so the default of 8 is gdarch's, and the rule sits in \
              `strict` at `warn`.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "First decide whether the file is a utility that rarely changes, such as \
                     a constants file. Many users are then fine, as the Why section explains, so \
                     keep the warning or raise `max`. Otherwise split the file so each part \
                     serves fewer files.\n\n\
                     Below, with `max = 2`, `hud.gd`, `menu.gd` and `level.gd` all preload \
                     `game_state.gd`, which holds the score and the high score in \
                     [static variables](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_basics.html#static-variables). \
                     After the fix, `score.gd` and `high_score.gd` hold one each. `hud.gd` \
                     preloads only `score.gd`, `menu.gd` only `high_score.gd`, and `level.gd` \
                     both, so each file has two users.",
            before: &[
                FixtureFile {
                    path: "game_state.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/before/game_state.gd"),
                },
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/before/hud.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "score.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/after/score.gd"),
                },
                FixtureFile {
                    path: "high_score.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/after/high_score.gd"),
                },
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/after/hud.gd"),
                },
                FixtureFile {
                    path: "level.gd",
                    text: include_str!("../../tests/fixtures/fan-in-fix/after/level.gd"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Robert C. Martin",
                title: "OO Design Quality Metrics: An Analysis of Dependencies",
                url: "https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf",
                quote: "Ca : Afferent Couplings : The number of classes outside this category \
                        that depend upon classes within this category.",
                strength: Strength::Loose,
                note: Some("About C++ class categories, not Godot. No number."),
            },
            Source {
                publisher: "Robert C. Martin",
                title: "OO Design Quality Metrics: An Analysis of Dependencies",
                url: "https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf",
                quote: "Responsible classes tend to be stable because any change has a large impact.",
                strength: Strength::Loose,
                note: Some("Martin calls high fan-in fine for stable code."),
            },
        ],
    }
}

impl Rule for FanIn {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let by_users = project
            .dependencies
            .iter()
            .filter(|d| !project.is_test(&d.from));
        let users = distinct_others(by_users, |d| (&d.to, &d.from));
        let buses: BTreeSet<&str> = project.event_buses.values().map(String::as_str).collect();
        let counted = users.iter().filter(|(path, _)| !buses.contains(*path));
        let over = counted.filter(|(_, users)| users.len() > self.max);
        out.extend(over.map(|(path, users)| {
            let message = format!(
                "{} project files depend on it, more than the max of {}",
                users.len(),
                self.max
            );
            fan_violation(Self::META.id, path, users, message)
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;
    use crate::in_memory::check;

    #[test]
    fn a_test_file_is_no_user() {
        let uses = "const Score = preload(\"res://score.gd\")\nconst Wait = preload(\"res://tests/wait.gd\")\n";
        let files = [
            ("score.gd", ""),
            ("hud.gd", "const Score = preload(\"res://score.gd\")\n"),
            ("menu.gd", "const Score = preload(\"res://score.gd\")\n"),
            ("tests/a.gd", uses),
            ("tests/b.gd", uses),
            ("tests/wait.gd", ""),
        ];
        let config = "test-files = [\"tests\"]\n[rules]\nfan-in = { level = \"warn\", max = 1 }\n";
        let checked = check(GodotVersion::V4_7, &files, config).expect("valid config");
        let found = checked
            .violations
            .iter()
            .filter(|v| v.rule == FanIn::META.id);
        let counts: Vec<_> = found.map(|v| (v.path.as_str(), v.value)).collect();
        assert_eq!(counts, [("score.gd", Some(2))]);
    }
}
