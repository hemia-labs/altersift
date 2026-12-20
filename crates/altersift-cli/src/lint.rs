//! Static checks of explicit local files, independent of project configuration.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use altersift_core::{Revision, RunStatus, Severity};
use altersift_rules::lint::{FileReport, analyze_file};

use crate::local;

const RUN_TIMEOUT: Duration = Duration::from_secs(120);
type FileResult = (PathBuf, io::Result<FileReport>);

pub fn run(mut files: Vec<PathBuf>) -> RunStatus {
    let deadline = Instant::now() + RUN_TIMEOUT;
    // Check the linked grammar even if every file is unreadable or invalid.
    match altersift_parser::parse("") {
        Ok(parsed) => eprintln!("PostgreSQL grammar: {}", parsed.grammar_version()),
        Err(error) => {
            eprintln!("error: altersift lint: {error}");
            return RunStatus::Incomplete;
        }
    }
    files.sort();
    // The native parser cannot be interrupted mid-call. Keep the deadline and
    // all output on the main thread, with no queue of unbounded file reports.
    let count = files.len();
    let (sender, receiver) = mpsc::sync_channel(0);
    let worker = std::thread::Builder::new().spawn(move || {
        for path in files {
            let result = analyze(&path);
            if sender.send((path, result)).is_err() {
                break;
            }
        }
    });
    if let Err(error) = worker {
        eprintln!("error: could not start lint: {error}");
        return RunStatus::Incomplete;
    }
    let status = collect(receiver, count, deadline);
    let label = match status {
        RunStatus::Pass => "pass",
        RunStatus::Fail => "fail",
        RunStatus::Incomplete => "incomplete",
    };
    eprintln!("lint: {label}. Static SQL checks only. Application compatibility is unverified.");
    status
}

fn collect(receiver: mpsc::Receiver<FileResult>, count: usize, deadline: Instant) -> RunStatus {
    let mut status = RunStatus::Pass;
    for _ in 0..count {
        let remaining = deadline.saturating_duration_since(Instant::now());
        let (path, result) = match receiver.recv_timeout(remaining) {
            // A ready message can be delivered even with a zero timeout.
            Ok(file) if Instant::now() < deadline => file,
            Ok(_) | Err(RecvTimeoutError::Timeout) => {
                eprintln!(
                    "error: lint exceeded the {}-second limit.",
                    RUN_TIMEOUT.as_secs()
                );
                return RunStatus::Incomplete;
            }
            Err(RecvTimeoutError::Disconnected) => {
                eprintln!("error: the SQL analyzer stopped unexpectedly.");
                return RunStatus::Incomplete;
            }
        };
        match report(&path, result) {
            RunStatus::Incomplete => status = RunStatus::Incomplete,
            RunStatus::Fail if status == RunStatus::Pass => status = RunStatus::Fail,
            _ => {}
        }
    }
    status
}

fn analyze(path: &Path) -> io::Result<FileReport> {
    let sql = local::read_utf8(path)?;
    analyze_file(Revision::Head, path, &sql).map_err(io::Error::other)
}

fn report(path: &Path, result: io::Result<FileReport>) -> RunStatus {
    let name = path.to_string_lossy();
    let name = name.escape_debug();
    let report = match result {
        Ok(report) => report,
        Err(error) => {
            eprintln!("{name}: incomplete: {error}");
            return RunStatus::Incomplete;
        }
    };
    let unsupported = |line| {
        eprintln!("{name}:{line}: incomplete: valid SQL contains an unsupported operation.");
    };
    let mut gaps = report.unsupported_lines.into_iter().peekable();
    for finding in &report.result.findings {
        while let Some(line) = gaps.next_if(|line| *line < finding.primary.line) {
            unsupported(line);
        }
        let severity = match finding.severity {
            Severity::Warning => "warning",
            Severity::Error => "error",
        };
        let object = finding
            .object
            .as_ref()
            .map_or_else(String::new, |o| format!(" [{o}]"));
        eprintln!(
            "{name}:{}: {severity} {}{object}: {} {}",
            finding.primary.line, finding.code, finding.message, finding.advice
        );
    }
    gaps.for_each(unsupported);
    report.result.status(Severity::Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_expired_deadline_cannot_pass_even_with_a_ready_result() {
        let (sender, receiver) = mpsc::channel();
        let path = PathBuf::from("ready.sql");
        let ready = analyze_file(Revision::Head, &path, "CREATE TABLE t (id int);").unwrap();
        sender.send((path, Ok(ready))).unwrap();
        assert_eq!(collect(receiver, 1, Instant::now()), RunStatus::Incomplete);
    }

    #[test]
    fn timeout_or_worker_loss_cannot_pass_a_partial_run() {
        let (sender, receiver) = mpsc::channel();
        let path = PathBuf::from("a.sql");
        let first = analyze_file(Revision::Head, &path, "DROP TABLE a;").unwrap();
        sender.send((path, Ok(first))).unwrap();
        drop(sender);
        assert_eq!(
            collect(receiver, 2, Instant::now() + RUN_TIMEOUT),
            RunStatus::Incomplete
        );

        let (_sender, receiver) = mpsc::channel();
        assert_eq!(collect(receiver, 1, Instant::now()), RunStatus::Incomplete);
    }
}
