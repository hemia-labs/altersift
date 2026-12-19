mod config;
mod git;
mod init;
mod inputs;
mod migrations;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use altersift_core::RunStatus;
use clap::{Args, Parser, Subcommand, builder::NonEmptyStringValueParser};
use inputs::{Inputs, Mode};

/// Check how PostgreSQL migrations affect application queries.
#[derive(Parser)]
#[command(
    name = "altersift",
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true,
    override_usage = "altersift <COMMAND> [ARGS]...\n       altersift --help\n       altersift --version",
    after_help = "Use 'altersift init' to create or validate altersift.yml. Pending commands exit with code 2."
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
    /// Create altersift.yml or validate an existing file without changing it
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

    let status = match cli.command {
        Some(Command::Init) => match init::run() {
            Ok(message) => {
                println!("{message}");
                RunStatus::Pass
            }
            Err(error) => {
                eprintln!("error: altersift.yml: {error}");
                RunStatus::Incomplete
            }
        },
        Some(Command::Lint { .. }) => pending("lint"),
        Some(Command::Diff(comparison)) => compare(Mode::Diff, comparison),
        Some(Command::Check { comparison, .. }) => compare(Mode::Check, comparison),
        None => RunStatus::Incomplete,
    };
    exit_code(status)
}

fn compare(mode: Mode, comparison: Comparison) -> RunStatus {
    let name = match mode {
        Mode::Diff => "diff",
        Mode::Check => "check",
    };
    let inputs = match Inputs::load(Path::new("."), &comparison.base, &comparison.head, mode) {
        Ok(inputs) => inputs,
        Err(error) => {
            eprintln!("error: altersift {name}: {error}");
            return RunStatus::Incomplete;
        }
    };
    eprintln!(
        "Git commits: --base {} --head {}",
        inputs.base.commit, inputs.head.commit
    );
    eprintln!(
        "Loaded --base policy (threshold {:?}) and fixture ({} bytes).",
        inputs.config.failure_threshold(),
        inputs.fixture.len()
    );
    eprintln!(
        "Up migrations: --base {} --head {}",
        inputs.base_migrations.len(),
        inputs.head_migrations.len()
    );
    pending(name)
}

fn pending(name: &str) -> RunStatus {
    eprintln!("error: 'altersift {name}' is not implemented yet.");
    RunStatus::Incomplete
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
