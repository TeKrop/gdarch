//! The `gdarch` command line: parses arguments, calls the library, and sets
//! the exit code.
use std::fmt::Write as _;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::builder::{PossibleValuesParser, Styles, TypedValueParser};
use clap::error::ErrorKind;
use clap::{
    ArgMatches, Args, CommandFactory, FromArgMatches, Parser, Subcommand, ValueEnum, ValueHint,
};
use clap_complete::Shell;

/// The help screens' styles, from the palette of gdarch's reports.
const STYLES: Styles = Styles::styled()
    .header(gdarch::HEADING)
    .usage(gdarch::HEADING)
    .literal(gdarch::LITERAL)
    .placeholder(gdarch::PLACEHOLDER);

#[derive(Parser)]
#[command(
    version,
    bin_name = "gdarch",
    styles = STYLES,
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true
)]
struct Cli {
    /// Print the schema version of `--format json`.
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
            ("gdarch check --error all", "Fail on warnings too"),
            ("gdarch check --min-level error", "Report only the errors"),
            ("gdarch check --statistics", "Count by rule, file, family and level"),
            ("gdarch check --godot-version 4.7", "Check as a given Godot version"),
            ("gdarch check -o report.txt", "Write the violations to a file"),
        ],
    ))]
    Check(CheckArgs),
    /// Record the project's violations in `gdarch-baseline.json`.
    #[command(after_long_help = long_help(
        "Writes `gdarch-baseline.json` next to the config file, or next to\n`project.godot`. With no file yet, it records every violation. With a file, it\ndrops stale entries and lowers counts and values, and only `--add` records new\nviolations.",
        &[
            ("gdarch baseline", "Record today's violations, or shrink the baseline"),
            ("gdarch baseline --add", "Also record the new violations"),
        ],
    ))]
    Baseline {
        /// A path inside the project.
        #[arg(default_value = ".", value_hint = ValueHint::AnyPath)]
        path: PathBuf,
        /// The config file to use instead of `gdarch.toml`.
        #[arg(long, value_hint = ValueHint::FilePath)]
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
        #[arg(default_value = ".", value_hint = ValueHint::AnyPath)]
        path: PathBuf,
    },
    /// List the built-in rules, or print one rule's page.
    #[command(after_long_help = long_help(
        "Reads no project and no config, so the list holds only the built-in rules.",
        &[
            ("gdarch rule", "List the built-in rules and what each flags"),
            ("gdarch rule dependency-cycle", "Print the page of one rule"),
        ],
    ))]
    Rule {
        /// The rule to print, such as `dependency-cycle`.
        #[arg(value_parser = PossibleValuesParser::new(gdarch::rule_ids()))]
        #[arg(hide_possible_values = true)]
        id: Option<String>,
        #[command(flatten)]
        color: ColorArg,
    },
    /// Print the shell completion script for SHELL.
    #[command(after_long_help = long_help(
        "Writes the script to stdout. Save it where your shell loads completions from.\nThe script completes commands and options. In bash and zsh it also completes\npaths and the built-in rule IDs.",
        &[
            ("gdarch completions bash", "Print the script for bash"),
            ("gdarch completions fish", "Print the script for fish"),
        ],
    ))]
    Completions {
        /// The shell to write the script for.
        shell: Shell,
    },
}

/// The arguments of `gdarch check`.
#[derive(Args)]
struct CheckArgs {
    /// Files and folders to report on. The whole project is still analyzed.
    #[arg(value_hint = ValueHint::AnyPath)]
    paths: Vec<PathBuf>,
    /// The config file to use instead of `gdarch.toml`.
    #[arg(long, value_hint = ValueHint::FilePath)]
    config: Option<PathBuf>,
    /// How to write the violations.
    #[arg(long, value_enum, default_value_t = Format::Regular)]
    format: Format,
    /// Write the violations to this file, and only the summary to stdout.
    #[arg(short, long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    output_file: Option<PathBuf>,
    /// Leave the summary lines out of stdout.
    #[arg(short, long)]
    quiet: bool,
    /// Run a rule, or `all` rules, at `error`. The last flag for a rule wins.
    #[arg(long, value_name = "ID")]
    error: Vec<String>,
    /// Run a rule, or `all` rules, at `warn`. The last flag for a rule wins.
    #[arg(long, value_name = "ID")]
    warn: Vec<String>,
    /// Turn a rule, or `all` rules, off. The last flag for a rule wins.
    #[arg(long, value_name = "ID")]
    ignore: Vec<String>,
    /// Leave lower-level violations out of the report. The exit code stays.
    #[arg(long, value_enum, value_name = "LEVEL", default_value_t = MinLevel::Warn)]
    min_level: MinLevel,
    /// Count by rule, file, family and level.
    #[arg(long)]
    statistics: bool,
    /// Check as this Godot version, not the one `project.godot` declares.
    #[arg(long, value_name = "X.Y")]
    #[arg(value_parser = godot_version_parser())]
    godot_version: Option<gdarch::GodotVersion>,
    #[command(flatten)]
    color: ColorArg,
}

