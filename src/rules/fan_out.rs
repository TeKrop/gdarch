use super::{
    Builtin, Example, Exempt, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source,
    Strength, declare_rule, distinct_others, fan_violation,
};
use crate::model::{Level, Mechanism, Project, Violation};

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

const PAIR: &str = "[rules]\nfan-out = { level = \"warn\", max = 2 }\n";

const PAIR_DIAGRAM: &str = r#"flowchart LR
    accDescr: menu.tscn attaches its root script menu.gd and instances alert.tscn and shop.tscn, which counts 0 targets. menu.gd names the class of alert.gd and reaches alert.tscn by node path, one target, and does the same with shop.gd and shop.tscn, a second target. Nothing is flagged.
    menuscene["menu.tscn, 0 targets"]:::scene
    menu["menu.gd, 2 targets"]:::script
    subgraph alertpair["One target"]
        alertscene["alert.tscn"]:::scene
        alert["alert.gd"]:::script
    end
    subgraph shoppair["One target"]
        shopscene["shop.tscn"]:::scene
        shop["shop.gd"]:::script
    end
    menuscene wiring1@-.->|"attaches (not counted)"| menu
    menuscene wiring2@-.->|"instances (not counted)"| alertscene
    menuscene wiring3@-.->|"instances (not counted)"| shopscene
    menu compile1@-->|class-ref| alert
    menu runtime1@-->|node-path| alertscene
    menu compile2@-->|class-ref| shop
    menu runtime2@-->|node-path| shopscene
"#;

/// The default for `max`.
const fn default_max() -> usize {
    15
}

