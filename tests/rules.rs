//! Runs `check` on each rule's fixture project and snapshots the `concise` output.
mod common;

use std::path::Path;

fn concise(fixture: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(fixture);
    let outcome = gdarch::check(&root, None, &[]).unwrap().to_string();
    anstream::adapter::strip_str(&outcome).to_string()
}

#[test]
fn dependency_cycle() {
    insta::with_settings!({ filters => vec![common::TIME] }, {
        insta::assert_snapshot!(concise("dependency-cycle"));
    });
}
