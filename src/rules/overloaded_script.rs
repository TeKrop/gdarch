use std::collections::BTreeMap;

use super::{
    Builtin, Example, Exempt, Family, Fix, FixtureFile, Meta, Preset, Rule, Scope, Setting, Source,
    Strength, declare_rule,
};
use crate::model::{Dependency, Level, Mechanism, Project, Related, Violation};

/// Three scripts like the fixture's, with `max-dependencies = 2` and
/// `min-lines = 4`. A link's id starts with its mechanism group, which
/// `docs/src/gdarch.css` colors. The dashed link goes to the exempt target.
const DIAGRAM: &str = r#"flowchart LR
    accDescr: hud.gd has 4 lines of code and preloads score.gd, clock.gd and lives.gd, 3 targets, and is flagged. short.gd preloads the same 3 files but has only 3 lines of code, and passes. menu.gd has 4 lines of code and preloads score.gd and clock.gd, and the exempt log.gd, which counts 2 targets, and passes.
    subgraph flagged["Flagged, 3 targets and 4 lines"]
        hud["hud.gd"]:::script
    end
    subgraph small["Passes, 3 targets but 3 lines"]
        short["short.gd"]:::script
    end
    subgraph clean["Passes, 4 lines but 2 targets counted"]
        menu["menu.gd"]:::script
    end
    score["score.gd"]:::script
    clock["clock.gd"]:::script
    lives["lives.gd"]:::script
    log["log.gd (exempt)"]:::script
    hud compile1@-->|preload| score
    hud compile2@-->|preload| clock
    hud compile3@-->|preload| lives
    short compile4@-->|preload| score
    short compile5@-->|preload| clock
    short compile6@-->|preload| lives
    menu compile7@-->|preload| score
    menu compile8@-->|preload| clock
    menu compile9@-.->|preload| log
"#;

const PAIR: &str =
    "[rules]\noverloaded-script = { level = \"warn\", max-dependencies = 2, min-lines = 0 }\n";

const PAIR_DIAGRAM: &str = r#"flowchart LR
    accDescr: menu.gd names the class of alert.gd and reaches alert.tscn by node path, one target, and does the same with shop.gd and shop.tscn, a second target. It counts 2 targets and passes.
    menu["menu.gd, 2 targets"]:::script
    subgraph alertpair["One target"]
        alertscene["alert.tscn"]:::scene
        alert["alert.gd"]:::script
    end
    subgraph shoppair["One target"]
        shopscene["shop.tscn"]:::scene
        shop["shop.gd"]:::script
    end
    menu compile1@-->|class-ref| alert
    menu runtime1@-->|node-path| alertscene
    menu compile2@-->|class-ref| shop
    menu runtime2@-->|node-path| shopscene
"#;

/// The default for `max-dependencies`. With [`default_min_lines`], it flags no
/// script judged healthy in a sample of 8 projects
/// ([issue 374](https://github.com/TeKrop/gdarch/issues/374)).
const fn default_max_dependencies() -> usize {
    10
}

/// The default for `min-lines`. 250 also flags healthy scripts
/// ([issue 374](https://github.com/TeKrop/gdarch/issues/374)).
const fn default_min_lines() -> usize {
    300
}

