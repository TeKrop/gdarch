//! Runs the `gdarch` binary on fixture projects and snapshots its output and
//! exit code.
#![expect(
    clippy::disallowed_methods,
    reason = "the tests read the files check -o writes"
)]
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use insta_cmd::{assert_cmd_snapshot, get_cargo_bin};

/// The insta filter that masks gdarch's version in the `json` document, so a
/// release doesn't rewrite every snapshot. It leaves `godot.version`, whose
/// `X.Y` has no patch number.
const VERSION: (&str, &str) = (
    r#""version": "\d+\.\d+\.\d+[^"]*""#,
    r#""version": "[VERSION]""#,
);

/// The insta filters that mask the absolute paths of the no-project error
/// and the no-file warning, with either separator, and `\\` in `json`.
const ABSOLUTE: [(&str, &str); 2] = [
    (
        r#"[^\s"]*[/\\]+src or any folder"#,
        "[REPO]/src or any folder",
    ),
    (
        r#"[^\s"]*[/\\]+tests[/\\]+fixtures[/\\]+minimal"#,
        "[REPO]/tests/fixtures/minimal",
    ),
];

/// `assert_cmd_snapshot!` with the run time in the summary, the absolute
/// paths and the version in the `json` document masked.
macro_rules! assert_check_snapshot {
    ($cmd:expr) => {
        insta::with_settings!({ filters => vec![common::TIME, ABSOLUTE[0], ABSOLUTE[1], VERSION] }, {
            assert_cmd_snapshot!($cmd);
        })
    };
}

/// A path for `name` in the integration tests' scratch folder, relative to
/// the repository when it lies inside, so snapshots hold no machine path.
/// Removes the file a previous run left there, so a test that reads it back
/// fails if `check -o` stops writing it.
fn scratch(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let dir = dir.strip_prefix(env!("CARGO_MANIFEST_DIR")).unwrap_or(dir);
    let path = dir.join(name);
    // The file is often absent, so a failed removal is fine.
    let _ = fs::remove_file(Path::new(env!("CARGO_MANIFEST_DIR")).join(&path));
    path
}

/// Reads the file `check -o` wrote at `path`, a path from [`scratch`].
fn read_scratch(path: &Path) -> String {
    fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path))
        .expect("check writes the output file")
}

fn gdarch() -> Command {
    let mut cmd = Command::new(get_cargo_bin("gdarch"));
    // A relative fixture path keeps the snapshot the same on every machine.
    cmd.current_dir(env!("CARGO_MANIFEST_DIR"));
    // The developer's shell must not change whether the snapshots hold color.
    for var in ["NO_COLOR", "CLICOLOR", "CLICOLOR_FORCE", "TERM"] {
        cmd.env_remove(var);
    }
    cmd
}

#[test]
fn check_on_a_minimal_project_prints_an_empty_summary() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/minimal"]));
}

#[test]
fn check_counts_each_file_kind() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/facts"]));
}

#[test]
fn check_exits_1_on_an_error() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle"]));
}

#[test]
fn check_finds_the_project_from_a_subfolder() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle/game"]));
}

#[test]
fn check_reports_a_cycle_that_touches_the_focus() {
    // hud.gd is only a related location of the events.gd tangle.
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle/hud.gd"]));
}

#[test]
fn check_passes_when_no_cycle_touches_the_focus() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle/log.gd"]));
}

#[test]
fn check_on_project_godot_checks_the_whole_project() {
    assert_check_snapshot!(
        gdarch().args(["check", "tests/fixtures/dependency-cycle/project.godot"])
    );
    // log.gd alone touches no cycle, so every error here comes from project.godot.
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle/project.godot",
        "tests/fixtures/dependency-cycle/log.gd",
    ]));
}

#[test]
fn check_warns_on_a_focus_path_that_holds_no_project_file() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/configured/gdarch.toml"]));
}

#[test]
fn check_warns_on_a_focus_path_that_exclude_or_gdignore_removes() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/configured/gone.gd",
        "tests/fixtures/configured/keep.gd",
    ]));
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/facts/ignored"]));
}

