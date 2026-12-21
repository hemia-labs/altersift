//! Replay the trusted base on both sides, then advance only the candidate.

use altersift_sandbox::{Database, Sandbox, SandboxError, SessionSettings, Transaction};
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
    #[error("cannot apply a new migration in candidate")]
    Delta,
    #[error("PostgreSQL check interrupted")]
    Interrupted,
    #[error("run timeout exceeded")]
    Timeout,
    #[error("cannot apply a base migration in {0}")]
    Migration(Database),
    #[error("cannot load the base fixture in {0}")]
    Fixture(Database),
}

fn validate(bytes: &[u8]) -> Result<Transaction, LoadError> {
    let sql = std::str::from_utf8(bytes).map_err(|_| LoadError::InvalidSql)?;
    let parsed = altersift_parser::parse(sql).map_err(|_| LoadError::InvalidSql)?;
    if parsed.requires_transaction_control_or_copy_stream() {
        return Err(LoadError::Unsupported);
    }
    // The scanner returns the text after the two dashes, including its leading space.
    const KEY: &str = "altersift:transaction";
    if !sql.contains(KEY) {
        return Ok(Transaction::PerFile);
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
    Ok(mode)
}

/// Both databases are at the same revision. The owner must call
/// `sandbox.finish()` even when applying the delta fails.
pub struct LoadedBase {
    pub sandbox: Sandbox,
    delta: std::ops::Range<usize>,
}

impl LoadedBase {
    pub fn apply_delta(
        &self,
        check_run: impl Fn() -> Result<(), LoadError>,
    ) -> Result<(), LoadError> {
        for index in self.delta.clone() {
            check_run()?;
            self.sandbox
                .apply_file(Database::Candidate, index)
                .map_err(|_| LoadError::Delta)?;
        }
        Ok(())
    }
}

/// The caller supplies the validated history and its new suffix in numeric
/// order. All files must be staged before the isolated container starts.
pub fn load_base(
    settings: &SessionSettings,
    migrations: &[Vec<u8>],
    fixture: &[u8],
    delta: &[Vec<u8>],
    check_run: impl Fn() -> Result<(), LoadError>,
) -> Result<LoadedBase, LoadError> {
    let fixture_index = migrations.len();
    let inputs = migrations
        .iter()
        .map(Vec::as_slice)
        .chain([fixture])
        .chain(delta.iter().map(Vec::as_slice));
    let mut files = Vec::with_capacity(migrations.len() + 1 + delta.len());
    for (index, bytes) in inputs.enumerate() {
        check_run()?;
        let transaction = validate(bytes)?;
        if index == fixture_index && transaction != Transaction::PerFile {
            return Err(LoadError::Directive);
        }
        files.push((bytes, transaction));
    }
    let delta = fixture_index + 1..files.len();
    check_run()?;
    let sandbox = Sandbox::start_with_sql(settings, files)?;
    let replay = |database| {
        for index in 0..=fixture_index {
            check_run()?;
            if sandbox.apply_file(database, index).is_err() {
                return Err(if index == fixture_index {
                    LoadError::Fixture(database)
                } else {
                    LoadError::Migration(database)
                });
            }
        }
        Ok(())
    };
    for database in [Database::Baseline, Database::Candidate] {
        if let Err(error) = replay(database) {
            sandbox.finish()?;
            return Err(error);
        }
    }
    Ok(LoadedBase { sandbox, delta })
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
            assert_eq!(validate(file.as_bytes()), Ok(Transaction::Autocommit));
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
        assert_eq!(validate(file), Ok(Transaction::PerFile));
    }
}
