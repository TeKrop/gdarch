//! Runs the `gdarch` binary on fixture projects and snapshots its output and
//! exit code.
use std::process::Command;

use insta_cmd::{assert_cmd_snapshot, get_cargo_bin};

fn gdarch() -> Command {
    let mut cmd = Command::new(get_cargo_bin("gdarch"));
    // A relative fixture path keeps the snapshot the same on every machine.
    cmd.current_dir(env!("CARGO_MANIFEST_DIR"));
    cmd
}

#[test]
fn check_on_a_minimal_project_prints_an_empty_summary() {
    assert_cmd_snapshot!(gdarch().args(["check", "tests/fixtures/minimal"]));
}

#[test]
fn check_exits_1_on_an_error() {
    assert_cmd_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle"]));
}

#[test]
fn check_finds_the_project_from_a_subfolder() {
    assert_cmd_snapshot!(gdarch().args(["check", "tests/fixtures/dependency-cycle/game"]));
}

#[test]
fn check_exits_2_on_a_missing_path() {
    assert_cmd_snapshot!(gdarch().args(["check", "tests/fixtures/missing"]));
}

#[test]
fn check_exits_2_outside_a_project() {
    // src holds no project.godot, and neither should any folder above the repo.
    assert_cmd_snapshot!(gdarch().args(["check", "src"]));
}

#[test]
fn check_exits_2_on_paths_in_two_projects() {
    assert_cmd_snapshot!(gdarch().args([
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
    assert_cmd_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--config",
        "tests/fixtures/config/warn.toml"
    ]));
}

#[test]
fn check_exits_2_on_a_config_error() {
    assert_cmd_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/dependency-cycle",
        "--config",
        "tests/fixtures/config/unknown-key.toml"
    ]));
}

#[test]
fn check_prints_config_warnings_on_stderr() {
    assert_cmd_snapshot!(gdarch().args([
        "check",
        "tests/fixtures/minimal",
        "--config",
        "tests/fixtures/config/exclude.toml"
    ]));
}

#[test]
fn init_refuses_to_overwrite_and_exits_2() {
    // init names the file by its absolute path.
    let filters = vec![(r"\S*configured[/\\]gdarch.toml", "[CONFIGURED]/gdarch.toml")];
    insta::with_settings!({ filters => filters }, {
        assert_cmd_snapshot!(gdarch().args(["init", "tests/fixtures/configured"]));
    });
}
