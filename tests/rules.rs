//! Runs `check` on each rule's fixture project and snapshots the `concise` output.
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
    // Masks the run time in the summary.
    insta::with_settings!({ filters => vec![(r" in \d+\.\d+s", " in [TIME]")] }, {
        insta::assert_snapshot!(concise("dependency-cycle"));
    });
}
