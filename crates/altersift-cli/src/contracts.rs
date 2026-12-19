//! Keep deployed and candidate queries separate, even at identical paths.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::config::{Config, invalid};
use crate::git::Snapshot;

const MAX_CONTRACT_BYTES: usize = 1024 * 1024;
type Queries = BTreeMap<PathBuf, Vec<u8>>;

pub struct Contracts {
    pub base: Queries,
    pub head: Queries,
}

impl Contracts {
    pub fn load(config: &Config, base: &Snapshot<'_>, head: &Snapshot<'_>) -> io::Result<Self> {
        let root = config.contract_directory();
        let base = queries(base, &root)
            .map_err(|e| invalid(format!("--base contracts.directory: {e}")))?;
        for (index, directory) in config.service_directories().enumerate() {
            if !base.keys().any(|path| path.parent() == Some(&directory)) {
                return Err(invalid(format!(
                    "--base contracts.required_services[{index}] has no SQL contracts. Commit a query for this service in the base revision."
                )));
            }
        }
        let head = queries(head, &root)
            .map_err(|e| invalid(format!("--head contracts.directory: {e}")))?;
        Ok(Self { base, head })
    }
}

fn queries(snapshot: &Snapshot<'_>, root: &Path) -> io::Result<Queries> {
    snapshot.check_directory(root)?;
    let mut queries = Queries::new();
    for entry in snapshot.files_under(root) {
        let relative = entry?;
        if !relative.ends_with(b".sql") {
            continue;
        }
        let relative =
            std::str::from_utf8(relative).map_err(|_| invalid("contract paths must be UTF-8"))?;
        // Only <service>/<operation>.sql is a contract. Include optional services.
        let Some((service, file)) = relative.split_once('/') else {
            continue;
        };
        if service.is_empty() || file == ".sql" || file.contains('/') {
            continue;
        }
        let path = root.join(relative);
        let bytes = snapshot
            .read(path.as_os_str().as_encoded_bytes(), MAX_CONTRACT_BYTES)?
            .ok_or_else(|| invalid("missing contract blob"))?;
        queries.insert(path, bytes);
    }
    Ok(queries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inputs::{Inputs, Mode};
    use crate::support::Repo;
    use std::fs;

    #[test]
    fn preserves_deployed_bytes_even_when_queries_are_replaced_or_deleted() {
        let repo = Repo::billing();
        let billing = Path::new("db/queries/billing/get_customer.sql");
        let reporting = Path::new("db/queries/reporting/get_total.sql");
        let optional = Path::new("db/queries/worker/job.sql");
        let original = fs::read(repo.0.join(billing)).unwrap();
        let removed = fs::read(repo.0.join(reporting)).unwrap();
        let extra = b"SELECT $1::int\r\n";
        fs::create_dir_all(repo.0.join("db/queries/worker/nested")).unwrap();
        fs::write(repo.0.join(optional), extra).unwrap();
        for ignored in [
            "root.sql",
            "worker/nested/deep.sql",
            "worker/.sql",
            "worker/notes",
        ] {
            fs::write(repo.0.join("db/queries").join(ignored), "ignored").unwrap();
        }
        repo.commit("deployed with optional worker");

        let changed = b"SELECT $1::text\n";
        fs::write(repo.0.join(billing), changed).unwrap();
        fs::remove_file(repo.0.join(reporting)).unwrap();
        fs::remove_file(repo.0.join(optional)).unwrap();
        let yaml = repo.0.join("altersift.yml");
        let candidate = fs::read_to_string(&yaml)
            .unwrap()
            .replace("db/queries", "elsewhere");
        fs::write(yaml, candidate).unwrap();
        repo.commit("replace one contract and delete two");
        fs::write(repo.0.join(billing), "uncommitted").unwrap();

        let inputs = Inputs::load(&repo.0, "HEAD~1", "HEAD").unwrap();
        let contracts = inputs.evidence(Mode::Check).unwrap().contracts.unwrap();
        assert_eq!(contracts.base.len(), 3);
        assert!(contracts.base[billing] == original);
        assert!(contracts.base[reporting] == removed);
        assert!(contracts.base[optional] == extra);
        assert_eq!(contracts.head.len(), 1);
        assert!(contracts.head[billing] == changed);
        assert!(inputs.evidence(Mode::Diff).unwrap().contracts.is_none());
    }
}
