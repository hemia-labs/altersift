//! A confirmed SQL rejection while applying the new migration suffix.

use altersift_core::{Finding, Location, Migration, Revision, Severity};

pub fn failure(
    migration: &Migration,
    statement: Option<usize>,
    line: usize,
    sqlstate: &str,
) -> Finding {
    let point = match statement {
        Some(number) => format!("statement {number}"),
        None => "COMMIT".into(),
    };
    Finding {
        code: "M001",
        severity: Severity::Error,
        stage: "apply_delta".into(),
        service: None,
        query_id: None,
        object: None,
        sqlstate: Some(sqlstate.into()),
        message: format!(
            "PostgreSQL rejected {point} of migration {} in candidate.",
            migration.version
        ),
        advice: "Fix the migration and rerun the comparison against the same base.".into(),
        primary: Location {
            revision: Revision::Head,
            path: migration.path.to_string_lossy().into_owned(),
            line,
        },
        related: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use altersift_core::{Coverage, RunResult, RunStatus};

    #[test]
    fn dependent_skips_allow_failure_but_an_independent_gap_takes_priority() {
        let migration = Migration {
            version: 10,
            path: "db/migrations/10_change.up.sql".into(),
            sha256: [0; 32],
        };
        let finding = failure(&migration, Some(2), 4, "23505");
        assert_eq!(finding.code, "M001");
        assert_eq!(finding.stage, "apply_delta");
        assert_eq!(finding.primary.revision, Revision::Head);
        assert_eq!(finding.primary.line, 4);
        assert_eq!(finding.sqlstate.as_deref(), Some("23505"));
        let mut result = RunResult {
            coverage: Coverage::Complete,
            findings: vec![finding],
        };
        assert_eq!(result.status(Severity::Error), RunStatus::Fail);
        result.coverage = Coverage::Incomplete;
        assert_eq!(result.status(Severity::Warning), RunStatus::Incomplete);
        assert_eq!(result.findings.len(), 1);
    }
}
