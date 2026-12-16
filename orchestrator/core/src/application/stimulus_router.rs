// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! # The stimulus router's deterministic route (ADR-021, `POST /v1/stimuli`)
//!
//! A caller names the workflow a stimulus starts, by name and optionally
//! version, in the tenant the caller's token is in. The run acts as the
//! token's person: the body names no person, and nothing in it can.
//!
//! The contract, agreed with Carbon Forge (its ADR-0216 D2, 2026-12-16):
//!
//! - The body is `{source, idempotency_key, route: {workflow:
//!   "<name>[@<version>]"}, content: {event, input, trees, proposed}}`.
//! - A key is accepted once per (tenant, source, key) for 24 hours. A repeat
//!   answers 200 with the first answer and starts nothing.
//! - An accepted stimulus answers 202 `{stimulus_id, workflow_execution_id,
//!   html_url}`. A refused one answers 4xx `{error, reason}`.
//! - `proposed: true` is refused (422) until a proposal's restrictions are
//!   enforced: no vault, no environment, read-only tree access.
//!
//! The workflow's input is the content without `proposed`: `{event, input,
//! trees}`.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::application::start_workflow_execution::{
    StartWorkflowExecutionRequest, StartWorkflowExecutionUseCase,
};
use crate::domain::iam::UserIdentity;
use crate::domain::shared_kernel::{StimulusId, TenantId};

/// How long a key holds its first answer.
pub const RECEIPT_TTL_HOURS: i64 = 24;

/// The longest idempotency key accepted.
pub const MAX_IDEMPOTENCY_KEY_LEN: usize = 128;

/// The refusal of a proposed run, verbatim as agreed.
pub const PROPOSED_RUN_REASON: &str = "This run was not started: it is a proposed change, and AEGIS does not yet run proposed changes under their restrictions (no vault, no environment, read-only tree access).";

/// `POST /v1/stimuli`'s body.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StimulusRequest {
    pub source: String,
    pub idempotency_key: String,
    pub route: StimulusRoute,
    #[serde(default)]
    pub content: StimulusContent,
}

/// Where the stimulus goes: a registered workflow, `<name>[@<version>]`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StimulusRoute {
    pub workflow: String,
}

/// What the stimulus carries into the run.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StimulusContent {
    #[serde(default)]
    pub event: Value,
    #[serde(default)]
    pub input: Value,
    #[serde(default)]
    pub trees: Value,
    #[serde(default)]
    pub proposed: bool,
}

/// The answer to an accepted stimulus, and to every repeat of its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StimulusReceipt {
    pub stimulus_id: StimulusId,
    pub workflow_execution_id: String,
    pub html_url: Option<String>,
}

/// What the router answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StimulusAnswer {
    /// 202: the stimulus started its workflow.
    Accepted(StimulusReceipt),
    /// 200: the key was accepted before; nothing new was started.
    Repeated(StimulusReceipt),
}

/// A refused stimulus: its status and `{error, reason}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StimulusRefusal {
    pub status: u16,
    pub error: &'static str,
    pub reason: String,
}

impl StimulusRefusal {
    fn new(status: u16, error: &'static str, reason: impl Into<String>) -> Self {
        Self {
            status,
            error,
            reason: reason.into(),
        }
    }
}

/// The key a receipt is held under.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReceiptKey {
    pub tenant_id: TenantId,
    pub source: String,
    pub idempotency_key: String,
}

/// What reserving a key found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reservation {
    /// The key is now held for this stimulus.
    Fresh,
    /// The key was held, within its 24 hours, by an earlier stimulus; the
    /// execution is absent while that stimulus is still starting.
    Held {
        stimulus_id: StimulusId,
        workflow_execution_id: Option<String>,
    },
}

/// The receipts the router keeps, one per (tenant, source, key), each held
/// for [`RECEIPT_TTL_HOURS`].
#[async_trait]
pub trait StimulusReceipts: Send + Sync {
    /// Holds `key` for `stimulus_id`, unless an unexpired receipt holds it.
    async fn reserve(
        &self,
        key: &ReceiptKey,
        stimulus_id: StimulusId,
    ) -> anyhow::Result<Reservation>;
    /// Records the execution the stimulus holding `key` started.
    async fn complete(&self, key: &ReceiptKey, workflow_execution_id: &str) -> anyhow::Result<()>;
    /// Lets `key` go: the stimulus holding it started nothing.
    async fn release(&self, key: &ReceiptKey) -> anyhow::Result<()>;
}