#[test]
fn check_exits_2_on_a_missing_path() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/missing"]));
}

#[test]
fn check_exits_2_outside_a_project() {
    // src holds no project.godot, and neither should any folder above the repo.
    assert_check_snapshot!(gdarch().args(["check", "src"]));
}

#[test]
fn check_exits_2_on_paths_in_two_projects() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/minimal",
        "tests/fixtures/dependency-cycle"
    ]));
}

#[test]
fn bare_gdarch_prints_help_and_exits_2() {
    assert_cmd_snapshot!(gdarch());
}

#[test]
fn check_reads_the_config_given_with_config() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--config",
        "tests/fixtures/config/warn.toml"
    ]));
}

#[test]
fn check_exits_2_on_a_config_error() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--config",
        "tests/fixtures/config/unknown-key.toml"
    ]));
}

#[test]
fn check_warns_on_a_bad_inline_allow_and_goes_on() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/suppress-error"]));
}

#[test]
fn check_prints_config_warnings_on_stderr() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/minimal",
        "--config",
        "tests/fixtures/config/exclude.toml"
    ]));
}

#[test]
fn check_colors_config_warnings_when_forced() {
    assert_check_snapshot!(
        gdarch()
            .args([
                "check",
                "tests/fixtures/minimal",
                "--config",
                "tests/fixtures/config/exclude.toml"
            ])
            .env("CLICOLOR_FORCE", "1")
    );
}

#[test]
fn init_refuses_to_overwrite_and_exits_2() {
    // init names the file by its absolute path.
    let filters = vec![(r"\S*configured[/\\]gdarch.toml", "[CONFIGURED]/gdarch.toml")];
    insta::with_settings!({ filters => filters }, {
        assert_cmd_snapshot!(gdarch().args(["init", "tests/fixtures/configured"]));
    });
}

#[test]
fn check_format_concise_prints_one_line_per_violation() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--format",
        "concise"
    ]));
}

#[test]
fn check_escapes_control_characters_in_project_text() {
    // The script names a signal and methods holding ESC, BEL, a C1 CSI and a
    // newline, and line 7 ends with a comment holding a raw C1 CSI.
    for format in ["concise", "regular", "full", "github"] {
        let output = gdarch()
            .args(["check", "tests/fixtures/control-chars", "--format", format])
            .env("CLICOLOR_FORCE", "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        for raw in ["\x1b[31mred", "\x1b]0;", "\x07", "\u{9b}", "two\nlines"] {
            assert!(!stdout.contains(raw), "{format} writes {raw:?}:\n{stdout}");
        }
        for escaped in [r"\u{1b}[31mred", r"\u{1b}]0;pwned\u{7}x", r"\u{9b}31mcsi"] {
            assert!(
                stdout.contains(escaped),
                "{format} lacks {escaped}:\n{stdout}"
            );
        }
        // `full` shows the raw C1 in the comment of line 7 as U+FFFD.
        if format == "full" {
            assert!(
                stdout.contains("# \u{fffd}"),
                "full lacks U+FFFD:\n{stdout}"
            );
        }
    }
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/control-chars",
        "--format",
        "concise"
    ]));
}

#[test]
fn check_format_full_prints_every_dependency_in_a_tangle() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--format",
        "full"
    ]));
}

#[test]
fn check_points_at_the_token_in_every_format() {
    // `get_node("..")` sits after a tab, so column 1 would be wrong.
    for format in ["regular", "full", "github"] {
        insta::with_settings!({ snapshot_suffix => format, filters => vec![common::TIME] }, {
            assert_cmd_snapshot!(gdarch().args([
                "check",
                "tests/fixtures/node-path/hud.gd",
                "--format",
                format
            ]));
        });
    }
}

#[test]
fn check_format_full_uses_color_when_forced() {
    assert_check_snapshot!(
        gdarch()
            .args([
                "check",
                "tests/fixtures/dependency-cycle",
                "--format",
                "full"
            ])
            .env("CLICOLOR_FORCE", "1")
    );
}

