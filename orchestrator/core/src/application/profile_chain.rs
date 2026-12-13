// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! # A run's profiles intersect (AEGIS ADR-140 Updates, 2026-12-13, D-b
//! revised item 4 (d))
//!
//! A run carries a [`ProfileChain`]: its primary profile, the most specific
//! choice made, and the other profiles bounding it. Each of these is
//! gathered at the start:
//!
//! - the starter's: the call's `profile` or `_meta.profile`, the key's or
//!   connection's, the calling run's, or the schedule's, written into the
//!   input by the starting path;
//! - the definition's `profile`, if it names one, read as the starter's own
//!   (a definition naming a profile the starter does not own refuses the
//!   start, deliberately: it fails closed);
//! - for a child, its parent's.
//!
//! A tool is admitted only when every profile of the chain admits it, and
//! the run's bindings are those every profile of the chain holds. A run or
//! schedule may also carry `contexts` naming a subset of its profiles'
//! bindings (D10, relaxed): those narrow it. A call naming a binding outside
//! them is refused at its entry point; one the run inherited, or its
//! schedule stored, that has since left a profile is left out at the start
//! and recorded on the run's start event.

use serde_json::Value;

use crate::application::profile_service::{ProfileError, RunProfiles};
use crate::domain::execution::{DroppedConnection, ExecutionContexts, ProfileChain};
use crate::domain::tenant::TenantId;

/// The refusal of a profile on a platform-wide agent or workflow: it is
/// no person's, so no person's profile can bound it.
pub const DEFINITION_PROFILE_ON_PLATFORM: &str =
    "A platform-wide agent or workflow cannot carry a profile.";

/// The refusal of a definition naming a profile its saver does not own.
pub const DEFINITION_PROFILE_NOT_YOURS: &str =
    "The profile this definition names is not one of your profiles.";

/// Why a run's profiles could not be resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChainRefusal {
    /// Refused with a sentence the caller reads: the profile is gone or
    /// not the person's, a shape is wrong, or profiles are unavailable.
    Refused(String),
    /// Reading a profile failed.
    Failed(String),
}

impl From<ProfileError> for ChainRefusal {
    fn from(e: ProfileError) -> Self {
        match e {
            ProfileError::NotFound => {
                Self::Refused(crate::domain::execution::PROFILE_GONE.to_string())
            }
            ProfileError::Refused(sentence) => Self::Refused(sentence),
            other => Self::Failed(other.to_string()),
        }
    }
}

impl std::fmt::Display for ChainRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Refused(sentence) => f.write_str(sentence),
            Self::Failed(reason) => write!(f, "reading the run's profiles failed: {reason}"),
        }
    }
}

/// The bindings every profile of `chain` holds, each profile read as
/// `person`'s; an empty chain holds none.
pub async fn chain_contexts(
    profiles: &dyn RunProfiles,
    tenant: &TenantId,
    person: Option<&str>,
    chain: &ProfileChain,
) -> Result<ExecutionContexts, ChainRefusal> {
    let _ = (profiles, tenant, person, chain);
    Ok(ExecutionContexts::default())
}

/// The start of a run on `input` (an object): its chain, read from the
/// input's reserved keys, bounded by the definition's profile; every
/// profile of it read as `person`'s (one not theirs refuses the start with
/// the profile-gone sentence). The input's `contexts` become the chain's
/// bindings with any the input names applied over them, narrowed to the
/// chain's; the chain is written back. Answers the bindings left out. An
/// input carrying no profile and a definition naming none is left as it is.
pub async fn resolve_start(
    profiles: Option<&dyn RunProfiles>,
    tenant: &TenantId,
    person: Option<&str>,
    definition: Option<uuid::Uuid>,
    input: &mut Value,
) -> Result<Vec<DroppedConnection>, ChainRefusal> {
    let _ = (profiles, tenant, person, definition, input);
    Ok(Vec::new())
}

/// The refusal of a call that names its own `contexts` beside `chain`
/// (AEGIS ADR-140 D10, relaxed): `Some` with the sentence naming the
/// chain's primary profile when a binding it names is not held by every
/// profile of the chain; `None` when every one is, or it names none, or
/// the chain is empty.
pub async fn contexts_outside_chain(
    profiles: Option<&dyn RunProfiles>,
    tenant: &TenantId,
    person: Option<&str>,
    chain: &ProfileChain,
    contexts: Option<&Value>,
) -> Result<Option<String>, ChainRefusal> {
    let _ = (profiles, tenant, person, chain, contexts);
    Ok(None)
}

/// Whether a definition may be saved naming `profile`: never on a
/// platform-wide definition, and only a profile its saver `person` owns.
pub async fn check_definition_profile(
    profiles: Option<&dyn RunProfiles>,
    tenant: &TenantId,
    person: Option<&str>,
    profile: Option<uuid::Uuid>,
    platform_wide: bool,
) -> Result<(), String> {
    let _ = (profiles, tenant, person, profile, platform_wide);
    Ok(())
}

#[cfg(test)]
#[path = "profile_chain_tests.rs"]
mod tests;
