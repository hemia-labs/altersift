//! Ordered migration inventories from pinned Git trees.

use std::io;
use std::path::Path;

use altersift_core::Migration;
use sha2::{Digest, Sha256};

use crate::config::invalid;
use crate::git::Snapshot;

const MAX_MIGRATION_BYTES: usize = 1024 * 1024;

pub struct Inventory {
    pub entries: Vec<Migration>,
    pub sql: Vec<Vec<u8>>,
}

/// Hash every file, but retain SQL only for the suffix needed for execution.
/// The history check must still confirm the entire prefix before replay.
pub fn load(snapshot: &Snapshot<'_>, directory: &Path, sql_from: usize) -> io::Result<Inventory> {
    snapshot.check_directory(directory)?;
    let mut files = Vec::new();
    for entry in snapshot.files_under(directory) {
        let relative = entry?;
        // A case variant such as ".UP.SQL" must not silently disappear from history.
        if !relative
            .last_chunk::<4>()
            .is_some_and(|ext| ext.eq_ignore_ascii_case(b".sql"))
            || relative.ends_with(b".down.sql")
        {
            continue;
        }
        let relative =
            std::str::from_utf8(relative).map_err(|_| invalid("migration paths must be UTF-8"))?;
        let name = relative.rsplit_once('/').map_or(relative, |(_, name)| name);
        let version = parse_version(name)?;
        files.push((version, directory.join(relative)));
    }
    // Keep ties for the history validator, with a reproducible order for diagnostics.
    files.sort_unstable();
    let mut entries = Vec::with_capacity(files.len());
    let mut sql = Vec::new();
    for (index, (version, path)) in files.into_iter().enumerate() {
        let bytes = snapshot
            .read(path.as_os_str().as_encoded_bytes(), MAX_MIGRATION_BYTES)?
            .ok_or_else(|| invalid("missing migration blob"))?;
        entries.push(Migration {
            version,
            path,
            sha256: Sha256::digest(&bytes).into(),
        });
        if index >= sql_from {
            sql.push(bytes);
        }
    }
    Ok(Inventory { entries, sql })
}

fn parse_version(name: &str) -> io::Result<u64> {
    let bad_name = || invalid("expected <numeric version>_<description>.up.sql");
    let (digits, description) = name
        .strip_suffix(".up.sql")
        .and_then(|stem| stem.split_once('_'))
        .ok_or_else(bad_name)?;
    if !digits.bytes().all(|b| b.is_ascii_digit())
        || description.trim().is_empty()
        || description.contains(char::is_control)
    {
        return Err(bad_name());
    }
    digits.parse().map_err(|_| bad_name())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::Inputs;
    use crate::support::Repo;
    use std::fmt::Write;
    use std::fs;

    fn hex(hash: &[u8; 32]) -> String {
        let mut output = String::new();
        for byte in hash {
            write!(output, "{byte:02x}").unwrap();
        }
        output
    }

    #[test]
    fn orders_versions_numerically_and_hashes_original_committed_bytes() {
        let repo = Repo::billing();
        let dir = repo.0.join("db/migrations");
        let file = dir.join("2_amount.up.sql");
        fs::write(&file, b"SELECT 1;\n").unwrap();
        fs::write(dir.join("10_later.up.sql"), b"SELECT 1;\r\n").unwrap();
        fs::write(dir.join("README.md"), b"notes").unwrap();
        fs::write(
            dir.join("2_amount.down.sql"),
            vec![0; MAX_MIGRATION_BYTES + 1],
        )
        .unwrap();
        repo.commit("deployed");

        fs::write(&file, b"\xef\xbb\xbfSELECT 1;\r\n").unwrap();
        fs::create_dir(dir.join("more")).unwrap();
        fs::write(dir.join("more/0002_repeat.up.sql"), b"SELECT 1;\n").unwrap();
        let yaml = repo.0.join("altersift.yml");
        let changed = fs::read_to_string(&yaml)
            .unwrap()
            .replace("db/migrations", "other");
        fs::write(yaml, changed).unwrap();
        repo.commit("change encoding and add another numeric 2");
        fs::write(&file, b"uncommitted").unwrap();

        let inputs = Inputs::load(&repo.0, "HEAD~1", "HEAD").unwrap();
        assert_eq!(inputs.base_sql[1], b"SELECT 1;\n");
        assert_eq!(inputs.base_sql[2], b"SELECT 1;\r\n");
        let base = inputs.base_migrations;
        let head = inputs.head_migrations;
        assert_eq!(
            base.iter().map(|m| m.version).collect::<Vec<_>>(),
            [1, 2, 10]
        );
        assert_eq!(
            head.iter().map(|m| m.version).collect::<Vec<_>>(),
            [1, 2, 2, 10]
        );
        assert_eq!(head[1].path, Path::new("db/migrations/2_amount.up.sql"));
        assert_eq!(
            head[2].path,
            Path::new("db/migrations/more/0002_repeat.up.sql")
        );
        assert_eq!(base[2], head[3]);
        assert_eq!(base[1].sha256, head[2].sha256);
        // Independent shasum -a 256 values for LF, CRLF, and UTF-8 BOM + CRLF.
        assert_eq!(
            hex(&base[1].sha256),
            "b4e0497804e46e0a0b0b8c31975b062152d551bac49c3c2e80932567b4085dcd"
        );
        assert_eq!(
            hex(&base[2].sha256),
            "d3cd5042f97738960d802ad6b3a548dfa18152215118ba18f04493bc6944b0e4"
        );
        assert_eq!(
            hex(&head[1].sha256),
            "1ffc3c6acdbb610bcc942c606c787270e7c9d149c473e9d9aaa4fe597d5e402d"
        );
    }

    #[test]
    fn rejects_ambiguous_names_and_version_overflow() {
        assert_eq!(parse_version("0002_add_invoice_fields.up.sql").unwrap(), 2);
        for name in [
            "invoice.sql",
            "1.up.sql",
            "1_.up.sql",
            "1_  .up.sql",
            "_x.up.sql",
            "+1_x.up.sql",
            "-1_x.up.sql",
            "1a_x.up.sql",
            "1_x.UP.SQL",
            "1_x\n.up.sql",
            "18446744073709551616_x.up.sql",
        ] {
            assert!(parse_version(name).is_err(), "{name:?}");
        }
    }
}
