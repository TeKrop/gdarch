//! The `gdarch` command line: parses arguments, calls the library, and sets
//! the exit code.
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Parser)]
#[command(
    version,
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
    Check {
        /// Files and folders to report on. The whole project is still analyzed.
        paths: Vec<PathBuf>,
        /// The config file to use instead of `gdarch.toml`.
        #[arg(long)]
        config: Option<PathBuf>,
        /// How to write the violations.
        #[arg(long, value_enum, default_value_t = Format::Concise)]
        format: Format,
    },
    /// Write a starter `gdarch.toml` next to `project.godot`.
    Init {
        /// A path inside the project.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
    /// List the built-in rules, or print one rule's page.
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
            Format::Full => Self::Full,
            Format::Github => Self::Github,
            Format::Json => Self::Json,
        }
    }
}

/// Prints the warnings, the parse warnings and the outcome, and fails if any
/// violation is an error.
fn report(outcome: &gdarch::Outcome, format: gdarch::Format) -> ExitCode {
    for warning in outcome.warnings.iter().chain(&outcome.parse_warnings) {
        let _ = writeln!(anstream::stderr(), "{}", gdarch::warning_line(warning));
    }
    // A closed stdout leaves nothing to write to. anstream drops color off a terminal.
    let _ = write!(anstream::stdout(), "{}", outcome.display(format));
    if outcome.summary.errors > 0 {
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
        } => {
            let root = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
            match gdarch::check(&root, config.as_deref(), &paths) {
                Ok(outcome) => report(&outcome, format.into()),
                Err(error) => fail(&error),
            }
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

/// Prints `error` on stderr and returns exit code 2.
fn fail(error: &gdarch::Error) -> ExitCode {
    let _ = writeln!(anstream::stderr(), "{}", gdarch::error_line(error));
    ExitCode::from(2)
}
