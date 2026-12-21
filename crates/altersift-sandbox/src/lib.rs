//! Probe a fresh PostgreSQL server without accepting a database address or user SQL.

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
    #[error("cannot remove the temporary PostgreSQL container")]
    Cleanup,
}

fn postgres() -> ContainerRequest<Postgres> {
    Postgres::default()
        .with_tag(IMAGE_TAG)
        .with_label("org.altersift.sandbox", "postgres")
        .with_user("postgres")
        .with_cmd(["-c", "listen_addresses="])
        .with_host_config_modifier(|host| {
            host.network_mode = Some("none".into());
            host.publish_all_ports = Some(false);
            host.memory = Some(512 * 1024 * 1024);
            host.nano_cpus = Some(1_000_000_000);
        })
}

/// Check the live server after the image's initialization server has stopped.
pub fn probe() -> Result<ServerInfo, SandboxError> {
    // Only use the local Docker socket. Never send Docker credentials over HTTP.
    if std::env::var_os("DOCKER_HOST")
        .is_some_and(|host| !host.as_encoded_bytes().starts_with(b"unix:///"))
    {
        return Err(SandboxError::DockerHost);
    }
    let request = postgres();
    let image = request.descriptor();
    let container = request.start().map_err(|_| SandboxError::Start)?;
    let version = server_version(&container);
    container.rm().map_err(|_| SandboxError::Cleanup)?;
    Ok(ServerInfo {
        image,
        version_num: version?,
    })
}

fn server_version(container: &Container<Postgres>) -> Result<u32, SandboxError> {
    // Use only the Unix socket inside this container, even if the caller has PG* set.
    let command = ExecCommand::new([
        "psql",
        "-XAtw",
        "-h",
        "/var/run/postgresql",
        "-U",
        "postgres",
        "-d",
        "postgres",
        "-c",
        "SHOW server_version_num",
    ])
    .with_cmd_ready_condition(CmdWaitFor::exit_code(0));
    let output = container
        .exec(command)
        .and_then(|mut result| result.stdout_to_vec())
        .map_err(|_| SandboxError::Version)?;
    parse_version(&output)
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
