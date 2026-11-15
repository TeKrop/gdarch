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
