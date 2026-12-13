// Copyright (c) 2026 100monkeys.ai
// SPDX-License-Identifier: AGPL-3.0
//! # Every stored profile starts with no aegis tools (migration 084)
//!
//! Every profile governs the `aegis` family (P1, least permissions): an
//! `aegis.` tool is admitted only by an `aegis` pattern of its list.
//! Migration 084 removes every `aegis.` pattern from every stored profile's
//! `tools`, so each profile is None for aegis until its person grants it,
//! and touches no other pattern, their order, or any other column.
//!
//! Runs the migrations before 084 in a fresh schema of the Postgres at
//! `AEGIS_DATABASE_URL` (or `DATABASE_URL`), stores profiles, then runs 084
//! and every later one; skipped without a database.

use sqlx::postgres::{PgPool, PgPoolOptions};
use sqlx::{Executor, Row};

/// The migrations in order, split before the first whose number is `at`.
fn migrations_split_at(at: &str) -> (Vec<std::path::PathBuf>, Vec<std::path::PathBuf>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../cli/migrations");
    let mut migrations: Vec<_> = std::fs::read_dir(dir)
        .expect("the migrations")
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|e| e == "sql"))
        .collect();
    migrations.sort();
    migrations.into_iter().partition(|p| {
        p.file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n < at)
    })
}

async fn run(pool: &PgPool, migrations: &[std::path::PathBuf]) {
    for migration in migrations {
        let sql = std::fs::read_to_string(migration).unwrap();
        pool.execute(sql.as_str())
            .await
            .unwrap_or_else(|e| panic!("{}: {e}", migration.display()));
    }
}

/// A pool whose every connection works in a fresh, empty schema.
async fn fresh_schema() -> Option<PgPool> {
    let url = std::env::var("AEGIS_DATABASE_URL")
        .or_else(|_| std::env::var("DATABASE_URL"))
        .ok()?;
    let schema = format!("profaegis_{}", uuid::Uuid::new_v4().simple());
    let admin = PgPoolOptions::new()
        .max_connections(1)
        .connect(&url)
        .await
        .ok()?;
    admin
        .execute(format!("CREATE SCHEMA {schema}").as_str())
        .await
        .expect("create schema");
    let search_path = format!("SET search_path TO {schema}, public");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .after_connect(move |conn, _| {
            let sql = search_path.clone();
            Box::pin(async move {
                conn.execute(sql.as_str()).await?;
                Ok(())
            })
        })
        .connect(&url)
        .await
        .expect("connect in schema");
    Some(pool)
}

async fn store(pool: &PgPool, name: &str, tools: serde_json::Value) -> uuid::Uuid {
    let id = uuid::Uuid::new_v4();
    sqlx::query(
        "INSERT INTO profiles (id, tenant_id, user_sub, name, tools, instructions) \
         VALUES ($1, 'u-test', 'owner', $2, $3, 'kept')",
    )
    .bind(id)
    .bind(name)
    .bind(tools)
    .execute(pool)
    .await
    .expect("a profile");
    id
}

async fn stored(pool: &PgPool, id: uuid::Uuid) -> (serde_json::Value, Option<String>) {
    let row = sqlx::query("SELECT tools, instructions FROM profiles WHERE id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .expect("the profile");
    (row.get("tools"), row.get("instructions"))
}

/// 084 strips only the `aegis.` patterns, keeping every other one in its
/// order; a list with none, and the empty list, are left as they were.
#[tokio::test]
async fn migration_084_strips_only_aegis_patterns() {
    let Some(pool) = fresh_schema().await else {
        eprintln!("skipped: no AEGIS_DATABASE_URL or DATABASE_URL");
        return;
    };
    let (before, from_084) = migrations_split_at("084_");
    run(&pool, &before).await;
    let mixed = store(
        &pool,
        "mixed",
        serde_json::json!(["mail.*", "aegis.host_state.apply", "github.*", "aegis.*"]),
    )
    .await;
    let only_aegis = store(&pool, "only", serde_json::json!(["aegis.secret.write"])).await;
    let none = store(
        &pool,
        "none",
        serde_json::json!(["mail.reply", "aegisx.list"]),
    )
    .await;
    let empty = store(&pool, "empty", serde_json::json!([])).await;
    run(&pool, &from_084).await;

    let kept = Some("kept".to_string());
    assert_eq!(
        [
            stored(&pool, mixed).await,
            stored(&pool, only_aegis).await,
            stored(&pool, none).await,
            stored(&pool, empty).await,
        ],
        [
            (serde_json::json!(["mail.*", "github.*"]), kept.clone()),
            (serde_json::json!([]), kept.clone()),
            (
                serde_json::json!(["mail.reply", "aegisx.list"]),
                kept.clone()
            ),
            (serde_json::json!([]), kept),
        ],
        "migration 084 did not strip exactly the aegis. patterns"
    );
    // Idempotent, like every migration after 033.
    run(&pool, &from_084).await;
    assert_eq!(
        stored(&pool, mixed).await.0,
        serde_json::json!(["mail.*", "github.*"])
    );
}
