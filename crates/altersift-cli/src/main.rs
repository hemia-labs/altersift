mod config;
mod contracts;
mod git;
mod init;
mod inputs;
mod lint;
mod local;
mod migrations;

#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod support;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use altersift_core::{Coverage, Revision, RunResult, RunStatus};
use altersift_postgres::{LoadError, load_base};
use altersift_rules::history;
use clap::{Args, Parser, Subcommand, builder::NonEmptyStringValueParser};
use inputs::{Inputs, Mode};

/// Check how PostgreSQL migrations affect application queries.
#[derive(Parser)]
#[command(
    name = "altersift",
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true,
    override_usage = "altersift <COMMAND> [ARGS]...\n       altersift --help\n       altersift --version",
    after_help = "Lint errors and history violations exit with code 1. Incomplete checks exit with code 2."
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
    /// Check local PostgreSQL 17 migrations without executing SQL or using Docker
    #[command(
        after_help = "Warnings pass. Syntax errors and destructive changes exit with 1. Unsupported operations or unreadable files exit with 2."
    )]
    Lint {
        /// Local UTF-8 SQL files, up to 1 MiB each
        #[arg(required = true, value_name = "FILE")]
        files: Vec<PathBuf>,
    },
    /// Validate Git history and apply migrations in temporary PostgreSQL 17 with Docker
    Diff(Comparison),
    /// Collect contracts and apply migrations in temporary PostgreSQL 17 with Docker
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
        Some(Command::Lint { files }) => lint::run(files),
        Some(Command::Diff(comparison)) => compare(Mode::Diff, comparison),
        Some(Command::Check { comparison, .. }) => compare(Mode::Check, comparison),
        None => RunStatus::Incomplete,
    };
    exit_code(status)
}

fn compare(mode: Mode, comparison: Comparison) -> RunStatus {
    let started = Instant::now();
    let name = match mode {
        Mode::Diff => "diff",
        Mode::Check => "check",
    };
    let inputs = match Inputs::load(Path::new("."), &comparison.base, &comparison.head) {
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
        "Up migrations: --base {} --head {}",
        inputs.base_migrations.len(),
        inputs.head_migrations.len()
    );
    let findings = match history::delta(&inputs.base_migrations, &inputs.head_migrations) {
        Ok(delta) => {
            eprintln!("New up migrations: {}", delta.len());
            for migration in delta {
                eprintln!("New migration version: {}", migration.version);
            }
            Vec::new()
        }
        Err(findings) => findings,
    };
    for finding in &findings {
        let side = match finding.primary.revision {
            Revision::Base => "--base",
            Revision::Head => "--head",
        };
        eprintln!(
            "error: {} ({side}): {} {}",
            finding.code, finding.message, finding.advice
        );
    }
    let threshold = inputs.config.failure_threshold();
    let fixture = match inputs.evidence(mode) {
        Ok(evidence) => {
            eprintln!(
                "Loaded --base policy (threshold {threshold:?}) and fixture ({} bytes).",
                evidence.fixture.len()
            );
            if let Some(contracts) = evidence.contracts {
                eprintln!(
                    "Query contracts: --base {} --head {}",
                    contracts.base.len(),
                    contracts.head.len()
                );
            }
            Some(evidence.fixture)
        }
        Err(error) => {
            eprintln!("error: altersift {name}: {error}");
            None
        }
    };
    let coverage = if started.elapsed() >= inputs.config.run_timeout {
        eprintln!("error: altersift {name}: run timeout exceeded");
        Coverage::Incomplete
    } else if fixture.is_some() {
        Coverage::Complete
    } else {
        Coverage::Incomplete
    };
    let result = RunResult { coverage, findings };
    match (result.status(threshold), fixture) {
        (RunStatus::Pass, Some(fixture)) => prepare_postgres(name, &inputs, &fixture, started),
        (blocked, _) => blocked,
    }
}

fn prepare_postgres(
    name: &str,
    inputs: &Inputs<'_>,
    fixture: &[u8],
    started: Instant,
) -> RunStatus {
    // The CLI runs one comparison per process. Leave removal to the owner of
    // the container, even if a signal arrives while PostgreSQL is starting.
    static INTERRUPTED: AtomicBool = AtomicBool::new(false);
    for signal in [signal_hook::consts::SIGINT, signal_hook::consts::SIGTERM] {
        if signal_hook::flag::register(signal, &INTERRUPTED).is_err() {
            eprintln!("error: altersift {name}: cannot handle interruption");
            return RunStatus::Incomplete;
        }
    }
    let check_run = || {
        if INTERRUPTED.load(Ordering::SeqCst) {
            Err(LoadError::Interrupted)
        } else if started.elapsed() >= inputs.config.run_timeout {
            Err(LoadError::Timeout)
        } else {
            Ok(())
        }
    };
    let server = match load_base(
        &inputs.config.session,
        &inputs.base_sql,
        fixture,
        &inputs.delta_sql,
        check_run,
    )
    .and_then(|loaded| {
        let applied = loaded.apply_delta(check_run);
        let info = loaded.sandbox.finish()?;
        applied?;
        check_run()?;
        Ok(info)
    }) {
        Ok(server) => server,
        Err(error) => {
            eprintln!("error: altersift {name}: {error}");
            return RunStatus::Incomplete;
        }
    };
    eprintln!(
        "PostgreSQL {}.{} (server_version_num {}), image: {}",
        server.version_num / 10_000,
        server.version_num % 10_000,
        server.version_num,
        server.image
    );

    eprintln!("Verified migration and read-only sessions in baseline and candidate.");
    eprintln!("Applied --base migrations and fixture to baseline and candidate.");
    eprintln!(
        "New migrations applied to candidate: {}",
        inputs.delta_sql.len()
    );
    eprintln!("error: 'altersift {name}' is not implemented in full. SQL checks are pending.");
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