declare_rule! {
    /// Flags a script that depends on more than `max-dependencies` distinct
    /// project files and has at least `min-lines` lines of code. Such a script
    /// often does several jobs, and it can break whenever any of the files it
    /// uses changes. Split it so each part does one job.
    ///
    /// Both conditions must hold. A short script that only assembles others
    /// passes, and so does a long script that uses few files. Blank lines and
    /// comments aren't lines of code. Set `min-lines` to 0 to count
    /// dependencies alone.
    ///
    /// Each target counts once, however many times the script uses it, and a
    /// script using itself doesn't count. A scene and the script on its root
    /// node are one target, and a script doesn't count a scene whose root it
    /// runs on. An inherited scene that sets no script has its base scene's.
    ///
    /// Targets matching an `exempt` glob don't count either, which suits a
    /// logger or a constants file that every script may use. A glob that
    /// matches only the scene or only its root script leaves the other one
    /// counted.
    ///
    /// The rule never flags a scene or a resource. It never flags a script that
    /// the top-level `wiring-scripts` lists, since a composition root uses every
    /// adapter it creates, or one that `test-files` lists, since a test uses the
    /// files it checks and the helpers it needs. The violation reports both
    /// measures.
    ///
    /// For example, with `max-dependencies = 2` and `min-lines = 4`, a script
    /// of 4 lines that uses `score.gd`, `clock.gd` and `lives.gd` is flagged,
    /// and a script of 3 lines that uses the same files passes. With
    /// `exempt = ["log.gd"]`, a script that uses `score.gd`, `clock.gd` and
    /// `log.gd` counts two and passes.
    pub(crate) struct OverloadedScript {
        #[serde(default = "default_max_dependencies")]
        max_dependencies: usize,
        #[serde(default = "default_min_lines")]
        min_lines: usize,
        #[serde(default)]
        #[cfg_attr(test, schemars(with = "Vec<String>", extend("default" = [])))]
        exempt: Exempt,
    }
    meta: Meta {
        id: "overloaded-script",
        summary: "A large script that depends on many files",
        problem: "This script is over the limits for its length and the files it uses, so it probably does several jobs. A change to any of those files can break it.",
        help: "Split the script so each part does one job and uses fewer files",
        family: Family::Coupling,
        scope: Scope::File,
        presets: &[(Preset::Strict, Level::Warn)],
        settings: &[
            Setting {
                name: "max-dependencies",
                default: "10",
                doc: "The most distinct project files a script of `min-lines` or more may \
                      depend on.",
                fields: &[],
            },
            Setting {
                name: "min-lines",
                default: "300",
                doc: "The fewest lines of code a flagged script has. Blank lines and \
                      comments don't count, and 0 drops this condition.",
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
        baseline: "A threshold entry with key `overloaded-script` that stores the number \
                   of dependencies. gdarch accepts the violation while its number stays at \
                   or below the stored one, even if the script gains lines. The entry goes \
                   stale, which fails the check, when the number drops below the stored one \
                   or the script drops below `min-lines`. Run `gdarch baseline` to lower or \
                   remove it.",
        why: "Many dependencies alone don't make a script worth splitting, since a short \
              one may only assemble others. Neither does size alone. Together they point \
              at a script that does several jobs. PMD's `GodClass` and NDepend's class \
              coupling rule also ask for both a large class and heavy use of other \
              classes, though they measure size by complexity. Martin counts the classes \
              a package depends on outside itself, and calls a package with many of them \
              unstable, because any change around it forces a change in it.\n\n\
              No source gives a number for GDScript. The defaults of 10 and 300 are \
              gdarch's, chosen by \
              [reading scripts of 8 Godot projects](https://github.com/TeKrop/gdarch/issues/374), \
              so the rule sits in `strict` at `warn`.\n\n\
              Counting a scene and its root script as one target is gdarch's choice too: \
              `@onready var _alert: Alert = %Alert` uses one thing and depends on both \
              files.",
        diagram: Some(DIAGRAM),
        examples: &[Example {
            title: "A menu script and its subscenes",
            prose: "`menu.gd` runs on a scene that instances `alert.tscn` and `shop.tscn`. It \
                    declares `@onready var _alert: Alert = %Alert`, and the same for \
                    `Shop`. Each line depends on a script and on the scene whose root runs \
                    it, which are one target, so `menu.gd` counts two and passes.",
            config: PAIR,
            diagram: PAIR_DIAGRAM,
        }],
        fix: Fix {
            prose: "Split the script so each part does one job and uses fewer files. In a scene, give each \
                     part its own node and script, as the \
                     [scene organization guide](https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html) \
                     suggests. Passing dependencies in through \
                     [exported node references](https://docs.godotengine.org/en/4.8/tutorials/scripting/gdscript/gdscript_exports.html#nodes) \
                     doesn't help on its own, since the script still names each node's class.\n\n\
                     Below, with `max-dependencies = 2` and `min-lines = 5`, `hud.gd` has 7 lines \
                     of code and uses three files. After the fix, \
                     `stats_label.gd` uses `score.gd` and `lives.gd`, `clock_label.gd` uses \
                     `clock.gd`, and `hud.tscn` puts each script on its own `Label`.",
            before: &[
                FixtureFile {
                    path: "hud.gd",
                    text: include_str!("../../tests/fixtures/overloaded-script-fix/before/hud.gd"),
                },
            ],
            after: &[
                FixtureFile {
                    path: "stats_label.gd",
                    text: include_str!("../../tests/fixtures/overloaded-script-fix/after/stats_label.gd"),
                },
                FixtureFile {
                    path: "clock_label.gd",
                    text: include_str!("../../tests/fixtures/overloaded-script-fix/after/clock_label.gd"),
                },
                FixtureFile {
                    path: "hud.tscn",
                    text: include_str!("../../tests/fixtures/overloaded-script-fix/after/hud.tscn"),
                },
            ],
        },
        since: "0.4.0",
        sources: &[
            Source {
                publisher: "Godot",
                title: "Scene organization",
                url: "https://docs.godotengine.org/en/4.8/tutorials/best_practices/scene_organization.html",
                quote: "If at all possible, you should design scenes to have no dependencies.",
                strength: Strength::Loose,
                note: Some("About scenes, not scripts. No number."),
            },
            Source {
                publisher: "PMD",
                title: "GodClass",
                url: "https://docs.pmd-code.org/latest/pmd_rules_java_design.html#godclass",
                quote: "God classes do too many things, are very big and overly complex. They \
                        should be split apart to be more object-oriented.",
                strength: Strength::Loose,
                note: Some("About Java classes. Measures complexity, not lines."),
            },
            Source {
                publisher: "NDepend",
                title: "Avoid excessive class coupling",
                url: "https://www.ndepend.com/default-rules/NDepend-Rules-Explorer.html",
                quote: "High coupling suggests too many responsibilities, violating the Single \
                        Responsibility Principle",
                strength: Strength::Loose,
                note: Some("About .NET types. Its numbers don't fit GDScript."),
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

impl Rule for OverloadedScript {
    fn id(&self) -> &str {
        Self::META.id
    }

    fn check(&self, project: &Project, out: &mut Vec<Violation>) {
        let targets = self.targets(project);
        let measured = targets.iter().map(|(path, targets)| {
            let lines = project.scripts[*path].comments.code_lines.len();
            (path, targets, lines)
        });
        let over = measured.filter(|(_, targets, lines)| {
            targets.len() > self.max_dependencies && *lines >= self.min_lines
        });
        out.extend(over.map(|(path, targets, lines)| self.violation(path, targets, lines)));
    }
}

impl OverloadedScript {
    /// The distinct targets that count for each script, each with the first
    /// dependency on it. A wiring script or a test file has none.
    fn targets<'p>(
        &self,
        project: &'p Project,
    ) -> BTreeMap<&'p str, BTreeMap<&'p str, &'p Dependency>> {
        let counted = project
            .dependencies
            .iter()
            .filter(|d| project.scripts.contains_key(&d.from))
            // Only scenes have such dependencies today. The rule must not count
            // them, whatever their source.
            .filter(|d| d.mechanism != Mechanism::Instances)
            .filter(|d| !self.exempt.matches(&d.to))
            .filter(|d| !project.listed.wiring_scripts.contains(&d.from))
            .filter(|d| !project.is_test(&d.from))
            .filter(|d| target_of(project, &d.to) != d.from);
        let mut targets: BTreeMap<&str, BTreeMap<&str, &Dependency>> = BTreeMap::new();
        for d in counted {
            let of_script = targets.entry(&d.from).or_default();
            of_script.entry(target_of(project, &d.to)).or_insert(d);
        }
        targets
    }

    /// The violation of the script at `path`, which has `lines` lines of code.
    /// Its value is the number of `targets`, and its related entries are the
    /// dependencies on them.
    fn violation(
        &self,
        path: &str,
        targets: &BTreeMap<&str, &Dependency>,
        lines: usize,
    ) -> Violation {
        // Sorted by line, so the listing reads top-down.
        let mut dependencies: Vec<&Dependency> = targets.values().copied().collect();
        dependencies.sort();
        Violation {
            rule: Self::META.id.into(),
            path: path.to_string(),
            message: format!(
                "depends on {} project files (max {}) and has {lines} lines of code (min {})",
                targets.len(),
                self.max_dependencies,
                self.min_lines
            ),
            key: vec![(path.to_string(), Self::META.id.to_string())],
            value: Some(targets.len()),
            related: dependencies.into_iter().map(Related::dependency).collect(),
            ..Violation::default()
        }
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

    fn exempt(globs: &str) -> Result<OverloadedScript, toml::de::Error> {
        toml::from_str(&format!("exempt = {globs}"))
    }

    #[test]
    fn exempt_matches_a_file_or_everything_below_a_folder() {
        let rule = exempt(r#"["log.gd", "core"]"#).unwrap();
        assert!(rule.exempt.matches("log.gd"));
        assert!(rule.exempt.matches("core/deep/util.gd"));
        assert!(!rule.exempt.matches("game/board.gd"));
        assert_eq!(
            (rule.max_dependencies, rule.min_lines),
            (10, 300),
            "defaults"
        );
    }

    #[test]
    fn exempt_rejects_a_res_path() {
        let error = exempt(r#"["res://log.gd"]"#).err().unwrap();
        assert!(error.message().contains("is a res:// path"), "{error}");
    }

    /// Each file that `overloaded-script` flags in `files` with the settings
    /// `settings`, and its count.
    fn counts(files: &[(&str, &str)], settings: &str) -> Vec<(String, usize)> {
        flagged(files, settings)
            .into_iter()
            .map(|violation| (violation.path, violation.value.expect("a count")))
            .collect()
    }

    /// The `overloaded-script` violations of `files` with the settings `settings`.
    fn flagged(files: &[(&str, &str)], settings: &str) -> Vec<Violation> {
        let config = format!("[rules]\noverloaded-script = {{ level = \"warn\", {settings} }}\n");
        flagged_under(files, &config)
    }

    /// The `overloaded-script` violations of `files` under the config `config`.
    fn flagged_under(files: &[(&str, &str)], config: &str) -> Vec<Violation> {
        let checked = check(GodotVersion::V4_7, files, config).expect("valid config");
        let violations = checked.violations.into_iter();
        violations
            .filter(|v| v.rule == OverloadedScript::META.id)
            .collect()
    }

    /// Settings under which one dependency is enough.
    const ANY: &str = "max-dependencies = 0, min-lines = 0";

    /// The files of a project whose `hub.gd` depends on `dependencies` files
    /// and has `lines` lines of code, with a comment and a blank line between
    /// the two groups.
    fn hub(dependencies: usize, lines: usize) -> Vec<(String, String)> {
        let preloads =
            (0..dependencies).map(|n| format!("const P{n} = preload(\"res://part{n}.gd\")\n"));
        let filler = (dependencies..lines).map(|n| format!("var v{n} := 0\n"));
        let text: String = preloads
            .chain(["\n# A comment.\n".to_string()])
            .chain(filler)
            .collect();
        let parts = (0..dependencies).map(|n| (format!("part{n}.gd"), String::new()));
        parts.chain([("hub.gd".to_string(), text)]).collect()
    }

    /// The `overloaded-script` violations of [`hub`] under the config `config`.
    fn hub_flagged(dependencies: usize, lines: usize, config: &str) -> Vec<Violation> {
        let files = hub(dependencies, lines);
        let files: Vec<(&str, &str)> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_str()))
            .collect();
        flagged_under(&files, config)
    }

    #[test]
    fn a_script_is_flagged_only_past_both_default_thresholds() {
        let config = "[rules]\noverloaded-script = \"warn\"\n";
        for (dependencies, lines, is_flagged) in [
            (10, 299, false),
            (10, 300, false),
            (11, 299, false),
            (11, 300, true),
        ] {
            let found = hub_flagged(dependencies, lines, config);
            assert_eq!(
                !found.is_empty(),
                is_flagged,
                "{dependencies} dependencies, {lines} lines: {found:?}"
            );
        }
        let found = hub_flagged(11, 300, config);
        assert_eq!(
            found[0].message,
            "depends on 11 project files (max 10) and has 300 lines of code (min 300)"
        );
        assert_eq!((found[0].value, found[0].related.len()), (Some(11), 11));
    }

    #[test]
    fn each_threshold_is_a_setting() {
        for (settings, is_flagged) in [
            ("max-dependencies = 3, min-lines = 5", false),
            ("max-dependencies = 2, min-lines = 6", false),
            ("max-dependencies = 2, min-lines = 5", true),
            ("max-dependencies = 2, min-lines = 0", true),
        ] {
            let config =
                format!("[rules]\noverloaded-script = {{ level = \"warn\", {settings} }}\n");
            let found = hub_flagged(3, 5, &config);
            assert_eq!(!found.is_empty(), is_flagged, "{settings}: {found:?}");
        }
    }

    #[test]
    fn a_wiring_script_or_a_test_file_is_never_flagged() {
        for (listed, is_flagged) in [
            ("", true),
            ("wiring-scripts = [\"hub.gd\"]\n", false),
            ("test-files = [\"hub.gd\"]\n", false),
        ] {
            let config =
                format!("{listed}[rules]\noverloaded-script = {{ level = \"warn\", {ANY} }}\n");
            let found = hub_flagged(3, 5, &config);
            assert_eq!(!found.is_empty(), is_flagged, "{listed}: {found:?}");
        }
    }

    #[test]
    fn a_target_counts_once_at_its_first_use_and_a_self_use_never() {
        let user = "const A = preload(\"res://a.gd\")\nconst Me = preload(\"res://user.gd\")\nconst B = preload(\"res://b.gd\")\nconst Again = preload(\"res://a.gd\")\n";
        let files = [("a.gd", ""), ("b.gd", ""), ("user.gd", user)];
        let found = flagged(&files, ANY);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].value, Some(2));
        let lines: Vec<usize> = found[0].related.iter().map(|r| r.line).collect();
        assert_eq!(lines, [1, 3]);
    }

    #[test]
    fn a_scene_or_a_resource_is_never_flagged() {
        let hud = r#"[gd_scene format=3]
[ext_resource type="Script" path="res://a.gd" id="1"]
[ext_resource type="Theme" path="res://dark.tres" id="2"]
[node name="Hud" type="Control"]
theme = ExtResource("2")
[node name="A" type="Node" parent="."]
script = ExtResource("1")
"#;
        let theme = r#"[gd_resource type="Theme" format=3]
[ext_resource type="Script" path="res://a.gd" id="1"]
[resource]
script = ExtResource("1")
"#;
        let files = [("a.gd", ""), ("dark.tres", theme), ("hud.tscn", hud)];
        assert_eq!(counts(&files, ANY), []);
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
        let found = flagged(&files, ANY);
        let [violation] = found.as_slice() else {
            panic!("one violation, on menu.gd: {found:?}");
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
        assert_eq!(counts(&files, ANY), [("menu.gd".to_string(), 1)]);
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
        assert_eq!(counts(&files, ANY), [("menu.gd".to_string(), 2)]);
    }

    #[test]
    fn exempting_one_file_of_a_pair_leaves_the_other_counted() {
        let menu = menu_scene("alert.tscn");
        let files = alert_files(&menu);
        for (exempt, left) in [("alert.gd", "alert.tscn"), ("alert.tscn", "alert.gd")] {
            let settings = format!("{ANY}, exempt = [\"{exempt}\"]");
            let found = counts(&files, &settings);
            assert_eq!(found, [("menu.gd".to_string(), 1)], "exempt = {exempt}");
            let related = &flagged(&files, &settings)[0].related;
            assert_eq!(related.len(), 1, "exempt = {exempt}: {related:?}");
            assert_eq!(related[0].to.as_deref(), Some(left), "exempt = {exempt}");
        }
        let both = format!("{ANY}, exempt = [\"alert.*\"]");
        assert_eq!(counts(&files, &both), []);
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
        assert_eq!(counts(&files, ANY), [("user.gd".to_string(), 1)]);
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
        assert_eq!(counts(&files, ANY), [("user.gd".to_string(), 2)]);
    }
}