#[test]
fn check_colors_the_level_when_forced() {
    assert_check_snapshot!(
        gdarch()
            .args(["check", "tests/fixtures/dependency-cycle"])
            .env("CLICOLOR_FORCE", "1")
    );
}

#[test]
fn check_format_github_prints_annotations_with_paths_from_the_cwd() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--format",
        "github"
    ]));
}

#[test]
fn check_format_github_climbs_out_of_a_subfolder_cwd() {
    assert_check_snapshot!(
        gdarch()
            .current_dir(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/dependency-cycle/game"
            ))
            .args(["check", "--format", "github"])
    );
}

#[test]
fn check_prints_paths_from_a_subfolder_cwd() {
    assert_check_snapshot!(
        gdarch()
            .current_dir(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/tests/fixtures/dependency-cycle/game"
            ))
            .args(["check"])
    );
}

#[test]
fn check_prints_a_warning_path_from_the_cwd() {
    let output = gdarch()
        .args(["check", "tests/fixtures/partial"])
        .output()
        .expect("gdarch runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("warning: tests/fixtures/partial/broken.gd:"),
        "{stderr}"
    );
}

#[test]
fn baseline_prints_a_warning_path_from_the_cwd() {
    let dir = scratch("baseline-warning");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(&dir);
    fs::create_dir_all(&root).expect("scratch folder");
    fs::write(root.join("project.godot"), "").expect("project.godot");
    fs::write(
        root.join("bad.gd"),
        "extends Node\n# gdarch:allow no-such-rule -- typo\n",
    )
    .expect("bad.gd");
    let output = gdarch()
        .args(["baseline"])
        .arg(&dir)
        .output()
        .expect("gdarch runs");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        // The output joins with `/` on every platform, unlike `dir.display()`.
        stderr.contains("warning: target/tmp/baseline-warning/bad.gd:"),
        "{stderr}"
    );
}

#[test]
fn check_warns_on_a_broken_script_and_counts_what_it_could_not_see() {
    // broken.gd fails to parse, missing.gd preloads a missing file, and the
    // a.gd and b.gd cycle still fails the run. engine.gd names only engine classes.
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/partial"]));
}

#[test]
fn check_exits_0_when_only_a_broken_script_is_reported() {
    // No violation touches broken.gd, so its parse warning alone sets no exit code.
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/partial/broken.gd"]));
}

#[test]
fn check_format_github_annotates_a_broken_script() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/partial",
        "--format",
        "github"
    ]));
}

#[test]
fn check_format_github_statistics_keeps_the_parse_warning_annotations() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/partial",
        "--format",
        "github",
        "--statistics"
    ]));
}

