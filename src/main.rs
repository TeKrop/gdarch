//! The `gdarch` command line: parses arguments, calls the library, and sets
//! the exit code.
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::builder::Styles;
use clap::{Parser, Subcommand, ValueEnum};

/// The help screens' styles, from the palette of gdarch's reports.
const STYLES: Styles = Styles::styled()
    .header(gdarch::HEADING)
    .usage(gdarch::HEADING)
    .literal(gdarch::LITERAL)
    .placeholder(gdarch::PLACEHOLDER);

#[derive(Parser)]
#[command(
    version,
    styles = STYLES,
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Print the version of the `--format json` document's schema.
    #[arg(long, exclusive = true)]
    schema_version: bool,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Check a project's architecture.
    #[command(after_long_help = long_help(
        "Analyzes the whole project, then reports the violations that touch the given\npaths, or every violation with no path. Exits 1 when a violation is an error,\nand 2 when the check can't run.",
        &[
            ("gdarch check", "Check the project in the current folder"),
            ("gdarch check scenes/player.gd", "Report only what touches one file"),
            ("gdarch check --format github", "Write GitHub Actions annotations"),
        ],
    ))]
    Check {
        /// Files and folders to report on. The whole project is still analyzed.
        paths: Vec<PathBuf>,
        /// The config file to use instead of `gdarch.toml`.
        #[arg(long)]
        config: Option<PathBuf>,
        /// How to write the violations.
        #[arg(long, value_enum, default_value_t = Format::Regular)]
        format: Format,
    },
    /// Record the project's violations in `gdarch-baseline.json`.
    #[command(after_long_help = long_help(
        "Writes `gdarch-baseline.json` next to the config file, or next to `project.godot`.\nWith no file yet, it records every violation. With a file, it drops stale entries\nand lowers counts and values, and only `--add` records new violations.",
        &[
            ("gdarch baseline", "Record today's violations, or shrink the baseline"),
            ("gdarch baseline --add", "Also record the new violations"),
        ],
    ))]
    Baseline {
        /// A path inside the project.
        #[arg(default_value = ".")]
        path: PathBuf,
        /// The config file to use instead of `gdarch.toml`. The baseline sits next to it.
        #[arg(long)]
        config: Option<PathBuf>,
        /// Also record the violations the baseline doesn't hold yet.
        #[arg(long)]
        add: bool,
    },
    /// Write a starter `gdarch.toml` next to `project.godot`.
    #[command(after_long_help = long_help(
        "Writes `gdarch.toml` with `preset = \"recommended\"` next to the `project.godot`\nthat PATH is in. It never overwrites an existing file.",
        &[
            ("gdarch init", "Write the config of the project in the current folder"),
            ("gdarch init ../my-game", "Write the config of another project"),
        ],
    ))]
    Init {
        /// A path inside the project.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// List the built-in rules, or print one rule's page.
    #[command(after_long_help = rule_help())]
    Rule {
        /// The rule to print, such as `dependency-cycle`.
        id: Option<String>,
    },
}

/// The `--format` values. The library's `Format` stays free of clap.
#[derive(Clone, Copy, ValueEnum)]
enum Format {
    /// One line per violation.
    Concise,
    /// Each violation, then its related lines indented below.
    Regular,
    /// Snippets with carets, and every dependency inside a tangle.
    Full,
    /// GitHub Actions annotations.
    Github,
    /// One versioned document, with baselined violations kept.
    Json,
}

impl From<Format> for gdarch::Format {
    fn from(format: Format) -> Self {
        match format {
            Format::Concise => Self::Concise,
            Format::Regular => Self::Regular,
            Format::Full => Self::Full,
            Format::Github => Self::Github,
            Format::Json => Self::Json,
        }
    }
}

/// The text after a command's `--help`: `description`, then each example
/// command with what it does, the commands aligned.
fn long_help(description: &str, examples: &[(&str, &str)]) -> String {
    let width = examples
        .iter()
        .map(|(command, _)| command.len())
        .max()
        .unwrap_or(0);
    let mut help = format!(
        "{description}\n\n{}",
        gdarch::paint(gdarch::HEADING, "Examples:")
    );
    for (command, what) in examples {
        // Pad before painting, since the escapes take no columns.
        let padding = width - command.len();
        let _ = write!(
            help,
            "\n  {}{:padding$}  {what}",
            gdarch::paint(gdarch::LITERAL, command),
            ""
        );
    }
    help
}

