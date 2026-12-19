//! Domain types shared by the AlterSift adapters.

use std::path::PathBuf;

/// An up migration identified by its numeric version, project path and original bytes.
#[derive(Debug, PartialEq, Eq)]
pub struct Migration {
    pub version: u64,
    pub path: PathBuf,
    pub sha256: [u8; 32],
}

/// A result column as seen by the consumer, including its alias and type modifier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    pub name: String,
    pub canonical_type: String,
    pub type_modifier: i32,
}

/// Canonical parameter types and output columns, both in protocol order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signature {
    pub params: Vec<String>,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Revision {
    Base,
    Head,
}

/// Repository-relative source path and one-based line in a specific revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub revision: Revision,
    pub path: String,
    pub line: usize,
}

/// Ordered from least to most severe for comparison with the failure threshold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    Warning,
    Error,
}

/// A diagnostic with its primary source and any confirmed related locations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub code: &'static str,
    pub severity: Severity,
    pub stage: String,
    pub service: Option<String>,
    pub query_id: Option<String>,
    pub object: Option<String>,
    pub sqlstate: Option<String>,
    pub message: String,
    pub advice: String,
    pub primary: Location,
    pub related: Vec<Location>,
}

/// Whether the run has the required evidence for its mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coverage {
    /// Includes runs where a confirmed failure prevented dependent checks.
    Complete,
    /// An independent gap, such as a timeout or an invalid baseline.
    Incomplete,
}

/// Outcome of a run, independent of how the caller reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Pass,
    Fail,
    Incomplete,
}

/// Evidence collected during a run, including findings from partial runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunResult {
    pub coverage: Coverage,
    pub findings: Vec<Finding>,
}

impl RunResult {
    /// Evaluate the effective severities without consuming or changing the evidence.
    pub fn status(&self, fail_on: Severity) -> RunStatus {
        if self.coverage == Coverage::Incomplete {
            return RunStatus::Incomplete;
        }

        if self.findings.iter().any(|f| f.severity >= fail_on) {
            RunStatus::Fail
        } else {
            RunStatus::Pass
        }
    }
}