/// `gdarch check <args> --format json`, after checking that its document
/// matches the committed output schema.
fn check_json(args: &[&str]) -> Command {
    let mut cmd = gdarch();
    cmd.arg("check").args(args).args(["--format", "json"]);
    let output = cmd.output().unwrap();
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let schema = include_str!("../schema/output-v3.json");
    let validator = jsonschema::validator_for(&serde_json::from_str(schema).unwrap()).unwrap();
    let errors: Vec<String> = validator
        .iter_errors(&document)
        .map(|error| error.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}\n{document:#}");
    cmd
}

#[test]
fn check_format_json_lists_a_tangle_with_its_members_and_dependencies() {
    assert_check_snapshot!(check_json(&["tests/fixtures/dependency-cycle"]));
}

#[test]
fn check_format_json_groups_a_folder_tangle_by_pair_of_folder_groups() {
    assert_check_snapshot!(check_json(&["tests/fixtures/folder-cycle"]));
}

#[test]
fn check_format_json_puts_each_related_entry_of_a_tangle_in_one_pair() {
    for fixture in ["dependency-cycle", "class-ref-cycle", "folder-cycle"] {
        let path = format!("tests/fixtures/{fixture}");
        let output = check_json(&[&path, "--error", "class-ref-cycle"])
            .output()
            .unwrap();
        let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let violations = document["violations"].as_array().unwrap();
        let tangles = violations
            .iter()
            .filter(|found| !found["members"].is_null());
        let mut checked = 0;
        for tangle in tangles {
            let pairs = tangle["pairs"].as_array().unwrap();
            let indexes = pairs
                .iter()
                .flat_map(|pair| pair["related"].as_array().unwrap());
            let mut indexes: Vec<u64> = indexes.map(|index| index.as_u64().unwrap()).collect();
            indexes.sort_unstable();
            let related = tangle["related"].as_array().unwrap();
            let every_index: Vec<u64> = (0..).zip(related).map(|(index, _)| index).collect();
            assert_eq!(indexes, every_index, "{tangle:#}");
            checked += 1;
        }
        assert!(checked > 0, "{fixture} has no tangle");
    }
}

#[test]
fn check_format_json_names_the_node_of_a_node_and_an_editable_section() {
    assert_check_snapshot!(check_json(&["tests/fixtures/editable-children"]));
}

#[test]
fn check_format_json_names_the_from_node_of_a_connection() {
    assert_check_snapshot!(check_json(&["tests/fixtures/signal-bubbling/level.tscn"]));
}

#[test]
fn check_format_json_leaves_out_the_node_of_an_ext_resource() {
    assert_check_snapshot!(check_json(&["tests/fixtures/forbid/app/art.tscn"]));
}

#[test]
fn check_format_json_holds_the_config_warnings() {
    assert_check_snapshot!(check_json(&[
        "tests/fixtures/minimal",
        "--config",
        "tests/fixtures/config/exclude.toml"
    ]));
}

#[test]
fn check_format_json_holds_a_focus_warning_with_no_position() {
    assert_check_snapshot!(check_json(&["tests/fixtures/configured/gone.gd"]));
}

#[test]
fn check_format_json_counts_each_file_kind() {
    assert_check_snapshot!(check_json(&["tests/fixtures/facts"]));
}

#[test]
fn check_format_json_holds_the_parse_warnings() {
    assert_check_snapshot!(check_json(&["tests/fixtures/partial"]));
}

#[test]
fn check_format_json_is_the_same_bytes_on_every_run() {
    for fixture in [
        "minimal",
        "facts",
        "dependency-cycle",
        "configured",
        "partial",
    ] {
        let path = format!("tests/fixtures/{fixture}");
        let run = || {
            gdarch()
                .args(["check", &path, "--format", "json"])
                .output()
                .unwrap()
        };
        let first = run();
        assert!(!first.stdout.is_empty(), "{fixture} printed nothing");
        for _ in 0..4 {
            assert_eq!(run().stdout, first.stdout, "{fixture} changed between runs");
        }
    }
}

/// The `godot` object of `check` on the `godot-version` fixture `fixture`
/// with `args` in `json`, then what it printed on stderr.
fn godot_target(fixture: &str, args: &[&str]) -> String {
    let path = format!("tests/fixtures/godot-version/{fixture}");
    let output = check_json(&[&[path.as_str()], args].concat())
        .output()
        .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    format!("{:#}\n{stderr}", document["godot"])
}

#[test]
fn check_takes_the_godot_version_after_the_feature_tags() {
    insta::assert_snapshot!(godot_target("declared", &[]));
}

#[test]
fn check_takes_feature_tags_with_no_version_as_no_declared_version() {
    insta::assert_snapshot!(godot_target("tags-only", &[]));
}

#[test]
fn check_takes_a_missing_feature_list_as_the_newest_godot_version() {
    insta::assert_snapshot!(godot_target("missing", &[]));
}

#[test]
fn check_warns_on_an_older_godot_version_and_checks_as_the_oldest() {
    insta::assert_snapshot!(godot_target("old", &[]));
}

#[test]
fn check_warns_on_a_newer_godot_version_and_checks_as_the_newest() {
    insta::assert_snapshot!(godot_target("newer", &[]));
}

#[test]
fn check_godot_version_flag_wins_over_the_declared_version() {
    // `declared` declares 4.7, so a 4.8 result can only come from the flag.
    insta::assert_snapshot!(godot_target("declared", &["--godot-version", "4.8"]));
}

#[test]
fn check_godot_version_flag_silences_the_version_warning() {
    insta::assert_snapshot!(godot_target("old", &["--godot-version", "4.7"]));
}

#[test]
fn check_follows_an_extends_uid_at_godot_4_7() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/godot-version/behaviors",
        "--godot-version",
        "4.7",
    ]));
}

