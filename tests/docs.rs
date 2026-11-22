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

/// The help `gdarch <args> --help` prints, in color.
fn help(args: &[&str]) -> String {
    let mut cmd = Command::new(get_cargo_bin("gdarch"));
    for var in ["CLICOLOR", "NO_COLOR", "TERM"] {
        cmd.env_remove(var);
    }
    let output = cmd
        .env("CLICOLOR_FORCE", "1")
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

/// `help` as the inside of a `<pre>`: `&`, `<` and `>` escaped, and each
/// styled run in a `<span>` whose class `gdarch.css` colors.
fn to_html(help: &str) -> String {
    let mut segments = help.split("\x1b[");
    let mut html = escape(segments.next().unwrap_or_default());
    // The escapes since the last reset, which together render one style.
    let mut style = String::new();
    for segment in segments {
        let (code, text) = segment
            .split_once('m')
            .unwrap_or_else(|| panic!("an escape that isn't SGR: {segment:?}"));
        if code == "0" {
            style.clear();
        } else {
            let _ = write!(style, "\x1b[{code}m");
        }
        if text.is_empty() {
            continue;
        }
        match span_class(&style) {
            Some(class) => {
                let _ = write!(html, "<span class=\"{class}\">{}</span>", escape(text));
            }
            None => html.push_str(&escape(text)),
        }
    }
    html
}

/// The class of the help or check style that the escapes `style` render, or
/// `None` for no style. Panics on a style outside the palette, so a new style
/// fails the drift test instead of losing its color on the site.
fn span_class(style: &str) -> Option<&'static str> {
    if style.is_empty() {
        return None;
    }
    let classes = [
        (gdarch::HEADING, "heading"),
        (gdarch::LITERAL, "literal"),
        (gdarch::PLACEHOLDER, "placeholder"),
    ];
    // The check output's own styles, which the crate keeps private.
    let check = [
        ("\x1b[1m", "path"),
        ("\x1b[2m", "dim"),
        ("\x1b[33m", "caution"),
        ("\x1b[1m\x1b[91m", "error"),
    ];
    let class = classes
        .iter()
        .map(|&(palette, class)| (palette.to_string(), class))
        .chain(check.map(|(escapes, class)| (escapes.to_string(), class)))
        .find(|(escapes, _)| escapes == style)
        .map(|(_, class)| class);
    Some(class.unwrap_or_else(|| {
        panic!("no class for the style {style:?}: add one here and in gdarch.css")
    }))
}

/// `text` with `&`, `<` and `>` escaped for HTML.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The CLI reference: the top-level help, then each command's.
fn cli_page() -> String {
    let top = help(&[]);
    let mut page = format!(
        "# 💻 Command line\n\nEach section is what `--help` prints.\n\n## `gdarch`\n\n<pre class=\"help\">{}</pre>\n",
        to_html(&top)
    );
    let plain = anstream::adapter::strip_str(&top).to_string();
    for command in commands(&plain) {
        let _ = write!(
            page,
            "\n## `gdarch {command}`\n\n<pre class=\"help\">{}</pre>\n",
            to_html(&help(&[&command]))
        );
    }
    page
}

#[test]
fn to_html_escapes_the_text_and_wraps_each_styled_run() {
    let help =
        "\x1b[1m\x1b[32mUsage:\x1b[0m \x1b[1m\x1b[36mgdarch\x1b[0m \x1b[36m<PATH>\x1b[0m & more\n";
    assert_eq!(
        to_html(help),
        "<span class=\"heading\">Usage:</span> <span class=\"literal\">gdarch</span> \
         <span class=\"placeholder\">&lt;PATH&gt;</span> &amp; more\n"
    );
}

#[test]
#[should_panic(expected = "no class for the style")]
fn to_html_rejects_a_style_outside_the_help_palette() {
    to_html("\x1b[31mred\x1b[0m");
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
            // `contains`, since a colored `Checked` starts with its `<span>`.
            Some((head, tail)) if line.contains("Checked") => {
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
    let page = std::fs::read_to_string(root.join("docs/src/introduction.md")).unwrap();
    let (_, sample) = page
        .split_once("<pre class=\"help\">$ ")
        .expect("introduction.md has a sample run");
    let (sample, _) = sample.split_once("</pre>").unwrap();
    let (command, shown) = sample.split_once('\n').unwrap();
    let args = command
        .strip_prefix("gdarch ")
        .unwrap_or_else(|| panic!("the sample runs {command:?}, not gdarch"));
    let mut cmd = Command::new(get_cargo_bin("gdarch"));
    for var in ["NO_COLOR", "CLICOLOR", "TERM"] {
        cmd.env_remove(var);
    }
    let output = cmd
        .env("CLICOLOR_FORCE", "1")
        .args(args.split_whitespace())
        .current_dir(root.join("tests/fixtures/dependency-cycle"))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        without_time(shown),
        without_time(&to_html(&stdout)),
        "update the sample in docs/src/introduction.md"
    );
}
