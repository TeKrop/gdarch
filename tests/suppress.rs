//! Runs `check` on a project with inline allows and per-rule `exclude`
//! (SPEC.md §8) and snapshots what it reports.
mod common;

use std::path::{Path, PathBuf};

use common::TIME;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// `check` on the project that holds `root` with the config file `config`.
fn check_config(root: &Path, config: PathBuf) -> Result<gdarch::Outcome, gdarch::Error> {
    let mut options = gdarch::CheckOptions::default();
    options.config = Some(config);
    gdarch::check(root, &options)
}

/// The warnings, then the regular report, of `check` on the fixture with `focus`.
fn report(focus: &[&str]) -> String {
    let root = fixture("suppress");
    let mut options = gdarch::CheckOptions::default();
    options.focus = focus.iter().map(|path| root.join(path)).collect();
    let outcome = gdarch::check(&root, &options).unwrap();
    let warnings = outcome.warnings.iter().map(|w| format!("warning: {w}"));
    let lines: Vec<String> = warnings
        .chain([anstream::adapter::strip_str(&outcome.to_string()).to_string()])
        .collect();
    lines
        .join("\n")
        // `check` canonicalizes the root, which gives a `\\?\` path on Windows.
        .replace(
            &root.canonicalize().unwrap().display().to_string(),
            "[ROOT]",
        )
        .replace("[ROOT]\\", "[ROOT]/")
}

/// Each allow placement, the `exclude` of a tangle, the engine order and
/// the silence of an off rule.
#[test]
fn allows_and_excludes_hide_what_they_cover_and_warn_when_they_hide_nothing() {
    insta::with_settings!({ filters => vec![TIME] }, {
        insta::assert_snapshot!(report(&[]));
    });
}

/// An unused allow outside the focus, and an `exclude` entry that matches no
/// file inside it, give no warning.
#[test]
fn unused_suppression_warnings_follow_the_focus() {
    let report = report(&["loud.gd"]);
    assert!(report.contains("loud.gd:3:"), "{report}");
    assert!(!report.contains("wiring.gd"), "{report}");
    assert!(!report.contains("excluded/e.gd"), "{report}");
    assert!(!report.contains("`magik`"), "{report}");
}

#[test]
fn an_allow_naming_an_unknown_rule_warns_at_the_id_and_the_check_goes_on() {
    let outcome =
        gdarch::check(&fixture("suppress-error"), &gdarch::CheckOptions::default()).unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    assert_eq!(
        warnings,
        ["bad.gd:3:36: unknown rule `no-such-rule` in `gdarch:allow`"]
    );
}

/// An off rule's allows and `exclude` hide nothing, and only the `exclude`
/// setting warns, as any setting on an off rule does (SPEC.md §7.10, §8.3).
#[test]
fn an_off_rule_gives_no_unused_suppression_warning() {
    let config = fixture("config").join("suppress-off.toml");
    let outcome = check_config(&fixture("suppress"), config).unwrap();
    let warnings: Vec<String> = outcome.warnings.iter().map(ToString::to_string).collect();
    let warnings = warnings.join("\n");
    assert!(
        warnings.contains("`no-print` is off, so its settings do nothing"),
        "{warnings}"
    );
    assert!(!warnings.contains("no-print` covers"), "{warnings}");
}
