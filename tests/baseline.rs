//! Runs `update_baseline` and `gdarch baseline` on copies of the baseline
//! fixture (SPEC.md §9.6), so the committed file never changes.
#![expect(
    clippy::disallowed_methods,
    reason = "the tests copy fixtures and read the baselines they write"
)]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gdarch::{BaselineUpdate, update_baseline};

const BASELINE: &str = "gdarch-baseline.json";

/// A fresh copy of the baseline fixture, baseline file included, in a
/// folder named after `test`.
fn copy(test: &str) -> PathBuf {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    for entry in fs::read_dir(fixture).unwrap() {
        let path = entry.unwrap().path();
        fs::copy(&path, dir.join(path.file_name().unwrap())).unwrap();
    }
    dir
}

/// A fresh copy of the baseline fixture with no baseline file.
fn copy_without_baseline(test: &str) -> PathBuf {
    let dir = copy(test);
    fs::remove_file(dir.join(BASELINE)).unwrap();
    dir
}

fn baseline(dir: &Path) -> String {
    fs::read_to_string(dir.join(BASELINE)).unwrap()
}

#[test]
fn a_rewrite_drops_and_lowers_entries_and_leaves_new_violations_out() {
    let dir = copy("rewrite");
    let change = update_baseline(&dir, None, BaselineUpdate::Rewrite).unwrap();
    assert_eq!(
        (
            change.added,
            change.removed,
            change.lowered,
            change.not_added
        ),
        (0, 2, 2, 2)
    );
    insta::assert_snapshot!(baseline(&dir));
    let outcome = gdarch::check(&dir, &gdarch::CheckOptions::default()).unwrap();
    assert!(outcome.failed(), "the new violations still fail");
    assert_eq!(outcome.summary.baselined, 3);
}

#[test]
fn a_rerun_with_no_change_writes_the_same_bytes() {
    let dir = copy("rerun");
    update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    let first = baseline(&dir);
    let change = update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    let counts = (
        change.added,
        change.removed,
        change.lowered,
        change.not_added,
    );
    assert_eq!(counts, (0, 0, 0, 0));
    assert_eq!(change.warnings, []);
    assert_eq!(baseline(&dir), first);
}

#[test]
fn add_records_new_and_grown_violations() {
    let dir = copy("add");
    let change = update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    assert_eq!((change.added, change.not_added), (2, 0));
    insta::assert_snapshot!(baseline(&dir));
    let outcome = gdarch::check(&dir, &gdarch::CheckOptions::default()).unwrap();
    assert!(!outcome.failed(), "{outcome}");
}

#[test]
fn with_no_file_a_rewrite_records_every_violation() {
    let dir = copy_without_baseline("first");
    let change = update_baseline(&dir, None, BaselineUpdate::Rewrite).unwrap();
    assert_eq!(change.added, 5);
    insta::assert_snapshot!(baseline(&dir));
}

#[test]
fn the_baseline_sits_next_to_the_config_given() {
    let dir = copy_without_baseline("config");
    let config_dir = dir.join("ci");
    fs::create_dir_all(&config_dir).unwrap();
    let config = config_dir.join("gdarch.toml");
    fs::rename(dir.join("gdarch.toml"), &config).unwrap();
    update_baseline(&dir, Some(&config), BaselineUpdate::Rewrite).unwrap();
    assert!(config_dir.join(BASELINE).exists());
    assert!(!dir.join(BASELINE).exists());
}

#[test]
fn a_malformed_baseline_is_a_config_error_and_stays_as_it_is() {
    let dir = copy_without_baseline("malformed");
    let cases = [
        ("{", "EOF while parsing an object"),
        (
            r#"{"tool": "gdarch", "baseline_version": 2, "entries": []}"#,
            "1:40: unknown `baseline_version` 2, this gdarch reads 1",
        ),
        (
            r#"{"tool": "gdarch", "baseline_version": 1, "entries": [], "more": 1}"#,
            "unknown field `more`, expected one of `tool`, `baseline_version`, `entries`",
        ),
        (
            r#"{"tool": "gdarch", "baseline_version": 1, "entries": [{"rule": "r", "path": "p", "key": "k"}]}"#,
            "an entry needs either `count` or `value`",
        ),
    ];
    for (text, expected) in cases {
        fs::write(dir.join(BASELINE), text).unwrap();
        let error = update_baseline(&dir, None, BaselineUpdate::Rewrite).unwrap_err();
        assert!(matches!(error, gdarch::Error::Config { .. }), "{error}");
        // `ends_with` fails if serde_json's ` at line N column M` suffix stops being stripped.
        assert!(error.to_string().ends_with(expected), "{error}");
        assert_eq!(baseline(&dir), text, "the file stays as it is");
        assert!(gdarch::check(&dir, &gdarch::CheckOptions::default()).is_err());
    }
}

/// `gdarch baseline` in `dir` with `args`: its exit code and stderr.
fn run(dir: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_gdarch"))
        .arg("baseline")
        .arg(dir)
        .args(args)
        .env_remove("CLICOLOR_FORCE")
        .output()
        .unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    format!("exit {:?}\n{stderr}", output.status.code())
}

