use std::time::Duration;

use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SettingsError {
    #[error("postgres.search_path needs nonempty schema names of at most 63 bytes")]
    SearchPath,
    #[error("limits.{0} must be between 1 and 2147483647 milliseconds")]
    Timeout(&'static str),
}

/// PostgreSQL session defaults from the trusted revision.
#[derive(Debug, PartialEq, Eq)]
pub struct SessionSettings {
    pub(crate) path: String,
    pub(crate) statement_ms: i32,
    pub(crate) lock_ms: i32,
}

impl SessionSettings {
    pub fn new(
        schemas: &[String],
        statement_timeout: Duration,
        lock_timeout: Duration,
    ) -> Result<Self, SettingsError> {
        // PostgreSQL truncates longer identifiers, potentially resolving a different schema.
        if schemas.is_empty()
            || schemas
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 63 || s.contains('\0'))
        {
            return Err(SettingsError::SearchPath);
        }
        let path = schemas
            .iter()
            .map(|s| format!("\"{}\"", s.replace('"', "\"\"")))
            .collect::<Vec<_>>()
            .join(", ");
        Ok(Self {
            path,
            statement_ms: milliseconds("statement_timeout", statement_timeout)?,
            lock_ms: milliseconds("lock_timeout", lock_timeout)?,
        })
    }
}

fn milliseconds(field: &'static str, duration: Duration) -> Result<i32, SettingsError> {
    i32::try_from(duration.as_millis())
        .ok()
        .filter(|&ms| ms > 0 && Duration::from_millis(ms as u64) == duration)
        .ok_or(SettingsError::Timeout(field))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_preserves_schema_boundaries_and_case() {
        let schemas = [r#"Invoice, "Current""#.into(), "public".into()];
        let settings =
            SessionSettings::new(&schemas, Duration::from_secs(1), Duration::from_millis(1))
                .unwrap();
        assert_eq!(settings.path, r#""Invoice, ""Current""", "public""#);
        assert_eq!((settings.statement_ms, settings.lock_ms), (1000, 1));
    }

    #[test]
    fn rejects_timeouts_that_could_be_disabled_or_truncated() {
        for invalid in [
            Duration::ZERO,
            Duration::from_micros(1500),
            Duration::from_millis(i32::MAX as u64 + 1),
        ] {
            assert_eq!(
                milliseconds("lock_timeout", invalid),
                Err(SettingsError::Timeout("lock_timeout"))
            );
        }
    }
}
