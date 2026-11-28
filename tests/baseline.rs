//! Runs `update_baseline` and `gdarch baseline` on copies of the baseline
//! fixture (SPEC.md §9.6), so the committed file never changes.
#![expect(
    clippy::disallowed_methods,
    reason = "the tests copy fixtures and read the baselines they write"
)]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use gdarch::{BaselineChange, BaselineUpdate, update_baseline};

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
        (0, 2, 2, 3)
    );
    insta::assert_snapshot!(baseline(&dir));
    let outcome = gdarch::check(&dir, None, &[]).unwrap();
    assert!(outcome.failed(), "the new violations still fail");
    assert_eq!(outcome.summary.baselined, 3);
}

#[test]
fn a_rerun_with_no_change_writes_the_same_bytes() {
    let dir = copy("rerun");
    update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    let first = baseline(&dir);
    let change = update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    assert_eq!(change, BaselineChange::default());
    assert_eq!(baseline(&dir), first);
}

#[test]
fn add_records_new_and_grown_violations() {
    let dir = copy("add");
    let change = update_baseline(&dir, None, BaselineUpdate::Add).unwrap();
    assert_eq!((change.added, change.not_added), (2, 0));
    insta::assert_snapshot!(baseline(&dir));
    let outcome = gdarch::check(&dir, None, &[]).unwrap();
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
            "unknown field `more`",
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
        assert!(error.to_string().contains(expected), "{error}");
        assert_eq!(baseline(&dir), text, "the file stays as it is");
        assert!(gdarch::check(&dir, None, &[]).is_err());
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
    2 entries removed, 2 lowered, 3 new violations not added. Run `gdarch baseline --add` to add them.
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
    let outcome = gdarch::check(&dir, None, &[]).unwrap();
    assert_eq!(outcome.summary.baselined, 3);
    assert_eq!(outcome.summary.warnings, 3);
}
