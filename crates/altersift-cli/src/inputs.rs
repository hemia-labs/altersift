//! Inputs shared by both sides of a comparison.

use std::io;
use std::path::Path;

use altersift_core::{Migration, Revision};

use crate::config::{self, Config, invalid};
use crate::contracts::Contracts;
use crate::git::Snapshot;
use crate::migrations;

const MAX_FIXTURE_BYTES: usize = 1024 * 1024;

#[derive(Clone, Copy)]
pub enum Mode {
    Diff,
    Check,
}

pub struct Inputs<'a> {
    pub base: Snapshot<'a>,
    pub head: Snapshot<'a>,
    pub config: Config,
    pub base_migrations: Vec<Migration>,
    pub base_sql: Vec<Vec<u8>>,
    pub head_migrations: Vec<Migration>,
    pub delta_sql: Vec<Vec<u8>>,
}

pub struct Evidence {
    pub fixture: Vec<u8>,
    pub contracts: Option<Contracts>,
}

impl<'a> Inputs<'a> {
    pub fn load(root: &'a Path, base: &str, head: &str) -> io::Result<Self> {
        let base = Snapshot::load(root, Revision::Base, base)?;
        let head = Snapshot::load(root, Revision::Head, head)?;
        let config = trusted_config(&base)?;
        let directory = config.migration_directory();
        let deployed = migrations::load(&base, &directory, 0)
            .map_err(|e| invalid(format!("--base migrations.directory: {e}")))?;
        let candidate = migrations::load(&head, &directory, deployed.entries.len())
            .map_err(|e| invalid(format!("--head migrations.directory: {e}")))?;
        Ok(Self {
            base,
            head,
            config,
            base_migrations: deployed.entries,
            base_sql: deployed.sql,
            head_migrations: candidate.entries,
            delta_sql: candidate.sql,
        })
    }

    /// Independent input failures must not hide confirmed history findings.
    pub fn evidence(&self, mode: Mode) -> io::Result<Evidence> {
        for (field, directory) in self.config.directories() {
            self.base
                .check_directory(&directory)
                .map_err(|e| invalid(format!("--base {field}: {e}")))?;
        }
        let fixture = trusted_fixture(&self.base, &self.config)?;
        let contracts = match mode {
            Mode::Diff => None,
            Mode::Check => Some(Contracts::load(&self.config, &self.base, &self.head)?),
        };
        Ok(Evidence { fixture, contracts })
    }
}

// Deliberately take only the pinned base. Missing inputs must never fall
// back to a candidate's policy, a local file or the initialization template.
fn trusted_config(base: &Snapshot<'_>) -> io::Result<Config> {
    let yaml = base
        .read(b"altersift.yml", config::MAX_BYTES)
        .map_err(|e| invalid(format!("--base altersift.yml: {e}")))?
        .ok_or_else(|| invalid(
            "No altersift.yml in the base revision. Run 'altersift init' and commit the configuration before comparing."
        ))?;
    let text =
        std::str::from_utf8(&yaml).map_err(|_| invalid("--base altersift.yml must be UTF-8"))?;
    config::parse(text).map_err(|e| invalid(format!("--base altersift.yml: {e}")))
}

fn trusted_fixture(base: &Snapshot<'_>, config: &Config) -> io::Result<Vec<u8>> {
    let path = config.fixture_path();
    if let Some(parent) = path.parent() {
        base.check_directory(parent)
            .map_err(|e| invalid(format!("--base fixtures.file: {e}")))?;
    }
    base
        .read(path.as_os_str().as_encoded_bytes(), MAX_FIXTURE_BYTES)
        .map_err(|e| invalid(format!("--base fixtures.file: {e}")))?
        .ok_or_else(|| invalid(
            "--base fixtures.file is missing. Commit the synthetic fixture in the base revision."
        ))
}
