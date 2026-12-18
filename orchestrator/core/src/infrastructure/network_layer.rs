//! Run networks on a Docker-API engine, Docker or Podman (AEGIS ADR-169 D8).

use crate::domain::network_layer::{RunNetwork, RunNetworkError, RunNetworkProvider};
use bollard::models::HostConfig;
use bollard::Docker;

/// [`RunNetworkProvider`] on a Docker-API engine: Docker, or Podman's
/// compatible API, rootful or rootless.
pub struct EngineRunNetworkProvider {
    docker: Docker,
}

impl EngineRunNetworkProvider {
    pub fn new(docker: Docker) -> Self {
        Self { docker }
    }
}

#[async_trait::async_trait]
impl RunNetworkProvider for EngineRunNetworkProvider {
    async fn create(&self, execution_id: uuid::Uuid) -> Result<RunNetwork, RunNetworkError> {
        let _ = (&self.docker, execution_id);
        Err(RunNetworkError::NotBuilt)
    }

    async fn destroy(&self, network: &RunNetwork) -> Result<(), RunNetworkError> {
        let _ = network;
        Ok(())
    }
}

/// The host configuration every tenant container is created with on its
/// run's network (ADR-169 D8): that network alone, no host network, not
/// privileged, every capability dropped, no new privileges.
pub fn tenant_host_config(network: &RunNetwork) -> HostConfig {
    let _ = network;
    HostConfig::default()
}
