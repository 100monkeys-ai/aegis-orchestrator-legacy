// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! # The `aegis` presets (P1, least permissions)
//!
//! Every profile governs the `aegis` family: an `aegis.` tool is admitted
//! only by an `aegis` pattern of the profile's allow-list. A person grants
//! them a preset at a time, or one by one, through the profile's own
//! `PATCH /v1/profiles/{id}` from their own session; no tool grants.
//!
//! The orchestrator owns which tools each preset holds. A preset member the
//! person's security context does not admit is simply not offered. No
//! preset holds a tool that reveals a secret, deletes or removes anything,
//! lands or pushes, runs a schedule out of turn, or reads the node's system
//! state: such a tool is granted only by name, never in one click.
//!
//! When a profile refuses an `aegis.` tool, the refusal carries an
//! [`AegisAccess`] beside its sentence, in `error.needs` (Zaru ADR-0070's
//! shape), so a client can offer the grant.

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// The family every profile governs.
pub const AEGIS_FAMILY: &str = "aegis";

/// `AegisAccess::kind`.
pub const AEGIS_ACCESS_KIND: &str = "aegis_access";

/// One preset: its key, its display name and its members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AegisPreset {
    pub key: &'static str,
    pub name: &'static str,
    pub tools: &'static [&'static str],
}

/// Every preset, in the order a picker shows them.
pub const PRESETS: &[AegisPreset] = &[];

/// The presets a person with no `aegis` entry at all is offered together.
pub const FIRST_TIME_PRESETS: &[&str] = &[];

/// The preset holding `tool`, if any.
pub fn preset_of(_tool: &str) -> Option<&'static str> {
    None
}

/// Whether `tool` is of the `aegis` family.
pub fn is_aegis_tool(tool: &str) -> bool {
    tool.strip_prefix("aegis.")
        .is_some_and(|rest| !rest.is_empty())
}

/// The profile an [`AegisAccess`] names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AegisAccessProfile {
    pub id: Uuid,
    pub name: Option<String>,
}

/// What a client is told when a profile refuses an `aegis.` tool: the tool,
/// the profile, the preset holding it, and whether one click grants it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AegisAccess {
    /// Always [`AEGIS_ACCESS_KIND`].
    pub kind: String,
    pub tool: String,
    pub profile: AegisAccessProfile,
    /// The preset's key, `null` for a tool no preset holds.
    pub preset: Option<String>,
    /// Whether granting the preset grants the tool: false when `preset` is
    /// null (a reveal, a destructive or an operator tool).
    pub one_click: bool,
    /// Present, `true`, when the profile has no `aegis` entry at all.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub first_time: bool,
    /// The presets the grant offers, in order.
    pub suggested_presets: Vec<String>,
}

