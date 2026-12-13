// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! `aegis host-state list|get|plan|apply` and `aegis provider-state
//! list|get|plan|apply`: each runs its `aegis.host_state.*` or
//! `aegis.provider_state.*` tool over a SEAL session in the workspace, never
//! a REST action route (ADR-157: every action runs through SEAL). A plan or
//! apply the orchestrator gates waits for the person's answer in Zaru, under
//! Approvals, then prints what it came to.

use std::time::Duration;

use anyhow::Result;
use clap::Subcommand;
use serde_json::Value;

use crate::daemon::seal_client::SealSession;
use crate::output::OutputFormat;

/// Which declared state a command acts on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// A HostState: the declared state of a set of edge hosts.
    Host,
    /// A ProviderState: declared objects at a provider.
    Provider,
}

#[derive(Debug, Subcommand)]
pub enum StateCommand {
    /// List the workspace's active states.
    List,
    /// Show one state by name: its active version and manifest.
    Get { name: String },
    /// Report what applying the state would change; changes nothing.
    Plan {
        name: String,
        /// How long to wait for your answer and the run, in seconds.
        #[arg(long, default_value_t = 3600)]
        wait_seconds: u64,
    },
    /// Converge to the state. Exits non-zero if any host or resource failed.
    Apply {
        name: String,
        /// How long to wait for your answer and the run, in seconds.
        #[arg(long, default_value_t = 3600)]
        wait_seconds: u64,
    },
}

/// Run `cmd` for `family` on `session`, polling a gated call's card every
/// `every`; the tool's answer, or the run's record once approved.
pub(crate) async fn act(
    session: &SealSession,
    family: Family,
    cmd: StateCommand,
    every: Duration,
) -> Result<Value> {
    let _ = (session, family, cmd, every);
    anyhow::bail!("not built yet")
}

/// What `answer` shows, one line each.
pub(crate) fn lines(family: Family, answer: &Value) -> Vec<String> {
    let _ = (family, answer);
    Vec::new()
}

/// A finished plan or apply: an error when a host or resource failed.
pub(crate) fn outcome(family: Family, answer: &Value) -> Result<()> {
    let _ = (family, answer);
    Ok(())
}

pub async fn run(
    family: Family,
    cmd: StateCommand,
    host: &str,
    port: u16,
    output: OutputFormat,
) -> Result<()> {
    let _ = (family, cmd, host, port, output);
    anyhow::bail!("not built yet")
}

#[cfg(test)]
mod tests {
    use super::*;
    use aegis_orchestrator_core::domain::seal_session::EnvelopeVerifier;
    use aegis_orchestrator_core::infrastructure::seal::envelope::SealEnvelope;
    use base64::Engine;
    use clap::Parser;
    use serde_json::json;
    use std::sync::{Arc, Mutex};

    #[derive(Parser)]
    struct Cli {
        #[command(subcommand)]
        command: StateCommand,
    }

    /// How the fake answers a plan or apply.
    #[derive(Clone, Copy, Default, PartialEq)]
    enum Gate {
        /// Answered at once.
        #[default]
        Open,
        /// `approval_pending`, then approved with the run's record.
        Approved,
        /// `approval_pending`, then denied.
        Denied,
    }

    /// The fake orchestrator: SEAL attest and invoke, the person's
    /// approvals, and every other route recorded as `UNSEALED`.
    #[derive(Default)]
    struct Fake {
        gate: Gate,
        public_key: Vec<u8>,
        /// Each tool call's `params`, and whether its envelope verified.
        calls: Vec<(Value, bool)>,
        paths: Vec<String>,
    }
    type Shared = Arc<Mutex<Fake>>;

    fn host_run(check: bool, failed: bool) -> Value {
        json!({
            "name": "web", "version": 3, "check": check, "fleet_command_id": "f-1",
            "hosts": [
                {"node_id": "n-1", "ok": true, "report": {"changed": 2, "failed": 0}},
                if failed {
                    json!({"node_id": "n-2", "ok": false, "error": "package nginx: exit 100"})
                } else {
                    json!({"node_id": "n-2", "ok": true, "report": {"changed": 0, "failed": 0}})
                },
            ],
            "skipped": [["n-3", "Disconnected"]],
            "changed_hosts": 1, "failed_hosts": if failed { 1 } else { 0 },
        })
    }

