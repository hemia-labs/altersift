//! Replay the trusted base on both sides, then advance only the candidate.

use altersift_parser::StatementSpan;
use altersift_sandbox::{Database, Sandbox, SandboxError, SessionSettings, SqlFile, Transaction};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LoadError {
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error("migrations and fixture must contain valid UTF-8 SQL for PostgreSQL 17")]
    InvalidSql,
    #[error("explicit transaction control and COPY streams are unsupported")]
    Unsupported,
    #[error(
        "use -- altersift:transaction=off only on the first line of a single-statement migration"
    )]
    Directive,
    #[error("new migration failed in candidate (SQLSTATE {sqlstate})")]
    Delta {
        /// Zero-based index in the validated suffix.
        file_index: usize,
        /// One-based statement number, or None for a deferred failure at COMMIT.
        statement: Option<usize>,
        line: usize,
        sqlstate: String,
    },
    #[error("PostgreSQL could not complete the migration (SQLSTATE {0})")]
    Operational(String),
    #[error("cannot apply a base migration in {0}")]
    Migration(Database),
    #[error("cannot load the base fixture in {0}")]
    Fixture(Database),
}

fn validate(bytes: &[u8]) -> Result<(Transaction, Vec<StatementSpan>), LoadError> {
    let sql = std::str::from_utf8(bytes).map_err(|_| LoadError::InvalidSql)?;
    let (parsed, spans) =
        altersift_parser::parse_statements(sql).map_err(|_| LoadError::InvalidSql)?;
    if parsed.requires_transaction_control_or_copy_stream() {
        return Err(LoadError::Unsupported);
    }
    // The scanner returns the text after the two dashes, including its leading space.
    const KEY: &str = "altersift:transaction";
    if !sql.contains(KEY) {
        return Ok((Transaction::PerFile, spans));
    }
    let mut mode = Transaction::PerFile;
    for (start, comment) in
        altersift_parser::line_comments(sql).map_err(|_| LoadError::InvalidSql)?
    {
        if !comment.trim_start().starts_with(KEY) {
            continue;
        }
        if start != 0
            || comment.trim_end() != " altersift:transaction=off"
            || parsed.statement_count() != 1
        {
            return Err(LoadError::Directive);
        }
        mode = Transaction::Autocommit;
    }
    Ok((mode, spans))
}

/// Both databases are at the same revision. The owner must call
/// `sandbox.finish()` even when applying the delta fails.
pub struct LoadedBase {
    pub sandbox: Sandbox,
    delta_start: usize,
    delta_lines: Vec<Vec<usize>>,
}

