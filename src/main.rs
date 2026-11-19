//! The `gdarch` command line: parses arguments, calls the library, and sets
//! the exit code.
use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version, arg_required_else_help = true)]
struct Cli {
    #[command(subcommand)]
    command: Command,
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
    },
    /// Write a starter `gdarch.toml` next to `project.godot`.
    Init {
        /// A path inside the project.
        #[arg(default_value = ".")]
        path: PathBuf,
    },
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check { paths, config } => {
            let root = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
            match gdarch::check(&root, config.as_deref(), &paths) {
                Ok(outcome) => {
                    for warning in &outcome.warnings {
                        let _ = writeln!(io::stderr(), "warning: {warning}");
                    }
                    // A closed stdout leaves nothing to write to.
                    let _ = writeln!(io::stdout(), "{outcome}");
                    if outcome.summary.errors > 0 {
                        ExitCode::FAILURE
                    } else {
                        ExitCode::SUCCESS
                    }
                }
                Err(error) => fail(&error),
            }
        }
        Command::Init { path } => match gdarch::init_config(&path) {
            Ok(()) => {
                let _ = writeln!(
                    io::stdout(),
                    "Wrote gdarch.toml. Run `gdarch baseline` to record the violations the project has today."
                );
                ExitCode::SUCCESS
            }
            Err(error) => fail(&error),
        },
    }
}

/// Prints `error` on stderr and returns exit code 2.
fn fail(error: &gdarch::Error) -> ExitCode {
    let _ = writeln!(io::stderr(), "error: {error}");
    ExitCode::from(2)
}
