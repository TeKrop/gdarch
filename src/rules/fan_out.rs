use ignore::gitignore::{Gitignore, GitignoreBuilder};
use serde::{Deserialize, Deserializer};

use super::{
    Builtin, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source, Strength,
    declare_rule, distinct_others, fan_violation,
};
use crate::config::res_path_error;
use crate::model::{Level, Project, Violation};

/// The fixture's two files with `max = 2`. A link's id starts with its
/// mechanism group, which `docs/src/gdarch.css` colors. The dashed link goes to
/// the exempt target.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: hud.gd preloads score.gd, clock.gd and lives.gd, 3 targets, and is flagged. menu.gd preloads score.gd and clock.gd, and the exempt log.gd, which counts 2 targets and passes.
    subgraph flagged["Flagged, 3 targets"]
        hud["hud.gd"]:::script
    end
    subgraph clean["Passes, 2 targets counted"]
        menu["menu.gd"]:::script
    end
    score["score.gd"]:::script
    clock["clock.gd"]:::script
    lives["lives.gd"]:::script
    log["log.gd (exempt)"]:::script
    hud compile1@-->|preload| score
    hud compile2@-->|preload| clock
    hud compile3@-->|preload| lives
    menu compile4@-->|preload| score
    menu compile5@-->|preload| clock
    menu compile6@-.->|preload| log
"#;

/// The default for `max`.
const fn default_max() -> usize {
    10
}

declare_rule! {
    /// Flags a project file that depends on more than `max` distinct project
    /// files. A file that uses many others changes whenever any of them
    /// changes. Split it, or move what it coordinates behind fewer files.
    ///
    /// Each target counts once, however many times the file uses it, and a
    /// file using itself doesn't count. Targets matching an `exempt` glob
    /// don't count either, which suits a logger or a constants file that
    /// every file may use. The rule never flags a script that the top-level
    /// `wiring-scripts` lists, since a composition root uses every adapter it
    /// creates. The violation reports the measured count.
    ///
    /// For example, with `max = 2`, a file that uses `score.gd`, `clock.gd`
    /// and `lives.gd` is flagged. With `exempt = ["log.gd"]`, a file that uses
    /// `score.gd`, `clock.gd` and `log.gd` counts two and passes.
    pub(crate) struct FanOut {
        #[serde(default = "default_max")]
        max: usize,
        #[serde(default = "Gitignore::empty", deserialize_with = "exempt_matcher")]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        exempt: Gitignore,
    }
    meta: Meta {
        id: "fan-out",
        summary: "A file that depends on more than `max` files",
        help: "Split the file so each part uses fewer files",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[
            Setting {
                name: "max",
                default: "10",
                doc: "The most distinct project files a file may depend on.",
                fields: &[],
            },
            Setting {
                name: "exempt",
                default: "[]",
                doc: "Project-relative globs of targets that don't count, in the gitignore \
                      syntax of the top-level `exclude`. A directory stands for every \
                      file below it, and a glob with no `/` matches at any depth.",
                fields: &[],
            },
        ],
        baseline: "A threshold entry with key `fan-out` that stores the measured \
                   count. The file passes while its count stays at or below the stored one.",
        why: "Godot puts no limit on how many scripts, scenes and resources a file \
              uses, but its scene organization guide asks for scenes with no \
              dependencies, and for injecting the ones a scene can't avoid. Martin counts a package's efferent couplings, the classes it \
              depends on outside itself, and calls a package with many of them \
              unstable, because any change around it forces a change in it. He gives no \
              number, so the default of 10 is gdarch's, and the rule sits in \
              `strict` at `warn`.",
        diagram: Some(DIAGRAM),
        examples: &[],
        fix: Fix {
            prose: "Split the file so each part uses fewer files. In a scene, give each \
                     part its own node and script, as the \
                     [scene organization guide](https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html) \
                     suggests. Passing dependencies in through \
                     [exported node references](https://docs.godotengine.org/en/4.7/tutorials/scripting/gdscript/gdscript_exports.html#nodes) \
                     also takes them off the file, but the scene that wires the nodes then \
                     depends on each node's script.\n\n\
                     Below, with `max = 2`, `hud.gd` uses three files. After the fix, \
                     `stats_label.gd` uses `score.gd` and `lives.gd`, `clock_label.gd` uses \
                     `clock.gd`, and `hud.tscn` puts each script on its own `Label`.",
            before: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/fan-out-fix/before/hud.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "stats_label.gd",
                    text: include_str!("../../tests/fixtures/fan-out-fix/after/stats_label.gd"),
                },
                FixtureFile {
                    path: "clock_label.gd",
                    text: include_str!("../../tests/fixtures/fan-out-fix/after/clock_label.gd"),
                },
                FixtureFile {
                    path: "hud.tscn",
                    text: include_str!("../../tests/fixtures/fan-out-fix/after/hud.tscn"),
                },
            ],
        },
        since: "0.1.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.7/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies.",
                strength: Strength::Loose,
                note: Some("About scenes, not every file. No number."),
            },
            Source {
                publisher: "Robert C. Martin",
                title: "OO Design Quality Metrics: An Analysis of Dependencies",
                url: "https://web.archive.org/web/20020904021210/http://www.objectmentor.com/resources/articles/oodmetrc.pdf",
                quote: "Ce : Efferent Couplings : The number of classes inside this category \
                        that depend upon classes outside this categories.",
                strength: Strength::Loose,
                note: Some("About C++ class categories, not Godot. No number."),
            },
        ],
    }
}

/// The `exempt` globs as one matcher rooted at the project root.
fn exempt_matcher<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Gitignore, D::Error> {
    let globs = Vec::<String>::deserialize(deserializer)?;
    let mut builder = GitignoreBuilder::new("");
    for glob in &globs {
        if let Some(message) = res_path_error(glob) {
            return Err(serde::de::Error::custom(message));
        }
        builder
            .add_line(None, glob)
            .map_err(serde::de::Error::custom)?;
    }
    builder.build().map_err(serde::de::Error::custom)
}

impl FanOut {
    /// Whether the target `path` matches an `exempt` glob, so it doesn't count.
    fn is_exempt(&self, path: &str) -> bool {
        self.exempt
            .matched_path_or_any_parents(path, false)
            .is_ignore()
    }
}

impl Rule for FanOut {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let counted = project
            .dependencies
            .iter()
            .filter(|d| !self.is_exempt(&d.to))
            .filter(|d| !project.wiring_scripts.contains(&d.from));
        let targets = distinct_others(counted, |d| (&d.from, &d.to));
        let over = targets
            .iter()
            .filter(|(_, targets)| targets.len() > self.max);
        out.extend(over.map(|(path, targets)| {
            let message = format!(
                "depends on {} project files, more than the max of {}",
                targets.len(),
                self.max
            );
            fan_violation(Self::META.id, path, targets, message)
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exempt(globs: &str) -> Result<FanOut, toml::de::Error> {
        toml::from_str(&format!("exempt = {globs}"))
    }

    #[test]
    fn exempt_matches_a_file_or_everything_below_a_folder() {
        let rule = exempt(r#"["log.gd", "core"]"#).unwrap();
        assert!(rule.is_exempt("log.gd"));
        assert!(rule.is_exempt("core/deep/util.gd"));
        assert!(!rule.is_exempt("game/board.gd"));
        assert_eq!(rule.max, 10, "max keeps its default");
    }

    #[test]
    fn exempt_rejects_a_res_path() {
        let error = exempt(r#"["res://log.gd"]"#).err().unwrap();
        assert!(error.message().contains("is a res:// path"), "{error}");
    }
}