#[test]
fn check_ignores_an_extends_uid_at_godot_4_8() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/godot-version/behaviors",
        "--godot-version",
        "4.8",
    ]));
}

#[test]
fn check_on_a_godot_3_project_exits_2() {
    assert_cmd_snapshot!(gdarch().args(["check", "tests/fixtures/godot-version/godot-3"]));
}

#[test]
fn check_on_a_godot_3_project_exits_2_with_the_godot_version_flag() {
    assert_cmd_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/godot-version/godot-3",
        "--godot-version",
        "4.7"
    ]));
}

#[test]
fn check_godot_version_refuses_an_unsupported_version() {
    assert_cmd_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/godot-version/declared",
        "--godot-version",
        "4.6"
    ]));
}

#[test]
fn baseline_refuses_the_godot_version_flag() {
    assert_cmd_snapshot!(gdarch().args([
        "baseline",
        "tests/fixtures/godot-version/declared",
        "--godot-version",
        "4.7"
    ]));
}

#[test]
fn schema_version_prints_the_output_schema_version() {
    assert_cmd_snapshot!(gdarch().arg("--schema-version"));
}

#[test]
fn schema_version_refuses_a_command() {
    assert_cmd_snapshot!(gdarch().args(["--schema-version", "check"]));
}

#[test]
fn check_format_json_drops_unresolved_items_in_external_files() {
    // addons/x/x.gd and app/a.gd both load a computed path. An unresolved item's
    // path is the file holding the reference, so app/b.gd's preload into addons/ counts.
    assert_check_snapshot!(check_json(&["tests/fixtures/external"]));
}

#[test]
fn rule_lists_every_built_in_rule() {
    assert_cmd_snapshot!(gdarch().arg("rule"));
}

#[test]
fn rule_with_an_id_prints_the_rule_page() {
    assert_cmd_snapshot!(gdarch().args(["rule", "dependency-cycle"]));
}

#[test]
fn rule_with_an_id_prints_no_markdown_syntax() {
    let output = gdarch()
        .args(["rule", "dependency-cycle"])
        .output()
        .unwrap();
    let page = String::from_utf8(output.stdout).unwrap();
    for syntax in ["# ", "```", "`", "|---|", "](", "mermaid"] {
        assert!(!page.contains(syntax), "the page holds {syntax:?}:\n{page}");
    }
    // A quote starts a line, and GDScript's `-> void` isn't one.
    let quote = page
        .lines()
        .find(|line| line.trim_start().starts_with("> "));
    assert_eq!(quote, None, "the page holds a quote:\n{page}");
}

#[test]
fn rule_with_an_id_uses_color_when_forced() {
    assert_cmd_snapshot!(
        gdarch()
            .args(["rule", "dependency-cycle"])
            .env("CLICOLOR_FORCE", "1")
    );
}

#[test]
fn rule_with_an_id_keeps_its_layout_without_color() {
    let colored = stdout(
        gdarch()
            .args(["rule", "dependency-cycle"])
            .env("CLICOLOR_FORCE", "1"),
    );
    let plain = stdout(gdarch().args(["rule", "dependency-cycle"]));
    assert_ne!(colored, plain, "forced color adds escapes");
    assert_eq!(anstream::adapter::strip_str(&colored).to_string(), plain);
}

/// The stdout of `cmd`.
fn stdout(cmd: &mut Command) -> String {
    String::from_utf8(cmd.output().unwrap().stdout).unwrap()
}