    fn provider_run(check: bool) -> Value {
        json!({
            "name": "dns", "version": 2, "check": check, "changed": 1, "failed": 0,
            "resources": [
                {"id": "apex", "status": "ok", "diff": ""},
                {"id": "www", "status": "changed", "diff": "content: 1.2.3.4 -> 5.6.7.8"},
            ],
        })
    }

    fn answer(name: &str, arguments: &Value) -> Value {
        let named = arguments["name"].as_str().unwrap_or_default();
        match name {
            "aegis.host_state.list" => json!({"host_states": [
                {"name": "web", "version": 3, "status": "active", "resources": 4}]}),
            "aegis.host_state.get" => json!({"host_state":
                {"name": named, "version": 3, "status": "active", "resources": 4}}),
            "aegis.provider_state.list" => json!({"provider_states": [
                {"name": "dns", "version": 2, "status": "active", "provider": "cloudflare", "resources": 2}]}),
            "aegis.provider_state.get" => json!({"provider_state":
                {"name": named, "version": 2, "status": "active", "provider": "cloudflare", "resources": 2}}),
            "aegis.host_state.plan" => host_run(true, false),
            "aegis.host_state.apply" => host_run(false, false),
            "aegis.provider_state.plan" => provider_run(true),
            "aegis.provider_state.apply" => provider_run(false),
            other => json!({"error": format!("unknown tool {other}")}),
        }
    }

    async fn serve(gate: Gate) -> (Shared, SealSession) {
        use axum::extract::{Request, State};
        use axum::routing::{get, post};
        let fake: Shared = Default::default();
        fake.lock().unwrap().gate = gate;
        let app = axum::Router::new()
            .route(
                "/v1/seal/attest",
                post(
                    |State(f): State<Shared>, axum::Json(b): axum::Json<Value>| async move {
                        let mut f = f.lock().unwrap();
                        f.paths.push("attest".into());
                        f.public_key = base64::engine::general_purpose::STANDARD
                            .decode(b["public_key"].as_str().unwrap_or_default())
                            .unwrap_or_default();
                        axum::Json(json!({"status": "ok", "security_token": "t"}))
                    },
                ),
            )
            .route(
                "/v1/seal/invoke",
                post(
                    |State(f): State<Shared>, axum::Json(e): axum::Json<Value>| async move {
                        let mut f = f.lock().unwrap();
                        f.paths.push("invoke".into());
                        let envelope = SealEnvelope {
                            protocol: e["protocol"].as_str().unwrap_or_default().to_string(),
                            security_token: e["security_token"]
                                .as_str()
                                .unwrap_or_default()
                                .to_string()
                                .into(),
                            signature: e["signature"].as_str().unwrap_or_default().to_string(),
                            payload: e["payload"].clone(),
                            timestamp: e["timestamp"].as_str().unwrap_or_default().to_string(),
                        };
                        let signed = envelope.verify_signature(&f.public_key).is_ok();
                        let params = e["payload"]["params"].clone();
                        f.calls.push((params.clone(), signed));
                        let name = params["name"].as_str().unwrap_or_default();
                        let gated = name.ends_with(".plan") || name.ends_with(".apply");
                        if gated && f.gate != Gate::Open {
                            return axum::Json(
                                json!({"status": "approval_pending", "approval_id": "ap-7"}),
                            );
                        }
                        axum::Json(answer(name, &params["arguments"]))
                    },
                ),
            )
            .route(
                "/v1/tool-approvals",
                get(|State(f): State<Shared>| async move {
                    let mut f = f.lock().unwrap();
                    f.paths.push("approvals".into());
                    let (params, _) = f.calls.last().cloned().unwrap_or_default();
                    let view = match f.gate {
                        Gate::Denied => json!({"id": "ap-7", "status": "denied"}),
                        _ => json!({"id": "ap-7", "status": "approved_once",
                        "result": answer(
                            params["name"].as_str().unwrap_or_default(),
                            &params["arguments"],
                        )}),
                    };
                    axum::Json(json!({"requests": [view]}))
                }),
            )
            .fallback(|State(f): State<Shared>, request: Request| async move {
                f.lock().unwrap().paths.push(format!(
                    "UNSEALED {} {}",
                    request.method(),
                    request.uri().path()
                ));
                (axum::http::StatusCode::UNAUTHORIZED, "REST action route")
            })
            .with_state(fake.clone());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        let client = crate::daemon::DaemonClient::new("127.0.0.1", port)
            .unwrap()
            .with_auth("person-access-token".to_string())
            .with_tenant(Some("t-465fa94f-36a6-464b-b82d-88f2bc07b03e".to_string()));
        let session = SealSession::attest(client, "zaru-pro")
            .await
            .expect("attested");
        (fake, session)
    }