/// The `--godot-version` parser: clap lists and checks the supported
/// versions, so its errors and `--help` name them.
fn godot_version_parser() -> impl TypedValueParser<Value = gdarch::GodotVersion> {
    let names = gdarch::GodotVersion::ALL.iter().map(|godot| godot.as_str());
    PossibleValuesParser::new(names).try_map(|name| name.parse::<gdarch::GodotVersion>())
}

/// The `--color` flag that `check` and `rule` share.
#[derive(Args)]
struct ColorArg {
    /// When to color the output. `always` and `never` ignore the environment.
    #[arg(long, value_enum, value_name = "WHEN", default_value_t = Color::Auto)]
    color: Color,
}

impl ColorArg {
    /// Sets anstream's global color choice, which stdout and stderr follow.
    fn apply(&self) {
        anstream::ColorChoice::write_global(self.color.into());
    }
}

/// The `--color` values.
#[derive(Clone, Copy, ValueEnum)]
enum Color {
    /// Color a terminal, but not under `NO_COLOR` or `TERM=dumb`.
    Auto,
    /// Always color, even when piped.
    Always,
    /// Never color.
    Never,
}

impl From<Color> for anstream::ColorChoice {
    fn from(color: Color) -> Self {
        match color {
            Color::Auto => Self::Auto,
            Color::Always => Self::Always,
            Color::Never => Self::Never,
        }
    }
}

/// The `--min-level` values.
#[derive(Clone, Copy, ValueEnum)]
enum MinLevel {
    /// Report every violation.
    Warn,
    /// Report only `error` violations.
    Error,
}

impl From<MinLevel> for gdarch::Level {
    fn from(level: MinLevel) -> Self {
        match level {
            MinLevel::Warn => Self::Warn,
            MinLevel::Error => Self::Error,
        }
    }
}

/// The argument ID of each level flag of `check`, with the level it sets.
/// Each ID must match a `CheckArgs` field name, or `ArgMatches` finds no
/// values under it.
const LEVEL_FLAGS: [(&str, Option<gdarch::Level>); 3] = [
    ("error", Some(gdarch::Level::Error)),
    ("warn", Some(gdarch::Level::Warn)),
    ("ignore", None),
];

/// The `--error`, `--warn` and `--ignore` flags of `check`'s `matches`, in
/// command-line order, which the derived `CheckArgs` loses.
fn level_flags(matches: &ArgMatches) -> Vec<gdarch::LevelFlag> {
    let mut flags: Vec<(usize, gdarch::LevelFlag)> = LEVEL_FLAGS
        .into_iter()
        .flat_map(|(id, level)| flags_of(matches, id, level))
        .collect();
    flags.sort_by_key(|(index, _)| *index);
    flags.into_iter().map(|(_, flag)| flag).collect()
}

/// The values of the flag `id` in `matches`, each with its index on the
/// command line, as flags that set `level`.
fn flags_of(
    matches: &ArgMatches,
    id: &str,
    level: Option<gdarch::Level>,
) -> Vec<(usize, gdarch::LevelFlag)> {
    let (Some(indices), Some(rules)) = (matches.indices_of(id), matches.get_many::<String>(id))
    else {
        return Vec::new();
    };
    let flag = |rule: &String| gdarch::LevelFlag::new(level, rule.clone());
    indices.zip(rules.map(flag)).collect()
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
    /// A SARIF 2.1.0 log for GitHub code scanning.
    Sarif,
}

