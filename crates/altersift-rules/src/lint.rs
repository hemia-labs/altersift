//! Static diagnostics for a single migration. No filesystem or database access.

use std::path::Path;

use altersift_core::{Coverage, Finding, Location, Revision, RunResult, Severity};
use altersift_parser::{OperationKind, ParseError, QualifiedName, parse_operations};

/// Unsupported statements are coverage gaps, separate from rule violations.
#[derive(Debug, PartialEq, Eq)]
pub struct FileReport {
    pub result: RunResult,
    pub unsupported_lines: Vec<usize>,
}

/// Analyze a complete SQL file. Syntax errors invalidate the batch and point to
/// the file's first line. Unsupported operations mark coverage incomplete while
/// retaining other findings. Parser failures are returned separately.
pub fn analyze(
    revision: Revision,
    path: impl AsRef<Path>,
    sql: &str,
) -> Result<RunResult, ParseError> {
    Ok(analyze_file(revision, path, sql)?.result)
}

/// Include the starting lines of unsupported statements in the same parser pass.
pub fn analyze_file(
    revision: Revision,
    path: impl AsRef<Path>,
    sql: &str,
) -> Result<FileReport, ParseError> {
    let path = path.as_ref();
    let location = |line| Location {
        revision,
        path: path.to_string_lossy().into_owned(),
        line,
    };
    let mut report = FileReport {
        result: RunResult {
            coverage: Coverage::Complete,
            findings: Vec::new(),
        },
        unsupported_lines: Vec::new(),
    };
    let result = &mut report.result;
    let operations = match parse_operations(path, sql) {
        Ok(operations) => operations,
        Err(ParseError::Syntax) => {
            // pg_query exposes no error cursor. Anchor the file-level error
            // at its start and never forward the native message or SQL.
            result.findings.push(finding(
                location(1),
                "S001",
                Severity::Error,
                None,
                "This file contains invalid PostgreSQL syntax.",
                "Check statement delimiters, quoting and PostgreSQL 17 syntax.",
            ));
            return Ok(report);
        }
        Err(error) => return Err(error),
    };

    for operation in operations {
        let line = operation.source.line;
        let (code, severity, object, message, advice) = match operation.kind {
            OperationKind::CreateTable { .. } | OperationKind::AddColumn { .. } => continue,
            OperationKind::Unsupported => {
                result.coverage = Coverage::Incomplete;
                if report.unsupported_lines.last() != Some(&line) {
                    report.unsupported_lines.push(line);
                }
                continue;
            }
            OperationKind::DropTable { table } => (
                "S002",
                Severity::Error,
                target(table, None),
                "Dropping this table removes its data and can break existing queries.",
                "Update readers and writers, then archive any data you need before dropping the table.",
            ),
            OperationKind::DropColumn { table, column } => (
                "S003",
                Severity::Error,
                target(table, Some(column)),
                "Dropping this column removes its values and can break existing queries.",
                "Remove references from deployed applications before dropping the column.",
            ),
            OperationKind::TruncateTable { table } => (
                "S004",
                Severity::Error,
                target(table, None),
                "Truncating this table removes all rows.",
                "Verify the retention requirements and move any data cleanup to a separate step.",
            ),
            OperationKind::RenameTable { table, .. } => (
                "S005",
                Severity::Warning,
                target(table, None),
                "Renaming this table can break queries that use its current name.",
                "Keep the old table name available until all clients use the new name.",
            ),
            OperationKind::RenameColumn { table, column, .. } => (
                "S005",
                Severity::Warning,
                target(table, Some(column)),
                "Renaming this column can break queries that use its current name.",
                "Add the new column and keep both columns in sync until all clients migrate.",
            ),
            OperationKind::AlterColumnType { table, column, .. } => (
                "S006",
                Severity::Warning,
                target(table, Some(column)),
                "Changing this column's type can affect query parameters and results.",
                "Check that existing values convert safely and clients accept the new type.",
            ),
        };
        result.findings.push(finding(
            location(line),
            code,
            severity,
            Some(object),
            message,
            advice,
        ));
    }
    result.findings.sort_by_key(|f| (f.primary.line, f.code));
    Ok(report)
}

fn finding(
    primary: Location,
    code: &'static str,
    severity: Severity,
    object: Option<String>,
    message: &str,
    advice: &str,
) -> Finding {
    Finding {
        code,
        severity,
        stage: "lint".into(),
        service: None,
        query_id: None,
        object,
        sqlstate: None,
        message: message.into(),
        advice: advice.into(),
        primary,
        related: Vec::new(),
    }
}

// Keep quoted dots inside a single component and control characters off the terminal.
fn target(table: QualifiedName, column: Option<String>) -> String {
    table
        .parts
        .into_iter()
        .chain(column)
        .map(identifier)
        .collect::<Vec<_>>()
        .join(".")
}

fn identifier(name: String) -> String {
    if name
        .bytes()
        .enumerate()
        .all(|(i, b)| b.is_ascii_lowercase() || b == b'_' || (i > 0 && b.is_ascii_digit()))
    {
        return name;
    }
    let mut quoted = String::from("\"");
    for c in name.chars() {
        match c {
            '"' => quoted.push_str("\"\""),
            '\\' => quoted.push_str("\\\\"),
            c if c.is_control() => quoted.extend(c.escape_default()),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}
