// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! The stimulus router's receipts in PostgreSQL (`stimulus_receipts`,
//! migration 090): one per (tenant, source, key), held for 24 hours by the
//! database clock.

use async_trait::async_trait;
use sqlx::postgres::PgPool;

use crate::application::stimulus_router::{
    ReceiptKey, Reservation, StimulusReceipts, RECEIPT_TTL_HOURS,
};
use crate::domain::shared_kernel::StimulusId;

pub struct PostgresStimulusReceipts {
    pool: PgPool,
}

impl PostgresStimulusReceipts {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl StimulusReceipts for PostgresStimulusReceipts {
    async fn reserve(
        &self,
        key: &ReceiptKey,
        stimulus_id: StimulusId,
    ) -> anyhow::Result<Reservation> {
        let _ = (key, stimulus_id, &self.pool, RECEIPT_TTL_HOURS);
        anyhow::bail!("stimulus receipts are not stored")
    }

    async fn complete(&self, key: &ReceiptKey, workflow_execution_id: &str) -> anyhow::Result<()> {
        let _ = (key, workflow_execution_id);
        anyhow::bail!("stimulus receipts are not stored")
    }

    async fn release(&self, key: &ReceiptKey) -> anyhow::Result<()> {
        let _ = key;
        anyhow::bail!("stimulus receipts are not stored")
    }
}