impl From<Format> for gdarch::Format {
    fn from(format: Format) -> Self {
        match format {
            Format::Concise => Self::Concise,
            Format::Regular => Self::Regular,
            Format::Full => Self::Full,
            Format::Github => Self::Github,
            Format::Json => Self::Json,
            Format::Sarif => Self::Sarif,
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

/// Prints the warnings and the parse warnings, then the outcome in `args`'s
/// format, or with `--output-file` writes the outcome there and prints its
/// summary. `--quiet` leaves the summary out of stdout. Fails if any
/// violation is an error, and exits 2 if the file can't be written.
fn report(outcome: &gdarch::Outcome, args: &CheckArgs) -> ExitCode {
    let format = args.format.into();
    for warning in outcome.warnings.iter().chain(&outcome.parse_warnings) {
        let line = gdarch::warning_line(warning, outcome.root_from_cwd());
        let _ = writeln!(anstream::stderr(), "{line}");
    }
    if let Some(path) = &args.output_file
        && let Err(error) = outcome.write_to(path, format)
    {
        return fail(&error);
    }
    // A closed stdout leaves nothing to write to. anstream drops color off a terminal.
    let mut stdout = anstream::stdout();
    let _ = match (&args.output_file, args.quiet) {
        (None, false) => write!(stdout, "{}", outcome.display(format)),
        (None, true) => write!(stdout, "{}", outcome.display_violations(format)),
        (Some(_), false) => write!(stdout, "{}", outcome.display_summary()),
        (Some(_), true) => Ok(()),
    };
    if outcome.failed() {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn main() -> ExitCode {
    // `ArgMatches` keeps the order of the level flags, which `Cli` loses.
    let matches = Cli::command().get_matches();
    let cli = Cli::from_arg_matches(&matches)
        .map_err(|error| error.format(&mut Cli::command()))
        .unwrap_or_else(|error| error.exit());
    let Some(command) = cli.command else {
        // clap prints help for a bare `gdarch`, so only `--schema-version` gets here.
        let _ = writeln!(anstream::stdout(), "{}", gdarch::SCHEMA_VERSION);
        return ExitCode::SUCCESS;
    };
    match command {
        Command::Check(args) => {
            args.color.apply();
            let flags = matches
                .subcommand_matches("check")
                .map_or_else(Vec::new, level_flags);
            check(&args, flags)
        }
        Command::Baseline { path, config, add } => {
            let update = if add {
                gdarch::BaselineUpdate::Add
            } else {
                gdarch::BaselineUpdate::Rewrite
            };
            baseline(&path, config.as_deref(), update)
        }
        Command::Init { path } => init(&path),
        Command::Rule { id, color } => {
            color.apply();
            match gdarch::rule_docs(id.as_deref()) {
                Ok(docs) => {
                    let _ = write!(anstream::stdout(), "{docs}");
                    ExitCode::SUCCESS
                }
                Err(error) => fail(&error),
            }
        }
        Command::Completions { shell } => completions(shell),
    }
}

/// Writes the completion script for `shell` to stdout and returns exit code 0.
/// A failed write is ignored, as in [`report`].
fn completions(shell: Shell) -> ExitCode {
    // `generate` panics when a write fails, so a closed stdout would crash it.
    let mut script = Vec::new();
    clap_complete::generate(shell, &mut Cli::command(), "gdarch", &mut script);
    let _ = std::io::stdout().write_all(&script);
    ExitCode::SUCCESS
}

/// Runs `gdarch check` on its paths, the first locating the project, or on
/// the current folder, with the level `flags` in command-line order. Exits
/// 2 through clap when `--statistics` comes with `--format json` or `sarif`.
fn check(args: &CheckArgs, flags: Vec<gdarch::LevelFlag>) -> ExitCode {
    if args.statistics && matches!(args.format, Format::Json | Format::Sarif) {
        document_statistics_error().exit();
    }
    let root = args.paths.first().map_or(Path::new("."), PathBuf::as_path);
    let mut options = gdarch::CheckOptions::default();
    options.config.clone_from(&args.config);
    options.focus.clone_from(&args.paths);
    options.flags = flags;
    options.godot = args.godot_version;
    match gdarch::check(root, &options) {
        Ok(mut outcome) => {
            outcome.hide_below(args.min_level.into());
            if args.statistics {
                outcome.show_statistics();
            }
            report(&outcome, args)
        }
        Err(error) => fail(&error),
    }
}

/// The clap error for `--statistics` with `--format json` or `sarif`. It shows the
/// `check` usage, not the top-level one.
fn document_statistics_error() -> clap::Error {
    let mut cli = Cli::command();
    // Building sets the subcommand's bin name to `gdarch check` for its usage.
    cli.build();
    let message = "--statistics has no json or sarif form, use a text format";
    match cli.find_subcommand_mut("check") {
        Some(check) => check.error(ErrorKind::ArgumentConflict, message),
        // Unreachable while `check` is a subcommand: a fallback, so it never panics.
        None => cli.error(ErrorKind::ArgumentConflict, message),
    }
}

/// Runs `gdarch init` on the project that holds `path`, and prints a hint
/// to run `gdarch baseline` next.
fn init(path: &Path) -> ExitCode {
    match gdarch::init_config(path) {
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
    }
}

/// Runs `gdarch baseline` on the project that holds `path`.
fn baseline(path: &Path, config: Option<&Path>, update: gdarch::BaselineUpdate) -> ExitCode {
    match gdarch::update_baseline(path, config, update) {
        Ok(change) => baseline_written(&change),
        Err(error) => fail(&error),
    }
}

/// Prints on stderr the run's warnings and what `gdarch baseline` changed,
/// with a hint to use `--add` when it left new violations out, and returns
/// exit code 0.
fn baseline_written(change: &gdarch::BaselineChange) -> ExitCode {
    let mut stderr = anstream::stderr();
    for warning in &change.warnings {
        let line = gdarch::warning_line(warning, &change.root_from_cwd);
        let _ = writeln!(stderr, "{line}");
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_flag_ids_are_check_arguments() {
        let command = Cli::command();
        let check = command
            .find_subcommand("check")
            .expect("gdarch has a check subcommand");
        for (id, _) in LEVEL_FLAGS {
            assert!(
                check.get_arguments().any(|arg| arg.get_id() == id),
                "`{id}` is not an argument of check"
            );
        }
    }
}
