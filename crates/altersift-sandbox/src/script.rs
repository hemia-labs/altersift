//! Only fixed psql commands and hex reach the client command parser.

use std::fmt::Write;

use crate::{SandboxError, Transaction};

pub struct SqlFile<'a> {
    pub statements: Vec<&'a [u8]>,
    pub transaction: Transaction,
}

impl SqlFile<'_> {
    pub(super) fn script(self) -> Vec<u8> {
        let mut script =
            String::from("\\o /dev/null\n\\set VERBOSITY sqlstate\n\\set SHOW_CONTEXT never\n");
        if self.transaction == Transaction::PerFile {
            script.push_str("BEGIN;\n");
        }
        // Every query has an immediate error check. Exiting psql on the first
        // failure also rolls back the open transaction without a follow-up query.
        script.push_str("\\set ON_ERROR_STOP off\n");
        for (index, bytes) in self.statements.into_iter().enumerate() {
            writeln!(
                script,
                "SELECT pg_catalog.convert_from(pg_catalog.decode('{}', 'hex'), 'UTF8') \\gexec",
                hex::encode(bytes)
            )
            .unwrap();
            stop_on_failure(&mut script, index + 1);
        }
        if self.transaction == Transaction::PerFile {
            script.push_str("COMMIT;\n");
            stop_on_failure(&mut script, "commit");
        }
        script.push_str("\\echo ok\n");
        script.into_bytes()
    }
}

fn stop_on_failure(script: &mut String, point: impl std::fmt::Display) {
    writeln!(
        script,
        "\\if :ERROR\n\\echo failed {point}\n\\quit\n\\endif"
    )
    .unwrap();
}

// In psql 17, a failed query inside gexec can leave :SQLSTATE empty.
// Accept only the SQLSTATE-only diagnostic for this script. Never propagate
// stderr, notices, SQL, or a result row to the caller.
pub(super) fn failure(path: &str, stdout: &[u8], stderr: &[u8]) -> SandboxError {
    let Some(point) = std::str::from_utf8(stdout)
        .ok()
        .and_then(|s| s.strip_prefix("failed ")?.strip_suffix('\n'))
    else {
        return SandboxError::Execute;
    };
    let statement = match point {
        "commit" => None,
        value => match value.parse::<usize>() {
            Ok(n) if n > 0 => Some(n),
            _ => return SandboxError::Execute,
        },
    };
    let prefix = format!("psql:{path}:");
    let state = std::str::from_utf8(stderr).ok().and_then(|log| {
        log.lines().find_map(|line| {
            let (number, code) = line.strip_prefix(&prefix)?.split_once(": ERROR:")?;
            number.parse::<usize>().ok()?;
            Some(code.trim())
        })
    });
    match state {
        Some(code)
            if code.len() == 5
                && code != "00000"
                && code
                    .bytes()
                    .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit()) =>
        {
            SandboxError::Sql {
                statement,
                sqlstate: code.to_owned(),
            }
        }
        _ => SandboxError::Execute,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_a_failure_marker_and_the_first_server_code_for_this_file() {
        let log = b"psql:x:1: NOTICE:  00000\npsql:x:2: ERROR:  42P01\npsql:x:3: ERROR:  25P02\n";
        assert_eq!(
            failure("x", b"failed 2\n", log),
            SandboxError::Sql {
                statement: Some(2),
                sqlstate: "42P01".into()
            }
        );
        for (output, errors) in [
            (
                b"failed 1\n".as_slice(),
                b"psql:x:2: ERROR:  private_value\n".as_slice(),
            ),
            (b"failed 1\n", b"psql:y:2: ERROR:  23505\n"),
            (b"failed 0\n", log),
            (b"failed 1\n", b""),
            (b"unexpected", log),
        ] {
            assert_eq!(failure("x", output, errors), SandboxError::Execute);
        }
    }
}