    fn plan(name: &str) -> StateCommand {
        StateCommand::Plan {
            name: name.into(),
            wait_seconds: 5,
        }
    }

    fn apply(name: &str) -> StateCommand {
        StateCommand::Apply {
            name: name.into(),
            wait_seconds: 5,
        }
    }

    const EVERY: Duration = Duration::from_millis(10);

    /// No call reached a route outside SEAL; every tool call was signed.
    fn sealed_only(fake: &Fake) {
        let unsealed: Vec<_> = fake
            .paths
            .iter()
            .filter(|p| p.starts_with("UNSEALED"))
            .collect();
        assert!(unsealed.is_empty(), "a REST route was called: {unsealed:?}");
        assert!(
            fake.calls.iter().all(|(_, signed)| *signed),
            "an envelope did not verify under the attested key"
        );
    }

    fn names(fake: &Fake) -> Vec<Value> {
        fake.calls.iter().map(|(p, _)| p["name"].clone()).collect()
    }

    #[tokio::test]
    async fn state_host_plan_and_apply_call_the_host_state_tools_over_seal() {
        let (fake, session) = serve(Gate::Open).await;
        let planned = act(&session, Family::Host, plan("web"), EVERY)
            .await
            .unwrap();
        assert_eq!(planned["check"], true);
        let applied = act(&session, Family::Host, apply("web"), EVERY)
            .await
            .unwrap();
        assert_eq!(applied["check"], false);
        let f = fake.lock().unwrap();
        sealed_only(&f);
        assert_eq!(
            names(&f),
            vec!["aegis.host_state.plan", "aegis.host_state.apply"]
        );
        assert_eq!(f.calls[0].0["arguments"], json!({"name": "web"}));
        assert_eq!(f.calls[1].0["arguments"], json!({"name": "web"}));
    }

    #[tokio::test]
    async fn state_provider_plan_and_apply_call_the_provider_state_tools_over_seal() {
        let (fake, session) = serve(Gate::Open).await;
        act(&session, Family::Provider, plan("dns"), EVERY)
            .await
            .unwrap();
        let applied = act(&session, Family::Provider, apply("dns"), EVERY)
            .await
            .unwrap();
        assert_eq!(applied["changed"], 1);
        let f = fake.lock().unwrap();
        sealed_only(&f);
        assert_eq!(
            names(&f),
            vec!["aegis.provider_state.plan", "aegis.provider_state.apply"]
        );
        assert_eq!(f.calls[0].0["arguments"], json!({"name": "dns"}));
        assert_eq!(f.calls[1].0["arguments"], json!({"name": "dns"}));
    }

    #[tokio::test]
    async fn state_list_and_get_call_their_tools_over_seal() {
        let (fake, session) = serve(Gate::Open).await;
        for family in [Family::Host, Family::Provider] {
            act(&session, family, StateCommand::List, EVERY)
                .await
                .unwrap();
            act(
                &session,
                family,
                StateCommand::Get { name: "web".into() },
                EVERY,
            )
            .await
            .unwrap();
        }
        let f = fake.lock().unwrap();
        sealed_only(&f);
        assert_eq!(
            names(&f),
            vec![
                "aegis.host_state.list",
                "aegis.host_state.get",
                "aegis.provider_state.list",
                "aegis.provider_state.get"
            ]
        );
        assert_eq!(f.calls[0].0["arguments"], json!({}));
        assert_eq!(f.calls[1].0["arguments"], json!({"name": "web"}));
    }