/// `text` without its `Checked` summary line, which holds the run time.
fn timeless(text: &str) -> String {
    text.lines()
        .filter(|line| !line.contains("Checked"))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn the_color_flag_wins_over_the_environment() {
    for args in [
        &["check", "tests/fixtures/dependency-cycle"][..],
        &["rule", "dependency-cycle"],
    ] {
        // Each run's output without its timing line, under `--color` flags and an environment.
        let run = |color: &[&str], env: &[(&str, &str)]| {
            timeless(&stdout(
                gdarch().args(args).args(color).envs(env.iter().copied()),
            ))
        };
        let force = [("CLICOLOR_FORCE", "1")];
        let forced = run(&[], &force);
        let plain = run(&[], &[]);
        let always = run(&["--color", "always"], &[]);
        let never = run(&["--color", "never"], &force);
        let auto = run(&["--color", "auto"], &[]);
        let auto_forced = run(&["--color", "auto"], &force);
        assert_ne!(forced, plain, "{args:?}: forced color adds escapes");
        assert_eq!(always, forced, "{args:?}: always colors a pipe");
        assert_eq!(never, plain, "{args:?}: never beats CLICOLOR_FORCE");
        assert_eq!(auto, plain, "{args:?}: auto follows the environment");
        assert_eq!(auto_forced, forced, "{args:?}: auto follows CLICOLOR_FORCE");
    }
}

#[test]
fn check_color_always_writes_a_plain_output_file() {
    let path = scratch("color-always.txt");
    gdarch()
        .args([
            "check",
            "tests/fixtures/dependency-cycle",
            "--color",
            "always",
            "-o",
        ])
        .arg(&path)
        .output()
        .unwrap();
    let text = read_scratch(&path);
    assert!(
        text.contains("error[dependency-cycle]"),
        "the file holds the report:\n{text}"
    );
    assert_eq!(
        anstream::adapter::strip_str(&text).to_string(),
        text,
        "the file holds escapes"
    );
}

#[test]
fn rule_help_uses_color_when_forced() {
    assert_cmd_snapshot!(gdarch().args(["rule", "--help"]).env("CLICOLOR_FORCE", "1"));
}

#[test]
fn rule_exits_2_on_an_unknown_id() {
    assert_cmd_snapshot!(gdarch().args(["rule", "no-such-rule"]));
}

#[test]
fn rule_needs_no_project() {
    // The temp dir holds no project.godot, so `check` would exit 2 there.
    let output = gdarch()
        .current_dir(std::env::temp_dir())
        .arg("rule")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(!output.stdout.is_empty(), "{output:?}");
}

/// The baseline fixture holds a grown count, a swap, a lower count, a lower
/// threshold value, an entry for a rule that is gone and a project rule's
/// entry that still fits.
#[test]
fn check_hides_baselined_violations_and_fails_on_stale_entries() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/baseline"]));
}

#[test]
fn check_format_json_marks_baselined_violations_and_lists_stale_entries() {
    assert_check_snapshot!(check_json(&["tests/fixtures/baseline"]));
}

#[test]
fn check_format_github_annotates_stale_entries() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/baseline",
        "--format",
        "github"
    ]));
}

#[test]
fn check_reports_only_the_stale_entries_inside_the_focus() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/baseline/lowered.gd"]));
}

#[test]
fn check_format_full_lists_stale_entries_after_the_snippets() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/baseline", "--format", "full"]));
}

#[test]
fn check_output_file_writes_the_violations_and_prints_the_summary() {
    let output = scratch("report.json");
    assert_check_snapshot!(
        gdarch()
            .args([
                "check",
                "tests/fixtures/dependency-cycle",
                "--format",
                "json",
                "-o"
            ])
            .arg(&output)
    );
    let written = read_scratch(&output);
    insta::with_settings!({ filters => vec![VERSION] }, {
        insta::assert_snapshot!(written);
    });
}