declare_rule! {
    /// Flags a project file that depends on more than `max` distinct project
    /// files. A file that uses many others changes whenever any of them
    /// changes. Split it, or move what it coordinates behind fewer files.
    ///
    /// Each target counts once, however many times the file uses it, and a
    /// file using itself doesn't count. A scene and the script on its root
    /// node are one target, and a scene doesn't count its own root script, or
    /// another scene with the same root script. An inherited scene that sets no
    /// script has its base scene's.
    ///
    /// Instancing a scene doesn't count, and neither does inheriting one. If
    /// the file also uses that scene another way, such as with a `preload`, the
    /// scene still counts.
    ///
    /// Targets matching an `exempt` glob don't count either, which suits a
    /// logger or a constants file that every file may use. A glob that matches
    /// only the scene or only its root script leaves the other one counted.
    ///
    /// The rule never flags a script that the top-level `wiring-scripts` lists,
    /// since a composition root uses every adapter it creates, or a file that
    /// `test-files` lists, since a test uses the files it checks and the
    /// helpers it needs. The violation reports the measured count.
    ///
    /// For example, with `max = 2`, a file that uses `score.gd`, `clock.gd`
    /// and `lives.gd` is flagged. With `exempt = ["log.gd"]`, a file that uses
    /// `score.gd`, `clock.gd` and `log.gd` counts two and passes.
    pub(crate) struct FanOut {
        #[serde(default = "default_max")]
        max: usize,
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        exempt: Exempt,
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
                default: "15",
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
              number, so the default of 15 is gdarch's, and the rule sits in \
              `strict` at `warn`. In seven Godot projects, 36 of the 832 scripts with a \
              counted dependency go over 15. Another 47 count 11 to 15, and most of \
              those do one job, such as a color field or a drawing tool.\n\n\
              An instance is a real dependency, and no source says that a metric should \
              ignore it. Leaving it out is gdarch's choice, because Godot's docs present \
              instancing as the way to structure a game. Counting a scene and its root \
              script as one target is gdarch's choice too: \
              `@onready var _alert: Alert = %Alert` uses one thing and depends on both \
              files.",
        diagram: Some(DIAGRAM),
        examples: &[Example {
            title: "A menu and its subscenes",
            prose: "`menu.tscn` instances `alert.tscn` and `shop.tscn`, and its root node \
                    runs `menu.gd`. None of the three counts for `menu.tscn`. `menu.gd` \
                    declares `@onready var _alert: Alert = %Alert`, and the same for \
                    `Shop`. Each line depends on a script and on the scene whose root runs \
                    it, which are one target, so `menu.gd` counts two and passes.",
            config: PAIR,
            diagram: PAIR_DIAGRAM,
        }],
        fix: Fix {
            prose: "Split the file so each part uses fewer files. In a scene, give each \
                     part its own node and script, as the \
                     [scene organization guide](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) \
                     suggests. Passing dependencies in through \
                     [exported node references](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) \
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
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies.",
                strength: Strength::Loose,
                note: Some("About scenes, not every file. No number."),
            },
            Source {
                publisher: "Godot",
                title: "Creating instances",
                url: "https://docs.godotengine.org/en/4.8/getting_started/step_by_step/instancing.html",
                quote: "using a design based on scene instantiation means you need little \
                        other architectural code.",
                strength: Strength::Loose,
                note: Some("Why instances don't count. The page names no metric."),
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

impl Rule for FanOut {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let counted = project
            .dependencies
            .iter()
            .filter(|d| d.mechanism != Mechanism::Instances)
            .filter(|d| !self.exempt.matches(&d.to))
            .filter(|d| !project.listed.wiring_scripts.contains(&d.from))
            .filter(|d| !project.is_test(&d.from))
            .filter(|d| target_of(project, &d.from) != target_of(project, &d.to));
        let targets = distinct_others(counted, |d| (&d.from, target_of(project, &d.to)));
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

/// The file that `path` counts as: for a scene whose root node runs a project
/// script, that script, else `path` itself.
fn target_of<'p>(project: &'p Project, path: &'p str) -> &'p str {
    project.root_scripts.get(path).map_or(path, String::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::GodotVersion;
    use crate::in_memory::check;

    /// A scene whose root runs no script.
    const PLAIN: &str = "[gd_scene format=3]\n[node name=\"Plain\" type=\"Node\"]\n";

    fn exempt(globs: &str) -> Result<FanOut, toml::de::Error> {
        toml::from_str(&format!("exempt = {globs}"))
    }

    #[test]
    fn exempt_matches_a_file_or_everything_below_a_folder() {
        let rule = exempt(r#"["log.gd", "core"]"#).unwrap();
        assert!(rule.exempt.matches("log.gd"));
        assert!(rule.exempt.matches("core/deep/util.gd"));
        assert!(!rule.exempt.matches("game/board.gd"));
        assert_eq!(rule.max, 15, "max keeps its default");
    }

    #[test]
    fn exempt_rejects_a_res_path() {
        let error = exempt(r#"["res://log.gd"]"#).err().unwrap();
        assert!(error.message().contains("is a res:// path"), "{error}");
    }

    /// Each file that `fan-out` flags in `files` with the settings
    /// `settings`, and its count.
    fn counts(files: &[(&str, &str)], settings: &str) -> Vec<(String, usize)> {
        flagged(files, settings)
            .into_iter()
            .map(|violation| (violation.path, violation.value.expect("a count")))
            .collect()
    }

    /// The `fan-out` violations of `files` with the settings `settings`.
    fn flagged(files: &[(&str, &str)], settings: &str) -> Vec<Violation> {
        let config = format!("[rules]\nfan-out = {{ level = \"warn\", {settings} }}\n");
        let checked = check(GodotVersion::V4_7, files, &config).expect("valid config");
        let violations = checked.violations.into_iter();
        violations.filter(|v| v.rule == FanOut::META.id).collect()
    }

    #[test]
    fn a_scene_that_only_instances_passes() {
        let menu = r#"[gd_scene format=3]
[ext_resource type="PackedScene" path="res://a.tscn" id="1"]
[ext_resource type="PackedScene" path="res://b.tscn" id="2"]
[node name="Menu" type="Node"]
[node name="A" parent="." instance=ExtResource("1")]
[node name="B" parent="." instance=ExtResource("2")]
"#;
        let level = r#"[gd_scene format=3]
[ext_resource type="PackedScene" path="res://a.tscn" id="1"]
[node name="Level" instance=ExtResource("1")]
"#;
        let files = [
            ("a.tscn", PLAIN),
            ("b.tscn", PLAIN),
            ("level.tscn", level),
            ("menu.tscn", menu),
        ];
        assert_eq!(counts(&files, "max = 0"), []);
    }

    #[test]
    fn a_scene_still_counts_attached_scripts_and_referenced_resources() {
        let hud = r#"[gd_scene format=3]
[ext_resource type="Script" path="res://a.gd" id="1"]
[ext_resource type="Script" path="res://b.gd" id="2"]
[ext_resource type="Theme" path="res://dark.tres" id="3"]
[ext_resource type="PackedScene" path="res://a.tscn" id="4"]
[node name="Hud" type="Control"]
theme = ExtResource("3")
[node name="A" type="Node" parent="."]
script = ExtResource("1")
[node name="B" type="Node" parent="."]
script = ExtResource("2")
[node name="C" parent="." instance=ExtResource("4")]
"#;
        let theme = "[gd_resource type=\"Theme\" format=3]\n[resource]\n";
        let files = [
            ("a.gd", ""),
            ("a.tscn", PLAIN),
            ("b.gd", ""),
            ("dark.tres", theme),
            ("hud.tscn", hud),
        ];
        assert_eq!(counts(&files, "max = 2"), [("hud.tscn".to_string(), 3)]);
    }

    /// A scene named `Alert` whose root runs `alert.gd`.
    const ALERT: &str = r#"[gd_scene format=3]
[ext_resource type="Script" path="res://alert.gd" id="1"]
[node name="Alert" type="Node"]
script = ExtResource("1")
"#;

    /// The script on the root node of `ALERT`.
    const ALERT_SCRIPT: &str = "class_name Alert\nextends Node\n";

    /// A script that uses the class `Alert` and the unique node `Alert`.
    const MENU_SCRIPT: &str = "extends Node\n@onready var _alert: Alert = %Alert\n";

    /// A scene that inherits `alert.tscn` and sets no script.
    const RED_ALERT: &str = r#"[gd_scene format=3]
[ext_resource type="PackedScene" path="res://alert.tscn" id="1"]
[node name="RedAlert" instance=ExtResource("1")]
"#;

    /// The text of a scene whose root runs `menu.gd`, with an instance of
    /// `subscene` as the unique node `Alert`.
    fn menu_scene(subscene: &str) -> String {
        format!(
            r#"[gd_scene format=3]
[ext_resource type="Script" path="res://menu.gd" id="1"]
[ext_resource type="PackedScene" path="res://{subscene}" id="2"]
[node name="Menu" type="Node"]
script = ExtResource("1")
[node name="Alert" parent="." instance=ExtResource("2")]
unique_name_in_owner = true
"#
        )
    }

    /// The `Alert` scene and its script, with `menu.gd` on the root of the scene
    /// text `menu`.
    fn alert_files(menu: &str) -> [(&str, &str); 4] {
        [
            ("alert.gd", ALERT_SCRIPT),
            ("alert.tscn", ALERT),
            ("menu.gd", MENU_SCRIPT),
            ("menu.tscn", menu),
        ]
    }

    #[test]
    fn a_scene_and_its_root_script_are_one_target() {
        let menu = menu_scene("alert.tscn");
        let files = alert_files(&menu);
        let found = flagged(&files, "max = 0");
        let [violation] = found.as_slice() else {
            panic!("menu.tscn doesn't count its own root script: {found:?}");
        };
        assert_eq!(
            (violation.path.as_str(), violation.value),
            ("menu.gd", Some(1))
        );
        assert_eq!(violation.related.len(), 1, "{:?}", violation.related);
        assert_eq!(violation.related[0].to.as_deref(), Some("alert.gd"));
    }

    #[test]
    fn an_inherited_scene_is_one_target_with_the_script_of_its_base() {
        let menu = menu_scene("red_alert.tscn");
        let script = format!("{MENU_SCRIPT}const Base = preload(\"res://alert.tscn\")\n");
        let files = [
            ("alert.gd", ALERT_SCRIPT),
            ("alert.tscn", ALERT),
            ("menu.gd", &script),
            ("menu.tscn", &menu),
            ("red_alert.tscn", RED_ALERT),
        ];
        assert_eq!(counts(&files, "max = 0"), [("menu.gd".to_string(), 1)]);
    }

    #[test]
    fn a_scene_with_no_root_script_counts_as_itself() {
        let menu = menu_scene("plain.tscn");
        let files = [
            (
                "menu.gd",
                "extends Node\n@onready var _alert = %Alert\nconst Other = preload(\"res://other.tscn\")\n",
            ),
            ("menu.tscn", &menu),
            ("other.tscn", PLAIN),
            ("plain.tscn", PLAIN),
        ];
        assert_eq!(counts(&files, "max = 0"), [("menu.gd".to_string(), 2)]);
    }

    #[test]
    fn exempting_one_file_of_a_pair_leaves_the_other_counted() {
        let menu = menu_scene("alert.tscn");
        let files = alert_files(&menu);
        for (exempt, left) in [("alert.gd", "alert.tscn"), ("alert.tscn", "alert.gd")] {
            let settings = format!("max = 0, exempt = [\"{exempt}\"]");
            let found = counts(&files, &settings);
            assert_eq!(found, [("menu.gd".to_string(), 1)], "exempt = {exempt}");
            let related = &flagged(&files, &settings)[0].related;
            assert_eq!(related.len(), 1, "exempt = {exempt}: {related:?}");
            assert_eq!(related[0].to.as_deref(), Some(left), "exempt = {exempt}");
        }
        let both = r#"max = 0, exempt = ["alert.*"]"#;
        assert_eq!(counts(&files, both), []);
    }

    #[test]
    fn a_scene_both_instanced_and_held_in_a_property_counts_once() {
        let spawner = r#"[gd_scene format=3]
[ext_resource type="PackedScene" path="res://plain.tscn" id="1"]
[node name="Spawner" type="Node"]
scene = ExtResource("1")
[node name="Plain" parent="." instance=ExtResource("1")]
"#;
        let files = [("plain.tscn", PLAIN), ("spawner.tscn", spawner)];
        assert_eq!(counts(&files, "max = 0"), [("spawner.tscn".to_string(), 1)]);
    }

    #[test]
    fn two_scenes_with_the_same_root_script_are_one_target() {
        let shared = r#"[gd_scene format=3]
[ext_resource type="Script" path="res://shared.gd" id="1"]
[node name="Shared" type="Node"]
script = ExtResource("1")
"#;
        let user = "extends Node\nconst A = preload(\"res://a.tscn\")\nconst B = preload(\"res://b.tscn\")\n";
        let files = [
            ("a.tscn", shared),
            ("b.tscn", shared),
            ("shared.gd", "extends Node\n"),
            ("user.gd", user),
        ];
        assert_eq!(counts(&files, "max = 0"), [("user.gd".to_string(), 1)]);
    }

    #[test]
    fn a_root_script_uid_of_a_non_project_file_wins_over_a_stale_path() {
        let effect = r#"[gd_scene format=3]
[ext_resource type="Script" uid="uid://shader" path="res://old.gd" id="1"]
[node name="Effect" type="Node"]
script = ExtResource("1")
"#;
        let user = "extends Node\nconst Effect = preload(\"res://effect.tscn\")\nconst Old = preload(\"res://old.gd\")\n";
        let files = [
            ("effect.tscn", effect),
            ("fx.gdshader", ""),
            ("fx.gdshader.uid", "uid://shader\n"),
            ("old.gd", "extends Node\n"),
            ("user.gd", user),
        ];
        assert_eq!(counts(&files, "max = 0"), [("user.gd".to_string(), 2)]);
    }
}
