//! Checks that each CLI page shows its command's help, that each
//! violation's `docs_url` names a committed rule page, and checks the title
//! page's sample output against a fixture run.
#![expect(
    clippy::disallowed_methods,
    reason = "the drift tests read the committed docs pages"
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
    let help = plain(&output.stdout);
    // clap's `wrap_help` feature is off, so the help strings in `main.rs` set the width.
    // The docs terminal wraps a line past 80 columns in the middle.
    for line in help.lines() {
        assert!(line.chars().count() <= 80, "shorten this help line: {line}");
    }
    help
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

/// `text` without the spaces that end its lines, which the pages leave out.
fn trimmed(text: &str) -> String {
    let mut trimmed = String::new();
    for line in text.lines() {
        let _ = writeln!(trimmed, "{}", line.trim_end());
    }
    trimmed
}

/// The help block that the page `name` under `docs/src/cli` shows, after `$ gdarch <args> --help`.
fn shown_help(name: &str, args: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("docs/src/cli/{name}.md"));
    let page = std::fs::read_to_string(&path).unwrap();
    let start = format!("```console\n$ gdarch {args}--help\n");
    let (_, rest) = page
        .split_once(&start)
        .unwrap_or_else(|| panic!("{name}.md has no `{start}` block"));
    let (block, _) = rest
        .split_once("```")
        .unwrap_or_else(|| panic!("{name}.md's help block has no closing fence"));
    block.to_string()
}

#[test]
fn each_cli_page_shows_the_help_of_its_command() {
    let top = help(&[]);
    assert_eq!(
        shown_help("index", ""),
        trimmed(&top),
        "update cli/index.md"
    );
    let commands = commands(&top);
    assert!(!commands.is_empty(), "the top-level help lists commands");
    for command in commands {
        assert_eq!(
            shown_help(&command, &format!("{command} ")),
            trimmed(&help(&[&command])),
            "update docs/src/cli/{command}.md"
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

/// The first `markdown` fenced block in the file at `path`, relative to the crate root.
fn markdown_block(path: &str) -> String {
    let text = std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap();
    let (_, rest) = text
        .split_once("```markdown\n")
        .unwrap_or_else(|| panic!("{path} has no markdown block"));
    let (block, _) = rest
        .split_once("\n```\n")
        .unwrap_or_else(|| panic!("{path}'s markdown block has no closing fence"));
    block.to_string()
}

#[test]
fn the_readme_shows_the_agents_snippet_of_the_ai_agents_page() {
    assert_eq!(
        markdown_block("README.md"),
        markdown_block("docs/src/agents.md"),
        "copy the AGENTS.md snippet of docs/src/agents.md into README.md"
    );
}

/// Whether `c` ends a version token: a path separator, a fragment, or the
/// character that closes the link in Markdown, Rust or a quoted string.
fn is_link_end(c: char) -> bool {
    matches!(c, '/' | '#' | '?' | ')' | '>' | '"' | '`') || c.is_whitespace()
}

/// Each version token in `text` after `marker`, up to the next `/`: the `4.7`
/// of `docs.godotengine.org/en/4.7/`, or the `4.7-stable` of a source link.
fn link_versions<'text>(text: &'text str, marker: &str) -> Vec<&'text str> {
    text.match_indices(marker)
        .filter_map(|(at, _)| text[at + marker.len()..].split(is_link_end).next())
        .collect()
}

/// The text files under `dir` and its subfolders, as path and contents.
fn texts_under(dir: &Path) -> Vec<(String, String)> {
    let mut texts = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            texts.extend(texts_under(&path));
        } else if let Ok(text) = std::fs::read_to_string(&path) {
            texts.push((path.display().to_string(), text));
        }
    }
    texts
}

#[test]
fn godot_links_point_at_the_link_version() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let link = gdarch::GodotVersion::LINK_VERSION.as_str();
    let mut texts = texts_under(&root.join("src"));
    texts.extend(texts_under(&root.join("docs/src")));
    texts.push((
        "SPEC.md".to_string(),
        std::fs::read_to_string(root.join("SPEC.md")).unwrap(),
    ));
    let stable = format!("{link}-stable");
    let mut wrong = Vec::new();
    for (path, text) in &texts {
        let docs = link_versions(text, "docs.godotengine.org/en/");
        let tags = link_versions(text, "godotengine/godot/blob/");
        wrong.extend(
            docs.iter()
                .filter(|&&version| version != link)
                .map(|version| format!("{path}: docs link at {version}, not {link}")),
        );
        wrong.extend(
            tags.iter()
                .filter(|&&tag| tag != stable)
                .map(|tag| format!("{path}: source link at {tag}, not {stable}")),
        );
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn link_versions_reads_the_version_after_the_marker() {
    let text = "[a](https://docs.godotengine.org/en/stable/x.html) \
                https://docs.godotengine.org/en/4.7/y https://github.com/godotengine/godot/blob/4.8-rc2/z.cpp#L1";
    assert_eq!(
        link_versions(text, "docs.godotengine.org/en/"),
        ["stable", "4.7"]
    );
    assert_eq!(link_versions(text, "godotengine/godot/blob/"), ["4.8-rc2"]);
    let ends = "(https://docs.godotengine.org/en/4.7) godotengine/godot/blob/4.7-stable#L1 docs.godotengine.org/en/4.7?a=b";
    assert_eq!(
        link_versions(ends, "docs.godotengine.org/en/"),
        ["4.7", "4.7"]
    );
    assert_eq!(
        link_versions(ends, "godotengine/godot/blob/"),
        ["4.7-stable"]
    );
}
