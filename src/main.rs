use std::io::{self, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(version)]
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
}

fn main() -> ExitCode {
    match Cli::parse().command {
        Command::Check { paths, config } => {
            // shortcut: the root is the first path as given, until discover searches upward for project.godot (#43).
            let root = paths.first().cloned().unwrap_or_else(|| PathBuf::from("."));
            match gdarch::check(&root, config.as_deref(), &paths) {
                Ok(report) => {
                    // A closed stdout leaves nothing to report to.
                    let _ = writeln!(io::stdout(), "{}", report.summary);
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    let _ = writeln!(io::stderr(), "error: {error}");
                    ExitCode::from(2)
                }
            }
        }
    }
}
