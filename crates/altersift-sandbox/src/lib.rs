//! Provision a fresh PostgreSQL server without accepting a database address.

mod session;

pub use session::{SessionSettings, SettingsError};

use testcontainers::{
    Container, ContainerRequest, ImageExt,
    core::{CmdWaitFor, ExecCommand},
    runners::SyncRunner,
};
use testcontainers_modules::postgres::Postgres;
use thiserror::Error;

// Multi-platform index from docs/compatibility.md. Docker selects the platform.
const IMAGE_TAG: &str =
    "17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8";

#[derive(Debug, PartialEq, Eq)]
pub struct ServerInfo {
    pub image: String,
    pub version_num: u32,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SandboxError {
    #[error("use a local Docker Unix socket for temporary PostgreSQL")]
    DockerHost,
    #[error("cannot start temporary PostgreSQL 17. Check local Docker and the pinned image.")]
    Start,
    #[error("cannot read the temporary PostgreSQL server version")]
    Version,
    #[error("expected PostgreSQL 17, got server_version_num {0}")]
    UnsupportedVersion(u32),
    #[error("cannot provision temporary PostgreSQL databases and roles")]
    Provision,
    #[error("cannot verify temporary PostgreSQL session settings")]
    Session,
    #[error("cannot run the staged SQL file")]
    Execute,
    #[error("cannot remove the temporary PostgreSQL container")]
    Cleanup,
}

fn postgres() -> ContainerRequest<Postgres> {
    Postgres::default()
        .with_tag(IMAGE_TAG)
        .with_label("org.altersift.sandbox", "postgres")
        .with_user("postgres")
        .with_cap_drop("ALL")
        .with_security_opt("no-new-privileges")
        .with_cmd(["-c", "listen_addresses=", "-c", "timezone=UTC"])
        .with_copy_to(
            "/tmp/provision.sql",
            include_bytes!("provision.sql").to_vec(),
        )
        .with_copy_to(
            "/tmp/privileges.sql",
            include_bytes!("privileges.sql").to_vec(),
        )
        .with_host_config_modifier(|host| {
            host.network_mode = Some("none".into());
            host.publish_all_ports = Some(false);
            host.memory = Some(512 * 1024 * 1024);
            host.pids_limit = Some(128);
            host.nano_cpus = Some(1_000_000_000);
        })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Database {
    Baseline,
    Candidate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transaction {
    PerFile,
    Autocommit,
}

impl std::fmt::Display for Database {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Baseline => "baseline",
            Self::Candidate => "candidate",
        })
    }
}

/// Owns both databases. The bootstrap connection is used only for fixed setup SQL.
pub struct Sandbox {
    container: Container<Postgres>,
    info: ServerInfo,
}

impl Sandbox {
    pub fn start(settings: &SessionSettings) -> Result<Self, SandboxError> {
        Self::start_with_sql(settings, [])
    }

    /// Stage files by ordinal without mounting a checkout or passing SQL in argv.
    pub fn start_with_sql<'a>(
        settings: &SessionSettings,
        files: impl IntoIterator<Item = (&'a [u8], Transaction)>,
    ) -> Result<Self, SandboxError> {
        // Only use the local Docker socket. Never send Docker credentials over HTTP.
        if std::env::var_os("DOCKER_HOST")
            .is_some_and(|host| !host.as_encoded_bytes().starts_with(b"unix:///"))
        {
            return Err(SandboxError::DockerHost);
        }
        let mut request = postgres();
        for (index, (bytes, transaction)) in files.into_iter().enumerate() {
            let (begin, commit) = match transaction {
                Transaction::PerFile => ("BEGIN;\n", "COMMIT;\n"),
                Transaction::Autocommit => ("", ""),
            };
            // Only hex enters psql's input language. \gexec sends the decoded
            // text directly to PostgreSQL, without expanding client commands.
            let script = format!(
                "\\o /dev/null\n{begin}SELECT pg_catalog.convert_from(pg_catalog.decode('{}', 'hex'), 'UTF8') \\gexec\n{commit}",
                hex::encode(bytes)
            );
            request = request.with_copy_to(format!("/tmp/input-{index}.sql"), script.into_bytes());
        }
        let image = request.descriptor();
        let container = request.start().map_err(|_| SandboxError::Start)?;
        match provision(&container, settings) {
            Ok(version_num) => Ok(Self {
                container,
                info: ServerInfo { image, version_num },
            }),
            Err(error) => {
                container.rm().map_err(|_| SandboxError::Cleanup)?;
                Err(error)
            }
        }
    }

