//! Seed / demo reset logic shared by `cargo run --bin seed` and
//! `POST /api/demo/reset`.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::engine;
use crate::fixtures;
use crate::models::{Applicant, Application, MemoDocument};
use crate::scripted;

/// Truncates all demo tables and inserts the three seeded applicants.
pub async fn reset_and_seed(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        "TRUNCATE TABLE messages, transactions, documents, applications, monitoring_snapshots, applicants RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await?;
    seed(pool).await
}

/// Inserts the demo data. Order matters: applications are listed newest first,
/// so the HERO draft (Bu Rina) is inserted last to appear at the top.
pub async fn seed(pool: &PgPool) -> anyhow::Result<()> {
    let today = Utc::now().date_naive();
    seed_dedi(pool, today).await?;
    seed_sari(pool, today).await?;
    seed_hero(pool).await?;
    Ok(())
}

struct NewApplicant<'a> {
    name: &'a str,
    phone: &'a str,
    business_name: &'a str,
    business_type: &'a str,
    years_running: f64,
    location: &'a str,
    daily_min: i64,
    daily_max: i64,
    requested: i64,
    purpose: &'a str,
}

async fn insert_applicant(pool: &PgPool, a: NewApplicant<'_>) -> anyhow::Result<Applicant> {
    Ok(sqlx::query_as::<_, Applicant>(
        "INSERT INTO applicants (name, phone, business_name, business_type, years_running, location, \
         daily_revenue_min, daily_revenue_max, requested_amount, purpose) \
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10) RETURNING *",
    )
    .bind(a.name)
    .bind(a.phone)
    .bind(a.business_name)
    .bind(a.business_type)
    .bind(a.years_running)
    .bind(a.location)
    .bind(a.daily_min)
    .bind(a.daily_max)
    .bind(a.requested)
    .bind(a.purpose)
    .fetch_one(pool)
    .await?)
}

async fn insert_documents(pool: &PgPool, applicant_id: Uuid, provided: &[&str]) -> anyhow::Result<()> {
    for doc in fixtures::documents(applicant_id, provided) {
        sqlx::query(
            "INSERT INTO documents (applicant_id, type, status) VALUES ($1, $2, $3) \
             ON CONFLICT (applicant_id, type) DO UPDATE SET status = EXCLUDED.status",
        )
        .bind(applicant_id)
        .bind(&doc.r#type)
        .bind(&doc.status)
        .execute(pool)
        .await?;
    }
    Ok(())
}

async fn insert_submitted_application(pool: &PgPool, applicant_id: Uuid) -> anyhow::Result<Application> {
    Ok(sqlx::query_as::<_, Application>(
        "INSERT INTO applications (applicant_id, status, submitted_at) VALUES ($1, 'submitted', now()) RETURNING *",
    )
    .bind(applicant_id)
    .fetch_one(pool)
    .await?)
}

/// Deterministic analysis + canned narrative + canned memo (no LLM needed).
async fn analyze_with_canned(pool: &PgPool, applicant_id: Uuid) -> anyhow::Result<()> {
    let stored = engine::compute_and_store(pool, applicant_id).await?;
    let narrative = scripted::canned_analysis(&stored.applicant, &stored.computed);
    engine::store_analysis(pool, stored.application.id, &narrative).await?;
    let memo = scripted::canned_memo(&stored.applicant, &stored.computed, &narrative);
    let memo_document = MemoDocument::from_draft(memo, "scripted");
    engine::store_memo(pool, stored.application.id, &memo_document).await?;
    Ok(())
}

// 2. Pak Dedi — strong, steady grocery store, complete documents, score ~85.
async fn seed_dedi(pool: &PgPool, today: chrono::NaiveDate) -> anyhow::Result<()> {
    let applicant = insert_applicant(
        pool,
        NewApplicant {
            name: fixtures::DEDI_NAME,
            phone: "+6281200000002",
            business_name: fixtures::DEDI_BUSINESS,
            business_type: fixtures::DEDI_BUSINESS_TYPE,
            years_running: 5.0,
            location: fixtures::DEDI_LOCATION,
            daily_min: 900_000,
            daily_max: 1_200_000,
            requested: 30_000_000,
            purpose: "Tambah stok sembako dan rak pendingin",
        },
    )
    .await?;
    insert_documents(pool, applicant.id, &["KTP", "NIB", "NPWP", "REKENING_USAHA"]).await?;
    let transactions = fixtures::dedi_transactions(applicant.id, today);
    engine::insert_transactions(pool, &transactions).await?;
    insert_submitted_application(pool, applicant.id).await?;
    analyze_with_canned(pool, applicant.id).await?;
    Ok(())
}

// 3. Ibu Sari — online fashion seller, revenue spike anomaly, thin documents, score ~48.
async fn seed_sari(pool: &PgPool, today: chrono::NaiveDate) -> anyhow::Result<()> {
    let applicant = insert_applicant(
        pool,
        NewApplicant {
            name: fixtures::SARI_NAME,
            phone: "+6281200000003",
            business_name: fixtures::SARI_BUSINESS,
            business_type: fixtures::SARI_BUSINESS_TYPE,
            years_running: 0.7,
            location: fixtures::SARI_LOCATION,
            daily_min: 250_000,
            daily_max: 600_000,
            requested: 12_000_000,
            purpose: "Tambah stok koleksi baru dan iklan marketplace",
        },
    )
    .await?;
    insert_documents(pool, applicant.id, &["KTP", "NIB"]).await?;
    let transactions = fixtures::sari_transactions(applicant.id, today);
    engine::insert_transactions(pool, &transactions).await?;
    insert_submitted_application(pool, applicant.id).await?;
    analyze_with_canned(pool, applicant.id).await?;
    Ok(())
}

// 1. HERO — Bu Rina: empty chat, draft, no transactions yet (fixture loads on photo).
async fn seed_hero(pool: &PgPool) -> anyhow::Result<()> {
    let applicant = insert_applicant(
        pool,
        NewApplicant {
            name: fixtures::HERO_NAME,
            phone: "+6281200000001",
            business_name: fixtures::HERO_BUSINESS,
            business_type: fixtures::HERO_BUSINESS_TYPE,
            years_running: 2.5,
            location: fixtures::HERO_LOCATION,
            daily_min: 800_000,
            daily_max: 1_200_000,
            requested: fixtures::HERO_REQUESTED_AMOUNT,
            purpose: fixtures::HERO_PURPOSE,
        },
    )
    .await?;
    insert_documents(pool, applicant.id, &["KTP", "NIB", "NPWP"]).await?;
    sqlx::query("INSERT INTO applications (applicant_id, status) VALUES ($1, 'draft')")
        .bind(applicant.id)
        .execute(pool)
        .await?;
    Ok(())
}