#[test]
fn check_output_file_holds_no_color_when_forced() {
    let output = scratch("report.txt");
    let status = gdarch()
        .args(["check", "tests/fixtures/dependency-cycle", "--output-file"])
        .arg(&output)
        .env("CLICOLOR_FORCE", "1")
        .status()
        .expect("gdarch runs");
    assert_eq!(status.code(), Some(1), "the fixture has a cycle");
    let written = read_scratch(&output);
    assert!(written.contains("error[dependency-cycle]"), "{written}");
    assert!(!written.contains('\x1b'), "{written:?}");
}

#[test]
fn check_exits_2_when_the_output_file_cant_be_written() {
    // The OS words the cause its own way.
    let os_error = (r"report\.json: .+", "report.json: [OS ERROR]");
    let filters = vec![common::TIME, ABSOLUTE[1], os_error];
    insta::with_settings!({ filters => filters }, {
        assert_cmd_snapshot!(gdarch().args([
            "check",
            "tests/fixtures/minimal",
            "-o",
            "tests/fixtures/missing/report.json"
        ]));
    });
}

#[test]
fn check_quiet_prints_the_violations_and_warnings_without_the_summary() {
    // broken.gd's parse warning still goes to stderr.
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/partial", "--quiet"]));
}

#[test]
fn check_quiet_keeps_warn_level_violations() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--config",
        "tests/fixtures/config/warn.toml",
        "-q"
    ]));
}

#[test]
fn check_quiet_format_full_ends_without_a_blank_line() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--format",
        "full",
        "-q"
    ]));
}

#[test]
fn check_quiet_prints_nothing_on_a_clean_project() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/minimal", "-q"]));
}

#[test]
fn check_quiet_format_github_drops_the_summary_and_keeps_stale_entries() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/baseline",
        "--format",
        "github",
        "-q"
    ]));
}

#[test]
fn check_quiet_keeps_the_json_document_whole() {
    assert_check_snapshot!(check_json(&["tests/fixtures/dependency-cycle", "-q"]));
}

#[test]
fn check_quiet_output_file_prints_nothing_and_keeps_the_summary_in_the_file() {
    let output = scratch("quiet-report.txt");
    assert_check_snapshot!(
        gdarch()
            .args(["check", "tests/fixtures/dependency-cycle", "-q", "-o"])
            .arg(&output)
    );
    let written = read_scratch(&output);
    assert!(written.contains("Checked"), "{written}");
}

#[test]
fn completions_prints_a_script_for_each_shell() {
    for shell in ["bash", "zsh", "fish", "powershell", "elvish"] {
        let output = gdarch().args(["completions", shell]).output().unwrap();
        assert!(output.status.success(), "{shell}: {output:?}");
        let script = String::from_utf8(output.stdout).unwrap();
        assert!(script.contains("gdarch"), "{shell}:\n{script}");
    }
}

#[test]
fn completions_offer_the_built_in_rule_ids() {
    // clap_complete's fish, PowerShell and elvish scripts complete no positional values.
    for shell in ["bash", "zsh"] {
        let output = gdarch().args(["completions", shell]).output().unwrap();
        assert!(output.status.success(), "{shell}: {output:?}");
        let script = String::from_utf8(output.stdout).unwrap();
        assert!(script.contains("dependency-cycle"), "{shell}:\n{script}");
    }
}

#[test]
fn check_level_flags_end_with_the_last_flag_for_a_rule() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/overloaded-script",
        "--ignore",
        "all",
        "--error",
        "overloaded-script"
    ]));
}

#[test]
fn check_level_flags_turn_a_rule_off_after_an_earlier_flag_for_it() {
    let output = gdarch()
        .args([
            "check",
            "tests/fixtures/overloaded-script",
            "--error",
            "overloaded-script",
            "--ignore",
            "all",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    assert!(
        String::from_utf8_lossy(&output.stdout).contains("All checks passed"),
        "{output:?}"
    );
}

/// With no `gdarch.toml`, `all` also runs the rules no preset turns on.
#[test]
fn check_error_all_runs_every_rule_at_error() {
    assert_check_snapshot!(gdarch().args(["check", "tests/fixtures/facts", "--error", "all"]));
}

#[test]
fn check_warn_all_passes_a_project_with_errors() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--warn",
        "all"
    ]));
}