impl AegisAccess {
    /// The access a refusal of `tool` by the profile `id` (named `name`)
    /// offers; `first_time` when its list has no `aegis` entry.
    pub fn new(tool: &str, id: Uuid, name: Option<String>, first_time: bool) -> Self {
        let _ = first_time;
        Self {
            kind: AEGIS_ACCESS_KIND.to_string(),
            tool: tool.to_string(),
            profile: AegisAccessProfile { id, name },
            preset: None,
            one_click: false,
            first_time: false,
            suggested_presets: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::infrastructure::tool_router::ToolRouter;

    /// The five presets, by key and display name.
    #[test]
    fn the_presets_are_named() {
        let named: Vec<(&str, &str)> = PRESETS.iter().map(|p| (p.key, p.name)).collect();
        assert_eq!(
            named,
            vec![
                ("platform", "Platform plumbing (read-only)"),
                ("authoring", "Agent and workflow authoring"),
                ("run", "Run and schedule"),
                ("infrastructure", "Infrastructure"),
                ("secrets", "Secrets"),
            ]
        );
        assert_eq!(FIRST_TIME_PRESETS, &["platform", "run"]);
        assert_eq!(preset_of("aegis.task.list"), Some("platform"));
        assert_eq!(preset_of("aegis.workflow.create"), Some("authoring"));
        assert_eq!(preset_of("aegis.task.execute"), Some("run"));
        assert_eq!(preset_of("aegis.host_state.apply"), Some("infrastructure"));
        assert_eq!(preset_of("aegis.secret.write"), Some("secrets"));
        assert_eq!(preset_of("aegis.secret.reveal"), None);
    }

    /// No preset holds a reveal, a delete or removal, the land or push
    /// tools, a schedule's out-of-turn run, or the node's system tools; a
    /// member is held by one preset only, and is a real built-in tool.
    #[test]
    fn no_preset_holds_a_forbidden_tool() {
        let catalogue: Vec<String> = ToolRouter::builtin_dispatchers()
            .into_iter()
            .map(|d| d.name)
            .collect();
        let mut wrong = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for preset in PRESETS {
            for tool in preset.tools {
                let forbidden = *tool == "aegis.secret.reveal"
                    || tool.ends_with(".delete")
                    || *tool == "aegis.edge.ring.delete"
                    || *tool == "aegis.task.remove"
                    || *tool == "aegis.schedule.run_now"
                    || *tool == "aegis.git.land"
                    || *tool == "aegis.git.push"
                    || tool.starts_with("aegis.system.");
                if forbidden {
                    wrong.push(format!("{}: {tool} is forbidden", preset.key));
                }
                if !seen.insert(*tool) {
                    wrong.push(format!("{}: {tool} is in two presets", preset.key));
                }
                if !catalogue.iter().any(|name| name == tool) {
                    wrong.push(format!("{}: {tool} is not a built-in tool", preset.key));
                }
            }
        }
        assert!(
            PRESETS.len() == 5 && wrong.is_empty(),
            "the presets are wrong: {wrong:?}"
        );
    }

    /// Only a read-only tool may be in `platform` (the live
    /// `@aegis:plumbing` admits it unseen): every member is marked
    /// read-only on its definition, and none reveals, deletes or is a
    /// system tool. Adding a tool not marked read-only fails here.
    #[test]
    fn every_platform_member_is_read_only() {
        let platform = PRESETS
            .iter()
            .find(|p| p.key == "platform")
            .expect("the platform preset");
        let wrong: Vec<&str> = platform
            .tools
            .iter()
            .copied()
            .filter(|tool| {
                !ToolRouter::builtin_is_read_only(tool)
                    || *tool == "aegis.secret.reveal"
                    || tool.ends_with(".delete")
                    || tool.starts_with("aegis.system.")
            })
            .collect();
        assert!(
            wrong.is_empty(),
            "platform members not marked read-only, or forbidden: {wrong:?}"
        );
    }

    /// A grant comes only from the person's own session, through the
    /// profile's PATCH: no built-in tool changes a profile.
    #[test]
    fn no_tool_grants_a_profile_its_tools() {
        let granting: Vec<String> = ToolRouter::builtin_dispatchers()
            .into_iter()
            .map(|d| d.name)
            .filter(|name| name.contains("profile") || name.contains("grant"))
            .collect();
        assert!(
            granting.is_empty(),
            "built-in tools that could change a profile: {granting:?}"
        );
    }

    /// One click grants a preset's tool; a tool no preset holds is offered
    /// by name only. A profile with no `aegis` entry is offered platform
    /// and run together, with the tool's own preset.
    #[test]
    fn the_access_offers_the_tools_preset() {
        let id = Uuid::new_v4();
        let run = AegisAccess::new("aegis.task.execute", id, Some("Ops".into()), false);
        assert_eq!(
            (
                run.preset.as_deref(),
                run.one_click,
                run.first_time,
                run.suggested_presets.clone()
            ),
            (Some("run"), true, false, vec!["run".to_string()])
        );
        let reveal = AegisAccess::new("aegis.secret.reveal", id, None, false);
        assert_eq!(
            (reveal.preset, reveal.one_click, reveal.suggested_presets),
            (None, false, Vec::<String>::new())
        );
        let first = AegisAccess::new("aegis.host_state.apply", id, None, true);
        assert_eq!(
            (first.first_time, first.suggested_presets),
            (
                true,
                vec![
                    "platform".to_string(),
                    "run".to_string(),
                    "infrastructure".to_string()
                ]
            )
        );
        let json =
            serde_json::to_value(AegisAccess::new("aegis.task.list", id, None, false)).unwrap();
        assert!(json.get("first_time").is_none(), "{json}");
        assert_eq!(json["kind"], "aegis_access");
    }
}