    #[tokio::test]
    async fn state_an_approved_apply_waits_for_the_card_and_answers_the_run() {
        for family in [Family::Host, Family::Provider] {
            let (fake, session) = serve(Gate::Approved).await;
            let record = act(&session, family, apply("web"), EVERY).await.unwrap();
            assert_eq!(record["check"], false, "{record}");
            let f = fake.lock().unwrap();
            sealed_only(&f);
            assert_eq!(f.calls.len(), 1, "the tool was called more than once");
            assert!(
                f.paths.iter().any(|p| p == "approvals"),
                "the card was not waited for"
            );
        }
    }

    #[tokio::test]
    async fn state_a_denied_plan_or_apply_is_an_error_and_changes_nothing() {
        for (family, cmd) in [
            (Family::Host, apply("web")),
            (Family::Provider, plan("dns")),
        ] {
            let (fake, session) = serve(Gate::Denied).await;
            let refused = act(&session, family, cmd, EVERY).await.unwrap_err();
            assert!(refused.to_string().contains("Declined"), "{refused}");
            let f = fake.lock().unwrap();
            sealed_only(&f);
            assert_eq!(f.calls.len(), 1);
            assert!(f.paths.iter().any(|p| p == "approvals"));
        }
    }

    #[test]
    fn state_an_apply_shows_each_host_and_fails_when_one_failed() {
        let run = host_run(false, true);
        assert_eq!(
            lines(Family::Host, &run),
            vec![
                "n-1: ok (2 changed)",
                "n-2: failed: package nginx: exit 100",
                "n-3: skipped: Disconnected",
            ]
        );
        let failed = outcome(Family::Host, &run).unwrap_err();
        assert!(
            failed.to_string().contains("1 of 2 hosts failed"),
            "{failed}"
        );
        assert!(outcome(Family::Host, &host_run(false, false)).is_ok());
    }

    #[test]
    fn state_a_provider_run_shows_each_resource_and_fails_when_one_failed() {
        let run = provider_run(true);
        assert_eq!(
            lines(Family::Provider, &run),
            vec!["apex: ok", "www: changed", "  content: 1.2.3.4 -> 5.6.7.8"]
        );
        assert!(outcome(Family::Provider, &run).is_ok());
        let failed = json!({"resources": [{"id": "www", "status": "failed", "diff": "403"}],
                            "failed": 1});
        assert!(outcome(Family::Provider, &failed).is_err());
    }

    #[test]
    fn state_a_listing_shows_one_line_per_state() {
        let hosts = answer("aegis.host_state.list", &json!({}));
        assert_eq!(
            lines(Family::Host, &hosts),
            vec!["web  v3  active  4 resources"]
        );
        let providers = answer("aegis.provider_state.list", &json!({}));
        assert_eq!(
            lines(Family::Provider, &providers),
            vec!["dns  v2  active  cloudflare  2 resources"]
        );
    }

    #[test]
    fn state_the_subcommands_parse() {
        let parsed = Cli::try_parse_from(["host-state", "apply", "web"]).unwrap();
        assert!(matches!(
            parsed.command,
            StateCommand::Apply { ref name, wait_seconds: 3600 } if name == "web"
        ));
        let parsed =
            Cli::try_parse_from(["provider-state", "plan", "dns", "--wait-seconds", "9"]).unwrap();
        assert!(matches!(
            parsed.command,
            StateCommand::Plan { ref name, wait_seconds: 9 } if name == "dns"
        ));
        assert!(Cli::try_parse_from(["host-state", "apply"]).is_err());
        assert!(matches!(
            Cli::try_parse_from(["host-state", "list"]).unwrap().command,
            StateCommand::List
        ));
    }
}