/// The router: validates a stimulus, accepts its key once, and starts the
/// named workflow as the token's person in the token's tenant.
pub struct StimulusRouter {
    receipts: Arc<dyn StimulusReceipts>,
    workflows: Arc<dyn StartWorkflowExecutionUseCase>,
    /// Zaru's web origin, for a run's page; absent where none is configured.
    web_origin: Option<String>,
}

impl StimulusRouter {
    pub fn new(
        receipts: Arc<dyn StimulusReceipts>,
        workflows: Arc<dyn StartWorkflowExecutionUseCase>,
        web_origin: Option<String>,
    ) -> Self {
        Self {
            receipts,
            workflows,
            web_origin,
        }
    }

    /// Routes one stimulus for `person` in `tenant`.
    pub async fn route(
        &self,
        tenant: &TenantId,
        person: &UserIdentity,
        request: StimulusRequest,
    ) -> Result<StimulusAnswer, StimulusRefusal> {
        let _ = (
            tenant,
            person,
            request,
            &self.receipts,
            &self.workflows,
            &self.web_origin,
        );
        Err(StimulusRefusal::new(501, "not_routed", "not routed"))
    }
}

/// Receipts held in memory, for a node with no database and for tests.
#[derive(Default)]
pub struct InMemoryStimulusReceipts {
    held: tokio::sync::Mutex<
        std::collections::HashMap<
            ReceiptKey,
            (StimulusId, Option<String>, chrono::DateTime<chrono::Utc>),
        >,
    >,
}

impl InMemoryStimulusReceipts {
    /// Ages `key`'s receipt by `hours`, as if it were held that much earlier.
    pub async fn age(&self, key: &ReceiptKey, hours: i64) {
        if let Some(entry) = self.held.lock().await.get_mut(key) {
            entry.2 -= chrono::Duration::hours(hours);
        }
    }
}

#[async_trait]
impl StimulusReceipts for InMemoryStimulusReceipts {
    async fn reserve(
        &self,
        key: &ReceiptKey,
        stimulus_id: StimulusId,
    ) -> anyhow::Result<Reservation> {
        let mut held = self.held.lock().await;
        let now = chrono::Utc::now();
        if let Some((id, execution, at)) = held.get(key) {
            if now - *at < chrono::Duration::hours(RECEIPT_TTL_HOURS) {
                return Ok(Reservation::Held {
                    stimulus_id: *id,
                    workflow_execution_id: execution.clone(),
                });
            }
        }
        held.insert(key.clone(), (stimulus_id, None, now));
        Ok(Reservation::Fresh)
    }

    async fn complete(&self, key: &ReceiptKey, workflow_execution_id: &str) -> anyhow::Result<()> {
        if let Some(entry) = self.held.lock().await.get_mut(key) {
            entry.1 = Some(workflow_execution_id.to_string());
        }
        Ok(())
    }

    async fn release(&self, key: &ReceiptKey) -> anyhow::Result<()> {
        self.held.lock().await.remove(key);
        Ok(())
    }
}

#[cfg(test)]
#[path = "stimulus_router_tests.rs"]
mod tests;

// Keeps the request type's builder in one place for the handler and tests.
impl StimulusRequest {
    /// Splits `route.workflow` into its name and optional version.
    pub fn workflow_and_version(&self) -> (&str, Option<&str>) {
        match self.route.workflow.split_once('@') {
            Some((name, version)) => (name, Some(version)),
            None => (self.route.workflow.as_str(), None),
        }
    }
}

#[allow(dead_code)]
fn start_request(
    name: &str,
    version: Option<&str>,
    tenant: &TenantId,
    input: Value,
) -> StartWorkflowExecutionRequest {
    StartWorkflowExecutionRequest {
        workflow_id: name.to_string(),
        input,
        blackboard: None,
        version: version.map(str::to_string),
        tenant_id: Some(tenant.clone()),
        security_context_name: None,
        intent: None,
    }
}
