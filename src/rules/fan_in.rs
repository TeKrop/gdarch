use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Setting, Source, Strength, declare_rule,
    distinct_others, fan_violation,
};
use crate::model::{Level, Project, Violation};

/// The fixture's three users with `max = 2`. A link's id starts with its
/// mechanism group, which `docs/gdarch.css` colors.
const DIAGRAM: &str = r#"flowchart LR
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
    /// file using itself doesn't count. A file under `addons/` is never
    /// flagged. The violation reports the measured count.
    ///
    /// In the fixture further down, with `max = 2`, `score.gd` is used by `hud.gd`,
    /// `menu.gd` and `level.gd`, three files, so it is flagged. `lives.gd`
    /// is used by `hud.gd` and `level.gd` only, so it passes.
    pub(crate) struct FanIn {
        #[serde(default = "default_max")]
        max: usize,
    }
    meta: Meta {
        id: "fan-in",
        family: Family::Coupling,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[Setting {
            name: "max",
            default: "8",
            doc: "The most distinct project files that may depend on a file.",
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
        fixture: &[
            FixtureFile {
                path: "gdarch.toml",
                text: include_str!("../../tests/fixtures/fan-in/gdarch.toml"),
            },
            FixtureFile {
                path: "hud.gd",
                text: include_str!("../../tests/fixtures/fan-in/hud.gd"),
            },
            FixtureFile {
                path: "menu.gd",
                text: include_str!("../../tests/fixtures/fan-in/menu.gd"),
            },
            FixtureFile {
                path: "level.gd",
                text: include_str!("../../tests/fixtures/fan-in/level.gd"),
            },
        ],
        fix: Fix {
            prose: "First decide whether the file is a utility that rarely changes, such as \
                     a constants file. Many users are then fine, as the Why section explains, so \
                     keep the warning or raise `max`. Otherwise split the file so each part \
                     serves fewer files.\n\n\
                     Below, with `max = 2`, `hud.gd`, `menu.gd` and `level.gd` all preload \
                     `game_state.gd`, which holds the score and the high score in \
                     [static variables](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_basics.html#static-variables). \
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
                title: "Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies",
                url: "https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf",
                quote: "Ca : Afferent Couplings : The number of classes outside this category \
                        that depend upon classes within this category.",
                strength: Strength::Loose,
                note: Some("About C++ class categories, not Godot. No number."),
            },
            Source {
                title: "Robert C. Martin, OO Design Quality Metrics: An Analysis of Dependencies",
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
        let users = distinct_others(project.dependencies.iter(), |d| (&d.to, &d.from));
        let over = users.iter().filter(|(_, users)| users.len() > self.max);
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