    pub fn container_id(&self) -> &str {
        self.container.id()
    }

    /// Use a fresh migration login so session changes cannot affect the next file.
    pub fn apply_file(&self, database: Database, index: usize) -> Result<(), SandboxError> {
        let path = format!("/tmp/input-{index}.sql");
        self.container
            .exec(psql(
                "altersift_migrator",
                &database.to_string(),
                "-f",
                &path,
            ))
            .map(|_| ())
            .map_err(|_| SandboxError::Execute)
    }

    pub fn finish(self) -> Result<ServerInfo, SandboxError> {
        self.container.rm().map_err(|_| SandboxError::Cleanup)?;
        Ok(self.info)
    }
}

fn psql(user: &str, database: &str, option: &str, value: &str) -> ExecCommand {
    ExecCommand::new([
        "psql",
        "-XqAtw",
        "-v",
        "ON_ERROR_STOP=1",
        "-h",
        "/var/run/postgresql",
        "-U",
        user,
        "-d",
        database,
        option,
        value,
    ])
    .with_cmd_ready_condition(CmdWaitFor::exit_code(0))
}

fn provision(
    container: &Container<Postgres>,
    settings: &SessionSettings,
) -> Result<u32, SandboxError> {
    let output = container
        .exec(psql(
            "postgres",
            "postgres",
            "-c",
            "SHOW server_version_num",
        ))
        .and_then(|mut result| result.stdout_to_vec())
        .map_err(|_| SandboxError::Version)?;
    let version = parse_version(&output)?;

    let setup = psql("postgres", "postgres", "-f", "/tmp/provision.sql").with_env_vars([
        ("ALTERSIFT_SEARCH_PATH", settings.path.clone()),
        // Only validated integer milliseconds enter the startup options.
        (
            "PGOPTIONS",
            format!(
                "-c search_path=pg_catalog -c statement_timeout={} -c lock_timeout={}",
                settings.statement_ms, settings.lock_ms
            ),
        ),
    ]);
    container.exec(setup).map_err(|_| SandboxError::Provision)?;

    // Role defaults take effect at login. SET ROLE alone would not apply them.
    for database in ["baseline", "candidate"] {
        for (user, read_only) in [("altersift_migrator", "off"), ("altersift_reader", "on")] {
            let command = psql(
                user,
                database,
                "-c",
                "
                SELECT current_database(), session_user, current_user,
                       current_setting('TimeZone'), current_setting('transaction_read_only'),
                       (SELECT setting FROM pg_settings WHERE name = 'statement_timeout'),
                       (SELECT setting FROM pg_settings WHERE name = 'lock_timeout'),
                       current_setting('search_path')",
            );
            let actual = container
                .exec(command)
                .and_then(|mut result| result.stdout_to_vec())
                .map_err(|_| SandboxError::Session)?;
            let expected = format!(
                "{database}|{user}|{user}|UTC|{read_only}|{}|{}|{}\n",
                settings.statement_ms, settings.lock_ms, settings.path
            );
            if actual != expected.as_bytes() {
                return Err(SandboxError::Session);
            }
        }
    }
    Ok(version)
}

fn parse_version(output: &[u8]) -> Result<u32, SandboxError> {
    let version = std::str::from_utf8(output)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
        .ok_or(SandboxError::Version)?;
    if version / 10_000 != 17 {
        return Err(SandboxError::UnsupportedVersion(version));
    }
    Ok(version)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_only_postgres_17() {
        assert_eq!(parse_version(b"170000\n"), Ok(170000));
        assert_eq!(parse_version(b"170012\n"), Ok(170012));
        for version in [160012, 180000] {
            assert_eq!(
                parse_version(version.to_string().as_bytes()),
                Err(SandboxError::UnsupportedVersion(version))
            );
        }
    }

    #[test]
    fn rejects_missing_or_malformed_output_without_echoing_it() {
        for output in [b"".as_slice(), b"170012\nprivate", b"17.12", b"\xff"] {
            assert_eq!(parse_version(output), Err(SandboxError::Version));
        }
    }
}
