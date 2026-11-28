//! Renders the CLI reference from the binary's help, checks that each
//! violation's `docs_url` names a committed rule page, and checks the title
//! page's sample output against a fixture run.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift tests read the committed docs pages and write the CLI reference"
)]

use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use insta_cmd::get_cargo_bin;

/// The help `gdarch <args> --help` prints, without color.
fn help(args: &[&str]) -> String {
    let output = Command::new(get_cargo_bin("gdarch"))
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    plain(&output.stdout)
}

/// `stdout` as text with any color escapes removed.
fn plain(stdout: &[u8]) -> String {
    anstream::adapter::strip_str(std::str::from_utf8(stdout).unwrap()).to_string()
}

/// The commands `help` lists under `Commands:`, without `help` itself.
fn commands(help: &str) -> Vec<String> {
    let lines = help.lines().skip_while(|line| *line != "Commands:").skip(1);
    lines
        .take_while(|line| !line.is_empty())
        .filter_map(|line| line.split_whitespace().next())
        .filter(|command| *command != "help")
        .map(String::from)
        .collect()
}

/// The CLI reference: the top-level help, then each command's.
fn cli_page() -> String {
    let top = help(&[]);
    let mut page = format!(
        "---\nicon: lucide/terminal\n---\n\n# :lucide-terminal: Command line\n\nEach section is what `--help` prints.\n\n## `gdarch`\n\n```text\n{top}```\n"
    );
    for command in commands(&top) {
        let _ = write!(
            page,
            "\n## `gdarch {command}`\n\n```text\n{}```\n",
            help(&[&command])
        );
    }
    page
}

#[test]
fn the_committed_cli_reference_matches_the_help() {
    let page = cli_page();
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/src/cli.md");
    if std::env::var_os("GDARCH_UPDATE_DOCS").is_some() {
        std::fs::write(&path, page).unwrap();
    } else {
        let committed = std::fs::read_to_string(&path).unwrap_or_default();
        assert_eq!(
            committed, page,
            "run `just generate` to rewrite docs/src/cli.md"
        );
    }
}

#[test]
fn each_docs_url_names_a_committed_rule_page() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let output = Command::new(get_cargo_bin("gdarch"))
        .args([
            "check",
            "tests/fixtures/dependency-cycle",
            "--format",
            "json",
        ])
        .current_dir(root)
        .output()
        .unwrap();
    let document: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let violations = document["violations"].as_array().unwrap();
    assert!(!violations.is_empty(), "the fixture has a tangle");
    for violation in violations {
        let url = violation["docs_url"].as_str().unwrap();
        let page = url
            .strip_prefix("https://tekrop.github.io/gdarch/")
            .and_then(|page| page.strip_suffix(".html"))
            .unwrap_or_else(|| panic!("{url} is no page of the docs site"));
        let file = root.join("docs/src").join(format!("{page}.md"));
        assert!(file.exists(), "{url} has no page at {}", file.display());
    }
}

/// `output` with the run time on its `Checked` line replaced by `[TIME]`,
/// since it changes from run to run.
fn without_time(output: &str) -> String {
    let mut masked = String::new();
    for line in output.lines() {
        match line.split_once(" in ") {
            Some((head, tail)) if line.starts_with("Checked") => {
                let rest = tail.split_once('s').map_or("", |(_, rest)| rest);
                let _ = writeln!(masked, "{head} in [TIME]{rest}");
            }
            _ => {
                let _ = writeln!(masked, "{line}");
            }
        }
    }
    masked
}

#[test]
fn without_time_masks_only_the_run_time() {
    assert_eq!(
        without_time("a.gd: in 2s\nChecked 2 files (2 gd) in 0.12s, 1 unresolved\n"),
        "a.gd: in 2s\nChecked 2 files (2 gd) in [TIME], 1 unresolved\n"
    );
}

#[test]
fn the_title_page_sample_matches_a_fixture_run() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let page = std::fs::read_to_string(root.join("docs/src/index.md")).unwrap();
    let (_, sample) = page
        .split_once("```console\n$ ")
        .expect("index.md has a sample run");
    let (sample, _) = sample.split_once("```").unwrap();
    let (command, shown) = sample.split_once('\n').unwrap();
    let args = command
        .strip_prefix("gdarch ")
        .unwrap_or_else(|| panic!("the sample runs {command:?}, not gdarch"));
    let output = Command::new(get_cargo_bin("gdarch"))
        .args(args.split_whitespace())
        .current_dir(root.join("tests/fixtures/dependency-cycle"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(
        without_time(shown),
        without_time(&plain(&output.stdout)),
        "update the sample in docs/src/index.md"
    );
}
