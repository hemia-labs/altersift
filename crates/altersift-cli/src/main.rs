mod config;
mod git;
mod init;

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use altersift_core::{Revision, RunStatus};
use clap::{Args, Parser, Subcommand, builder::NonEmptyStringValueParser};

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
        Some(Command::Diff(comparison)) => compare("diff", comparison),
        Some(Command::Check { comparison, .. }) => compare("check", comparison),
        None => RunStatus::Incomplete,
    };
    exit_code(status)
}

fn compare(name: &str, comparison: Comparison) -> RunStatus {
    match read_inputs(&comparison) {
        Ok(()) => pending(name),
        Err(error) => {
            eprintln!("error: altersift {name}: {error}");
            RunStatus::Incomplete
        }
    }
}

fn read_inputs(comparison: &Comparison) -> io::Result<()> {
    let root = Path::new(".");
    let base = git::Snapshot::load(root, Revision::Base, &comparison.base)?;
    let head = git::Snapshot::load(root, Revision::Head, &comparison.head)?;
    let config = base
        .read(b"altersift.yml", config::MAX_BYTES)
        .map_err(|error| io::Error::new(error.kind(), format!("--base altersift.yml: {error}")))?;
    eprintln!("Git commits: --base {} --head {}", base.commit, head.commit);
    if config.is_none() {
        eprintln!(
            "No altersift.yml in the base revision. Commit the configuration before comparing."
        );
    }
    Ok(())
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
