//! Inputs shared by both sides of a comparison.

use std::io;
use std::path::Path;

use altersift_core::Revision;

use crate::config::{self, Config, invalid};
use crate::git::Snapshot;
use crate::migrations::{self, Migration};

const MAX_FIXTURE_BYTES: usize = 1024 * 1024;

pub enum Mode {
    Diff,
    Check,
}

pub struct Inputs<'a> {
    pub base: Snapshot<'a>,
    pub head: Snapshot<'a>,
    pub config: Config,
    pub fixture: Vec<u8>,
    pub base_migrations: Vec<Migration>,
    pub head_migrations: Vec<Migration>,
}

impl<'a> Inputs<'a> {
    pub fn load(root: &'a Path, base: &str, head: &str, mode: Mode) -> io::Result<Self> {
        let base = Snapshot::load(root, Revision::Base, base)?;
        let head = Snapshot::load(root, Revision::Head, head)?;
        let (config, fixture) = trusted_inputs(&base)?;
        let directory = config.migration_directory();
        let base_migrations = migrations::load(&base, &directory)
            .map_err(|e| invalid(format!("--base migrations.directory: {e}")))?;
        let head_migrations = migrations::load(&head, &directory)
            .map_err(|e| invalid(format!("--head migrations.directory: {e}")))?;
        let inputs = Self {
            base,
            head,
            config,
            fixture,
            base_migrations,
            head_migrations,
        };
        if let Mode::Check = mode {
            inputs.require_contracts()?;
        }
        Ok(inputs)
    }

    /// Check presence only. SQL parsing and preparation happen in later stages.
    fn require_contracts(&self) -> io::Result<()> {
        for (index, directory) in self.config.service_directories().enumerate() {
            let found = self.base.file_names(&directory).any(|name| {
                name.strip_suffix(b".sql")
                    .is_some_and(|stem| !stem.is_empty())
            });
            if !found {
                return Err(invalid(format!(
                    "--base contracts.required_services[{index}] has no SQL contracts. Commit a query for this service in the base revision."
                )));
            }
        }
        Ok(())
    }
}

// Deliberately take only the pinned base. Missing inputs must never fall
// back to a candidate's policy, a local file or the initialization template.
fn trusted_inputs(base: &Snapshot<'_>) -> io::Result<(Config, Vec<u8>)> {
    let yaml = base
        .read(b"altersift.yml", config::MAX_BYTES)
        .map_err(|e| invalid(format!("--base altersift.yml: {e}")))?
        .ok_or_else(|| invalid(
            "No altersift.yml in the base revision. Run 'altersift init' and commit the configuration before comparing."
        ))?;
    let text =
        std::str::from_utf8(&yaml).map_err(|_| invalid("--base altersift.yml must be UTF-8"))?;
    let config = config::parse(text).map_err(|e| invalid(format!("--base altersift.yml: {e}")))?;
    for (field, directory) in config.directories() {
        base.check_directory(&directory)
            .map_err(|e| invalid(format!("--base {field}: {e}")))?;
    }
    let path = config.fixture_path();
    if let Some(parent) = path.parent() {
        base.check_directory(parent)
            .map_err(|e| invalid(format!("--base fixtures.file: {e}")))?;
    }
    let fixture = base
        .read(path.as_os_str().as_encoded_bytes(), MAX_FIXTURE_BYTES)
        .map_err(|e| invalid(format!("--base fixtures.file: {e}")))?
        .ok_or_else(|| invalid(
            "--base fixtures.file is missing. Commit the synthetic fixture in the base revision."
        ))?;
    Ok((config, fixture))
}