#[test]
fn check_exits_2_on_a_level_flag_for_an_unknown_rule() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/overloaded-script",
        "--ignore",
        "overloaded-scriptt"
    ]));
}

/// `overloaded-script` and the project rule `no-print` are off only because of the
/// flags, so their entries aren't stale.
#[test]
fn check_ignore_leaves_the_rules_baseline_entries_alone() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/baseline",
        "--ignore",
        "overloaded-script",
        "--ignore",
        "no-print"
    ]));
}

/// The suppress fixture has allows for `no-print` and `overloaded-script` that cover
/// nothing, and `exclude` entries for `no-print` and `folder-cycle`.
#[test]
fn check_ignore_quiets_the_rules_allows_and_settings() {
    let output = gdarch()
        .args([
            "check",
            "tests/fixtures/suppress",
            "--ignore",
            "no-print",
            "--ignore",
            "overloaded-script",
            "--ignore",
            "folder-cycle",
        ])
        .output()
        .unwrap();
    assert_eq!(String::from_utf8_lossy(&output.stderr), "", "{output:?}");
}

#[test]
fn check_min_level_error_hides_warnings_and_counts_them() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/facts",
        "--warn",
        "all",
        "--error",
        "static-var",
        "--min-level",
        "error"
    ]));
}

#[test]
fn check_min_level_error_keeps_the_exit_code_of_a_stale_entry() {
    let output = gdarch()
        .args([
            "check",
            "tests/fixtures/baseline",
            "--warn",
            "all",
            "--min-level",
            "error",
        ])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
}

#[test]
fn check_format_json_min_level_error_hides_warnings_and_counts_them() {
    assert_check_snapshot!(check_json(&[
        "tests/fixtures/facts",
        "--warn",
        "all",
        "--error",
        "static-var",
        "--min-level",
        "error"
    ]));
}

#[test]
fn baseline_refuses_the_level_flags() {
    for flags in [["--ignore", "overloaded-script"], ["--min-level", "error"]] {
        let output = gdarch()
            .args(["baseline", "tests/fixtures/overloaded-script"])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{flags:?}: {output:?}");
    }
}

#[test]
fn check_statistics_counts_by_rule_file_family_and_level_instead_of_listing() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/baseline",
        "--warn",
        "all",
        "--error",
        "overloaded-script",
        "--statistics"
    ]));
}

#[test]
fn check_statistics_counts_only_what_min_level_shows() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/facts",
        "--warn",
        "all",
        "--error",
        "static-var",
        "--min-level",
        "error",
        "--statistics"
    ]));
}

#[test]
fn check_statistics_refuses_format_json_and_sarif() {
    for format in ["json", "sarif"] {
        let output = gdarch()
            .args([
                "check",
                "tests/fixtures/facts",
                "--format",
                format,
                "--statistics",
            ])
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(2), "{format}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("gdarch check"), "{format}: {stderr}");
    }
}

#[test]
fn check_format_sarif_logs_a_tangle_with_its_related_locations() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--format",
        "sarif"
    ]));
}

#[test]
fn check_format_sarif_points_a_folder_cycle_at_its_first_related_file() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/folder-cycle",
        "--format",
        "sarif"
    ]));
}

#[test]
fn check_format_sarif_logs_stale_entries_and_leaves_baselined_violations_out() {
    assert_check_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/baseline",
        "--format",
        "sarif"
    ]));
}

#[test]
fn check_format_sarif_keeps_its_whole_log_under_quiet() {
    let run = |quiet: &[&str]| {
        gdarch()
            .args([
                "check",
                "tests/fixtures/dependency-cycle",
                "--format",
                "sarif",
            ])
            .args(quiet)
            .output()
            .unwrap()
            .stdout
    };
    assert_eq!(run(&["-q"]), run(&[]), "-q changed the log");
}
