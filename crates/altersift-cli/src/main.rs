use std::path::PathBuf;
use std::process::ExitCode;

use altersift_core::RunStatus;
use clap::{Args, Parser, Subcommand, builder::NonEmptyStringValueParser};

/// Check how PostgreSQL migrations affect application queries.
#[derive(Parser)]
#[command(
    name = "altersift",
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true,
    override_usage = "altersift <COMMAND> [ARGS]...\n       altersift --help\n       altersift --version",
    after_help = "This build provides help and version information only. Pending commands exit with code 2."
)]
struct Cli {
    /// Print version
    // Parse this as a standalone flag so "--version check" cannot skip a check.
    #[arg(short = 'V', long)]
    version: bool,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Create altersift.yml without overwriting an existing file (pending)
    Init,
    /// Check local SQL files without Docker (pending)
    Lint {
        /// SQL migration files to check
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
    },
    /// Compare migration history and schemas at two Git revisions (pending)
    Diff(Comparison),
    /// Check migrations, application queries and data invariants (pending)
    Check {
        #[command(flatten)]
        comparison: Comparison,

        /// Also test candidate queries against the base schema
        #[arg(long)]
        app_first: bool,
    },
}

#[derive(Args)]
struct Comparison {
    /// Trusted Git revision of the deployed application
    #[arg(long, value_name = "REV", value_parser = NonEmptyStringValueParser::new())]
    base: String,

    /// Candidate Git revision
    #[arg(long, value_name = "REV", value_parser = NonEmptyStringValueParser::new())]
    head: String,

    /// Directory for JSON and Markdown reports
    #[arg(long, value_name = "DIR")]
    out_dir: Option<PathBuf>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    if cli.version {
        println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"));
        return exit_code(RunStatus::Pass);
    }

    let name = match cli.command {
        Some(Command::Init) => "init",
        Some(Command::Lint { .. }) => "lint",
        Some(Command::Diff(_)) => "diff",
        Some(Command::Check { .. }) => "check",
        None => return exit_code(RunStatus::Incomplete),
    };
    eprintln!("error: 'altersift {name}' is not implemented yet.");
    exit_code(RunStatus::Incomplete)
}

fn exit_code(status: RunStatus) -> ExitCode {
    match status {
        RunStatus::Pass => ExitCode::SUCCESS,
        RunStatus::Fail => ExitCode::from(1),
        RunStatus::Incomplete => ExitCode::from(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_run_status_to_process_exit_code() {
        assert_eq!(exit_code(RunStatus::Pass), ExitCode::from(0));
        assert_eq!(exit_code(RunStatus::Fail), ExitCode::from(1));
        assert_eq!(exit_code(RunStatus::Incomplete), ExitCode::from(2));
    }
}
