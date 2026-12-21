//! Keep an ownership marker even if Testcontainers fails before returning a handle.

use testcontainers::{
    Container, ContainerRequest, ImageExt,
    bollard::{
        Docker, body_full,
        errors::Error as DockerError,
        query_parameters::{RemoveContainerOptionsBuilder, UploadToContainerOptionsBuilder},
    },
    core::client::docker_client_instance,
    runners::SyncRunner,
};
use testcontainers_modules::postgres::Postgres;
use tokio_tar::{Builder, Header};

use crate::{CLEANUP_TIMEOUT, SandboxError, SqlFile, cleanup, remove};

const RUN_LABEL: &str = "org.altersift.run";

pub(super) fn start<'a>(
    request: ContainerRequest<Postgres>,
    files: impl IntoIterator<Item = SqlFile<'a>>,
    check_run: &impl Fn() -> Result<(), SandboxError>,
) -> Result<Container<Postgres>, SandboxError> {
    check_run()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| SandboxError::Start)?;
    let docker = runtime
        .block_on(docker_client_instance())
        .map_err(|_| SandboxError::Start)?;
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|_| SandboxError::Start)?;
    let run = hex::encode(nonce);
    let name = format!("altersift-{run}");
    let request = request
        .with_container_name(&name)
        .with_label(RUN_LABEL, &run);
    check_run()?;
    let Ok(container) = request.start() else {
        // Docker may have created the container before start() returned an error.
        cleanup(CLEANUP_TIMEOUT, move || {
            runtime.block_on(recover(&docker, &name, &run))
        })?;
        check_run()?;
        return Err(SandboxError::Start);
    };

    // Copy only after obtaining the handle. Testcontainers' with_copy_to
    // runs all transfers before start() yields control to the caller.
    let staged = runtime.block_on(stage(&docker, container.id(), files, check_run));
    if let Err(error) = staged {
        remove(container)?;
        return Err(error);
    }
    Ok(container)
}

async fn recover(docker: &Docker, name: &str, run: &str) -> bool {
    let info = match docker.inspect_container(name, None).await {
        Ok(info) => info,
        Err(DockerError::DockerResponseServerError {
            status_code: 404, ..
        }) => return true,
        Err(_) => return false,
    };
    let labels = info.config.and_then(|config| config.labels);
    if labels
        .as_ref()
        .and_then(|l| l.get(RUN_LABEL))
        .map(String::as_str)
        != Some(run)
    {
        // A name collision does not give us ownership.
        return true;
    }
    let Some(id) = info.id else { return false };
    let options = RemoveContainerOptionsBuilder::new()
        .force(true)
        .v(true)
        .build();
    matches!(
        docker.remove_container(&id, Some(options)).await,
        Ok(())
            | Err(DockerError::DockerResponseServerError {
                status_code: 404,
                ..
            })
    )
}

async fn stage<'a>(
    docker: &Docker,
    id: &str,
    files: impl IntoIterator<Item = SqlFile<'a>>,
    check_run: &impl Fn() -> Result<(), SandboxError>,
) -> Result<(), SandboxError> {
    let setup = [
        ("provision.sql", include_bytes!("provision.sql").as_slice()),
        (
            "privileges.sql",
            include_bytes!("privileges.sql").as_slice(),
        ),
    ];
    for (name, bytes) in setup {
        check_run()?;
        upload(docker, id, name, bytes).await?;
    }
    for (index, file) in files.into_iter().enumerate() {
        check_run()?;
        let script = file.script();
        check_run()?;
        upload(docker, id, &format!("input-{index}.sql"), &script).await?;
    }
    Ok(())
}

async fn upload(docker: &Docker, id: &str, name: &str, bytes: &[u8]) -> Result<(), SandboxError> {
    let mut archive = Builder::new(Vec::new());
    let mut header = Header::new_gnu();
    header.set_mode(0o644);
    header.set_size(bytes.len() as u64);
    header.set_cksum();
    archive
        .append_data(&mut header, name, bytes)
        .await
        .map_err(|_| SandboxError::Stage)?;
    let tar = archive
        .into_inner()
        .await
        .map_err(|_| SandboxError::Stage)?;
    let options = UploadToContainerOptionsBuilder::new().path("/tmp").build();
    docker
        .upload_to_container(id, Some(options), body_full(tar.into()))
        .await
        .map_err(|_| SandboxError::Stage)
}