impl LoadedBase {
    pub fn apply_delta(
        &self,
        check_run: impl Fn() -> Result<(), SandboxError>,
    ) -> Result<(), LoadError> {
        for (file_index, lines) in self.delta_lines.iter().enumerate() {
            match self.sandbox.apply_file(
                Database::Candidate,
                self.delta_start + file_index,
                &check_run,
            ) {
                Ok(()) => {}
                Err(SandboxError::Sql {
                    statement,
                    sqlstate,
                }) => {
                    // A timeout, lost connection or server failure leaves coverage incomplete.
                    if operational(&sqlstate) {
                        return Err(LoadError::Operational(sqlstate));
                    }
                    let line = match statement {
                        Some(n) => *lines.get(n - 1).ok_or(SandboxError::Execute)?,
                        None => 1, // A deferred check belongs to the whole file.
                    };
                    return Err(LoadError::Delta {
                        file_index,
                        statement,
                        line,
                        sqlstate,
                    });
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

fn operational(sqlstate: &str) -> bool {
    matches!(sqlstate.get(..2), Some("08" | "53" | "57" | "58" | "XX")) || sqlstate == "55P03"
}

/// The caller supplies the validated history and its new suffix in numeric
/// order. Validate all files before startup and stage them before replay.
pub fn load_base(
    settings: &SessionSettings,
    migrations: &[Vec<u8>],
    fixture: &[u8],
    delta: &[Vec<u8>],
    check_run: impl Fn() -> Result<(), SandboxError>,
) -> Result<LoadedBase, LoadError> {
    let fixture_index = migrations.len();
    let inputs = migrations
        .iter()
        .map(Vec::as_slice)
        .chain([fixture])
        .chain(delta.iter().map(Vec::as_slice));
    let mut files = Vec::with_capacity(migrations.len() + 1 + delta.len());
    let mut delta_lines = Vec::with_capacity(delta.len());
    for (index, bytes) in inputs.enumerate() {
        check_run()?;
        let (transaction, spans) = validate(bytes)?;
        if index == fixture_index && transaction != Transaction::PerFile {
            return Err(LoadError::Directive);
        }
        if index > fixture_index {
            delta_lines.push(spans.iter().map(|span| span.line).collect());
        }
        // A file must keep the same statement boundaries after deployment.
        // Session settings can change how PostgreSQL parses the next statement.
        files.push(SqlFile {
            statements: spans.into_iter().map(|span| &bytes[span.bytes]).collect(),
            transaction,
        });
    }
    let sandbox = Sandbox::start_with_sql(settings, files, &check_run)?;
    let replay = |database| {
        for index in 0..=fixture_index {
            sandbox
                .apply_file(database, index, &check_run)
                .map_err(|error| match error {
                    SandboxError::Sql { .. } | SandboxError::Execute => {
                        if index == fixture_index {
                            LoadError::Fixture(database)
                        } else {
                            LoadError::Migration(database)
                        }
                    }
                    other => other.into(),
                })?;
        }
        Ok(())
    };
    for database in [Database::Baseline, Database::Candidate] {
        if let Err(error) = replay(database) {
            sandbox.finish()?;
            return Err(error);
        }
    }
    Ok(LoadedBase {
        sandbox,
        delta_start: fixture_index + 1,
        delta_lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_all_statements_without_interpreting_strings_or_comments() {
        validate(br"SELECT '; COMMIT; \q'; /* COPY t FROM STDIN */ SELECT 2;").unwrap();
        for sql in [
            "BEGIN",
            "SELECT 1; END",
            "ROLLBACK",
            "COPY t FROM STDIN",
            "COPY t TO STDOUT",
        ] {
            assert_eq!(validate(sql.as_bytes()), Err(LoadError::Unsupported));
        }
    }

    #[test]
    fn rejects_invalid_input_without_exposing_it() {
        for bytes in [
            b"\xff".as_slice(),
            b"SELECT 1;\0",
            br"\quit",
            b"SELECT FROM private_value WHERE",
        ] {
            assert_eq!(validate(bytes), Err(LoadError::InvalidSql));
        }
    }

    #[test]
    fn autocommit_requires_one_real_statement_and_a_leading_directive() {
        let off = "-- altersift:transaction=off";
        for sql in [
            "SELECT ';';",
            "DO $$ BEGIN PERFORM 1; PERFORM 2; END $$;",
            "SELECT 1 -- trailing",
        ] {
            let file = format!("{off}\r\n{sql}");
            assert_eq!(
                validate(file.as_bytes()).unwrap().0,
                Transaction::Autocommit
            );
        }
        for file in [
            format!("{off}\n-- empty\n;"),
            format!("{off}\nSELECT 1; SELECT 2;"),
            format!("-- earlier\n{off}\nSELECT 1;"),
            format!("SELECT 1;\n{off}"),
            format!("{off}\n{off}\nSELECT 1;"),
            format!("{off} extra\nSELECT 1"),
            "-- altersift:transaction=unknown\nSELECT 1".into(),
        ] {
            assert_eq!(validate(file.as_bytes()), Err(LoadError::Directive));
        }
    }

    #[test]
    fn quoted_or_nested_directive_text_cannot_change_the_default() {
        let file = b"SELECT $$\n-- altersift:transaction=off\n$$; /* -- altersift:transaction=off */ SELECT 2;";
        assert_eq!(validate(file).unwrap().0, Transaction::PerFile);
    }

    #[test]
    fn operational_failures_are_not_migration_findings() {
        for state in [
            "57014", "55P03", "08006", "53100", "57P01", "58030", "XX000",
        ] {
            assert!(operational(state));
        }
        for state in ["23505", "42P01", "25001", "P0001"] {
            assert!(!operational(state));
        }
    }
}