/// `rule`'s long help, which ends with the list `gdarch rule` prints.
fn rule_help() -> String {
    let examples = long_help(
        "Reads no project and no config, so the list holds only the built-in rules.",
        &[
            ("gdarch rule", "List the built-in rules"),
            ("gdarch rule dependency-cycle", "Print the page of one rule"),
        ],
    );
    // The list can't fail: only an unknown ID does.
    let list = gdarch::rule_docs(None).unwrap_or_default();
    let mut help = format!(
        "{examples}\n\n{}",
        gdarch::paint(gdarch::HEADING, "Built-in rules:")
    );
    for line in list.lines() {
        let _ = write!(help, "\n  {line}");
    }
    help
}

/// Prints the warnings, the parse warnings and the outcome, and fails if any
/// violation is an error.
fn report(outcome: &gdarch::Outcome, format: gdarch::Format) -> ExitCode {
    for warning in outcome.warnings.iter().chain(&outcome.parse_warnings) {
        let _ = writeln!(anstream::stderr(), "{}", gdarch::warning_line(warning));
    }
    // A closed stdout leaves nothing to write to. anstream drops color off a terminal.
    let _ = write!(anstream::stdout(), "{}", outcome.display(format));
    if outcome.failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        // clap prints help for a bare `gdarch`, so only `--schema-version` gets here.
        let _ = writeln!(anstream::stdout(), "{}", gdarch::SCHEMA_VERSION);
        return ExitCode::SUCCESS;
    };
    match command {
        Command::Check {
            paths,
            config,
            format,
        } => check(&paths, config.as_deref(), format.into()),
        Command::Baseline { path, config, add } => {
            let update = if add {
                gdarch::BaselineUpdate::Add
            } else {
                gdarch::BaselineUpdate::Rewrite
            };
            baseline(&path, config.as_deref(), update)
        }
        Command::Init { path } => match gdarch::init_config(&path) {
            Ok(()) => {
                let message = "gdarch.toml. Run `gdarch baseline` to record the violations the project has today.";
                let _ = writeln!(
                    anstream::stdout(),
                    "{}",
                    gdarch::status_line("Wrote", message)
                );
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        },
        Command::Rule { id } => match gdarch::rule_docs(id.as_deref()) {
            Ok(docs) => {
                let _ = write!(anstream::stdout(), "{docs}");
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        },
    }
}

/// Runs `gdarch check` on `paths`, the first locating the project, or on the
/// current folder.
fn check(paths: &[PathBuf], config: Option<&Path>, format: gdarch::Format) -> ExitCode {
    let root = paths.first().map_or(Path::new("."), PathBuf::as_path);
    match gdarch::check(root, config, paths) {
        Ok(outcome) => report(&outcome, format),
        Err(error) => fail(&error),
    }
}

/// Runs `gdarch baseline` on the project that holds `path`.
fn baseline(path: &Path, config: Option<&Path>, update: gdarch::BaselineUpdate) -> ExitCode {
    match gdarch::update_baseline(path, config, update) {
        Ok(change) => baseline_written(change),
        Err(error) => fail(&error),
    }
}

/// Prints on stderr what `gdarch baseline` changed, with a hint to use
/// `--add` when it left new violations out, and returns exit code 0.
fn baseline_written(change: gdarch::BaselineChange) -> ExitCode {
    let mut stderr = anstream::stderr();
    if change.not_added > 0 {
        let summary = format!(
            "{} removed, {} lowered, {} not added. Run `gdarch baseline --add` to add them.",
            counted(change.removed, "entry", "entries"),
            change.lowered,
            counted(change.not_added, "new violation", "new violations"),
        );
        let _ = writeln!(stderr, "{summary}");
    }
    let status = format!(
        "gdarch-baseline.json: +{} added, -{} removed",
        change.added, change.removed
    );
    let _ = writeln!(stderr, "{}", gdarch::status_line("Wrote", &status));
    ExitCode::SUCCESS
}

/// `count` and `one`, or `many` unless `count` is 1.
fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// Prints `error` on stderr and returns exit code 2.
fn fail(error: &gdarch::Error) -> ExitCode {
    let _ = writeln!(anstream::stderr(), "{}", gdarch::error_line(error));
    ExitCode::from(2)
}
