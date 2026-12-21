//! Replay a single trusted snapshot on both sides of a comparison.

use altersift_sandbox::{Database, Sandbox, SandboxError, SessionSettings};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LoadError {
    #[error(transparent)]
    Sandbox(#[from] SandboxError),
    #[error("base migrations and fixture must contain valid UTF-8 SQL for PostgreSQL 17")]
    InvalidSql,
    #[error("explicit transaction control and COPY streams are unsupported in base SQL")]
    Unsupported,
    #[error("PostgreSQL check interrupted")]
    Interrupted,
    #[error("run timeout exceeded")]
    Timeout,
    #[error("cannot apply a base migration in {0}")]
    Migration(Database),
    #[error("cannot load the base fixture in {0}")]
    Fixture(Database),
}

fn validate(bytes: &[u8]) -> Result<(), LoadError> {
    let sql = std::str::from_utf8(bytes).map_err(|_| LoadError::InvalidSql)?;
    let parsed = altersift_parser::parse(sql).map_err(|_| LoadError::InvalidSql)?;
    if parsed.requires_transaction_control_or_copy_stream() {
        return Err(LoadError::Unsupported);
    }
    Ok(())
}

/// The caller supplies validated numeric history order. No candidate inputs
/// enter this step. Return the live pair for subsequent comparison stages.
pub fn load_base(
    settings: &SessionSettings,
    migrations: &[Vec<u8>],
    fixture: &[u8],
    check_run: impl Fn() -> Result<(), LoadError>,
) -> Result<Sandbox, LoadError> {
    let files = migrations.iter().map(Vec::as_slice).chain([fixture]);
    for bytes in files.clone() {
        check_run()?;
        validate(bytes)?;
    }
    check_run()?;
    let sandbox = Sandbox::start_with_sql(settings, files)?;
    let replay = |database| {
        for index in 0..=migrations.len() {
            check_run()?;
            if sandbox.apply_file(database, index).is_err() {
                return Err(if index == migrations.len() {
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
    Ok(sandbox)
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
}
