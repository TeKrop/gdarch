//! Checks gdarch on real projects (SPEC.md §14). The tests are `#[ignore]`, so
//! `just test` and CI skip them. `just test-corpora` clones material-maker and
//! Pixelorama into `.corpora/` and runs them. teklondike is private, so its test
//! runs only when `GDARCH_TEKLONDIKE` names a checkout of `5fd4750` that holds
//! its `gdarch.toml`.
use std::env;
use std::path::Path;
use std::process::Command;

use insta_cmd::get_cargo_bin;

/// The `concise` output of `gdarch check` run inside `dir`.
fn check(dir: &Path) -> String {
    let out = Command::new(get_cargo_bin("gdarch"))
        .args(["check", "--format", "concise"])
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("gdarch failed to run in {}: {e}", dir.display()));
    // 0 is clean and 1 holds violations, which the corpora have; anything else is a failure.
    assert!(
        matches!(out.status.code(), Some(0 | 1)),
        "gdarch exited with {:?} in {}: {}",
        out.status.code(),
        dir.display(),
        String::from_utf8_lossy(&out.stderr),
    );
    String::from_utf8(out.stdout).expect("gdarch printed non-UTF-8")
}

/// The `concise` output of `gdarch check` on a public corpus cloned by `just corpora`.
fn check_corpus(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(".corpora")
        .join(name);
    assert!(dir.is_dir(), "run `just corpora` to clone {name}");
    check(&dir)
}

/// The sorted sizes of the `rule` tangles, read from `N <unit> depend on each other`.
fn tangles(output: &str, rule: &str, unit: &str) -> Vec<usize> {
    let head = format!("error[{rule}] ");
    let tail = format!(" {unit} depend");
    let mut sizes: Vec<usize> = output
        .lines()
        .filter_map(|line| line.split_once(&head)?.1.split_once(&tail))
        .map(|(count, _)| count.parse().expect("tangle size is a number"))
        .collect();
    assert!(!sizes.is_empty(), "no {rule} lines in output");
    sizes.sort_unstable();
    sizes
}

#[test]
#[ignore = "needs `just corpora`"]
fn material_maker() {
    let out = check_corpus("material-maker");
    assert_eq!(tangles(&out, "dependency-cycle", "files"), [3, 3, 3, 4]);
    assert_eq!(tangles(&out, "folder-cycle", "folder groups"), [2, 4, 7]);
}

#[test]
#[ignore = "needs `just corpora`"]
fn pixelorama() {
    let out = check_corpus("pixelorama");
    assert_eq!(tangles(&out, "dependency-cycle", "files"), [2, 2, 4, 26]);
    assert_eq!(tangles(&out, "folder-cycle", "folder groups"), [3, 7, 12]);
}

#[test]
#[ignore = "private corpus: set GDARCH_TEKLONDIKE"]
fn teklondike() {
    let path =
        env::var("GDARCH_TEKLONDIKE").expect("GDARCH_TEKLONDIKE names a checkout of 5fd4750");
    let out = check(Path::new(&path));
    assert_eq!(tangles(&out, "folder-cycle", "folder groups"), [3, 14]);
    for (rule, site) in [
        ("editable-children", "app/menu/play_page.tscn:"),
        ("editable-children", "app/menu/patch_notes_popup.tscn:"),
        ("editable-children", "app/pause_popup/pause_popup.tscn:"),
        ("editable-children", "app/menu/alert.tscn:"),
        ("upward-node-access", "app/ui/motes.gd:5:"),
        ("upward-node-access", "app/magik/fx/ward_break_fx.gd:50:"),
        ("foreign-node-access", "app/menu/alert.gd:45:"),
        ("foreign-node-access", "app/menu/alert.gd:142:"),
        ("foreign-node-access", "app/menu/leaderboard_page.gd:130:"),
        ("foreign-node-access", "app/menu/leaderboard_page.gd:131:"),
        ("foreign-node-access", "app/menu/leaderboard_page.gd:202:"),
        ("foreign-node-access", "app/card/card_flight.gd:141:"),
    ] {
        let tag = format!("[{rule}]");
        let flagged = out.lines().any(|l| l.contains(site) && l.contains(&tag));
        assert!(flagged, "{rule} should flag {site}");
    }
    for site in ["app/pile/pile.gd:129:", "app/game/card_dealer.gd:139:"] {
        assert!(!out.contains(site), "{site} should pass");
    }
}
