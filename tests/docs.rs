//! Renders the CLI reference from the binary's help and checks that each
//! violation's `docs_url` names a committed rule page.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift test reads and writes the committed CLI reference"
)]

use std::fmt::Write;
use std::path::Path;
use std::process::Command;

use insta_cmd::get_cargo_bin;

/// The help `gdarch <args> --help` prints, with no color.
fn help(args: &[&str]) -> String {
    let mut cmd = Command::new(get_cargo_bin("gdarch"));
    for var in ["CLICOLOR", "CLICOLOR_FORCE", "TERM"] {
        cmd.env_remove(var);
    }
    let output = cmd
        .env("NO_COLOR", "1")
        .args(args)
        .arg("--help")
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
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
        "# Command line\n\nEach section is what `--help` prints.\n\n## `gdarch`\n\n```text\n{top}```\n"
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