#[test]
fn the_command_prints_what_it_changed_and_hints_at_add() {
    let dir = copy("command");
    insta::assert_snapshot!(run(&dir, &[]), @r"
    exit Some(0)
    2 entries removed, 2 lowered, 2 new violations not added. Run `gdarch baseline --add` to add them.
    Wrote gdarch-baseline.json: +0 added, -2 removed
    ");
    insta::assert_snapshot!(run(&dir, &["--add"]), @r"
    exit Some(0)
    Wrote gdarch-baseline.json: +2 added, -0 removed
    ");
}

/// Raising or lowering a rule's level doesn't break a baselined project (SPEC.md §9.5).
#[test]
fn matching_ignores_the_level() {
    let dir = copy("level");
    let config = fs::read_to_string(dir.join("gdarch.toml")).unwrap();
    let config = config.replace(r#"node-search = "error""#, r#"node-search = "warn""#);
    fs::write(dir.join("gdarch.toml"), config).unwrap();
    let outcome = gdarch::check(&dir, &gdarch::CheckOptions::default()).unwrap();
    assert_eq!(outcome.summary.baselined, 3);
    assert_eq!(outcome.summary.warnings, 3);
}

/// The stale entries of `check` on `dir`, one line each.
fn stale_lines(dir: &Path) -> Vec<String> {
    let outcome = gdarch::check(dir, &gdarch::CheckOptions::default()).unwrap();
    let styled = outcome.display(gdarch::Format::Concise).to_string();
    let text = anstream::adapter::strip_str(&styled).to_string();
    let lines = text
        .lines()
        .filter(|line| line.contains("stale-baseline-entry"));
    lines.map(ToString::to_string).collect()
}

/// An entry whose rule is off, whose file is excluded or whose violation is
/// suppressed matches nothing, so it is stale (SPEC.md §9.4).
#[test]
fn an_entry_turns_stale_when_its_violation_goes_away_by_config() {
    let off = copy("off");
    fs::write(
        off.join("gdarch.toml"),
        "preset = \"only\"\n\n[presets.only]\n",
    )
    .unwrap();
    let lines = stale_lines(&off);
    // Every entry but the gone rule's names a rule that is now off.
    assert_eq!(lines.len(), 6, "{lines:#?}");

    let excluded = copy("excluded");
    let config = fs::read_to_string(excluded.join("gdarch.toml")).unwrap();
    let config = config.replace(
        r#"node-search = "error""#,
        r#"node-search = { level = "error", exclude = ["lowered.gd"] }"#,
    );
    fs::write(excluded.join("gdarch.toml"), config).unwrap();
    let lines = stale_lines(&excluded);
    let lowered = lines.iter().find(|line| line.contains("lowered.gd:"));
    assert!(
        lowered.is_some_and(|line| line.contains("matches no violation")),
        "{lines:#?}"
    );

    let suppressed = copy("suppressed");
    let script = "extends Node\n\n\nfunc info(text: String) -> void:\n\tprint(text)  # gdarch:allow no-print -- the logger prints\n";
    fs::write(suppressed.join("log.gd"), script).unwrap();
    let lines = stale_lines(&suppressed);
    let log = lines.iter().find(|line| line.contains("`no-print`"));
    assert!(
        log.is_some_and(|line| line.contains("matches no violation")),
        "{lines:#?}"
    );
}

/// `overloaded-script` needs both of its conditions, so a script that keeps its
/// dependencies but drops below `min-lines` has no violation left.
#[test]
fn an_overloaded_script_entry_turns_stale_below_min_lines() {
    let dir = copy("min-lines");
    let script = fs::read_to_string(dir.join("hub.gd")).unwrap();
    let hub = |dir: &Path| {
        let lines = stale_lines(dir).into_iter();
        lines.filter(|line| line.contains("hub.gd:")).collect()
    };
    let before: Vec<String> = hub(&dir);
    assert!(before[0].contains("measured 2"), "{before:#?}");

    let shorter = script.replace("extends Node\n", "# extends Node\n\n");
    fs::write(dir.join("hub.gd"), shorter).unwrap();
    let after: Vec<String> = hub(&dir);
    assert!(after[0].contains("matches no violation"), "{after:#?}");
}

/// A bad allow no longer stops the run, so `gdarch baseline` must warn on
/// it, or it would record the violation the typo meant to hide.
#[test]
fn an_update_returns_the_warnings_of_the_run() {
    let dir = copy("warnings");
    let script = fs::read_to_string(dir.join("hub.gd")).unwrap();
    fs::write(
        dir.join("hub.gd"),
        format!("{script}# gdarch:allow no-such-rule -- a typo\n"),
    )
    .unwrap();
    let change = update_baseline(&dir, None, BaselineUpdate::Rewrite).unwrap();
    let warnings: Vec<String> = change.warnings.iter().map(ToString::to_string).collect();
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("unknown rule `no-such-rule`")),
        "{warnings:?}"
    );
}
