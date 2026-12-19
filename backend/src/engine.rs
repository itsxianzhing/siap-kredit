//! Orchestration between the database and the deterministic engines
//! (`finance`, `scoring`, `anomalies`). All numbers shown anywhere in the
//! product are produced here by Rust functions, never by the LLM.

use chrono::{DateTime, Duration, Utc};
use serde::Serialize;
use serde_json::{json, Value};
use sqlx::{FromRow, PgPool};
use uuid::Uuid;

use crate::anomalies::{self, Flag};
use crate::error::{AppError, AppResult};
use crate::finance::{self, CashflowSummary, LoanPlan, MonthCashflow, Seasonality};
use crate::models::{
    document_label, AnalysisNarrative, AnalysisView, Applicant, Application, Document,
    DocumentStatus, FactorExplanation, MemoDocument, Message, MonitoringSnapshot, Transaction,
    DOCUMENT_TYPES,
};
use crate::scoring::{self, Recommendation, ScoreFactor, ScoreInput, ScoreResult};

const TEXT_COLS: &str = "SELECT * FROM transactions";

// ---------------------------------------------------------------------------
// Pure computation
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct Computed {
    pub summary: CashflowSummary,
    pub seasonality: Seasonality,
    pub capacity: i64,
    pub plan: LoanPlan,
    pub score: ScoreResult,
    pub flags: Vec<Flag>,
    pub recommendation: Recommendation,
    pub documents: Vec<DocumentStatus>,
}

/// Runs finance -> scoring -> anomalies -> recommendation on raw data.
pub fn compute(applicant: &Applicant, transactions: &[Transaction], documents: &[Document]) -> Computed {
    let summary = finance::cashflow_summary(transactions);
    let seasonality = finance::seasonality_drop(&summary, applicant);
    let capacity = finance::installment_capacity(summary.avg_monthly_net_profit);
    let plan = finance::loan_plan(applicant.requested_amount.unwrap_or(0), capacity);
    let score = scoring::score_business(&ScoreInput {
        applicant,
        transactions,
        documents,
        summary: &summary,
        seasonality: &seasonality,
        capacity,
        requested_installment: plan.requested_installment,
    });
    let flags = anomalies::detect(transactions, &summary);
    let recommendation = scoring::build_recommendation(
        applicant,
        &score,
        &flags,
        &plan,
        &summary,
        &seasonality,
        documents,
    );
    let documents = document_statuses(documents);
    Computed { summary, seasonality, capacity, plan, score, flags, recommendation, documents }
}

pub fn document_statuses(documents: &[Document]) -> Vec<DocumentStatus> {
    let (provided, _) = scoring::split_documents(documents);
    DOCUMENT_TYPES
        .iter()
        .map(|doc_type| DocumentStatus {
            r#type: doc_type.to_string(),
            label: document_label(doc_type).to_string(),
            provided: provided.iter().any(|p| p == doc_type),
        })
        .collect()
}

// ---------------------------------------------------------------------------
// UMKM readiness card (Agent 1)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
pub struct ReadinessCard {
    pub score: i64,
    /// UMKM-facing label: "Siap" | "Cukup siap" | "Belum siap".
    pub category: String,
    /// Bank-facing label for the same score.
    pub bpr_category: String,
    pub avg_monthly_revenue: i64,
    pub avg_monthly_expenses: i64,
    pub avg_monthly_net_profit: i64,
    pub installment_capacity: i64,
    pub recommended_limit: i64,
    pub recommended_tenor_months: i64,
    pub requested_amount: i64,
    pub requested_installment: i64,
    pub weeks_of_data: f64,
    pub documents: Vec<DocumentStatus>,
    pub steps: Vec<String>,
    pub factors: Vec<ScoreFactor>,
    pub summary: String,
    pub generated_at: DateTime<Utc>,
}

pub fn build_readiness(applicant: &Applicant, computed: &Computed) -> ReadinessCard {
    let score = computed.score.score;
    let category = scoring::readiness_category(score).to_string();
    let steps = scoring::readiness_steps(
        applicant,
        &computed.documents,
        &computed.summary,
        &computed.seasonality,
        &computed.plan,
    );
    let summary = if computed.summary.transaction_count == 0 {
        "Belum ada data transaksi. Kirim foto catatan penjualan agar usaha bisa dinilai.".to_string()
    } else {
        format!(
            "Skor kesiapan usaha {} dari 100 ({}). Rata-rata omzet bulanan {} dengan laba bersih {}; kemampuan angsuran sekitar {} per bulan.",
            score,
            category,
            finance::format_rupiah(computed.summary.avg_monthly_revenue),
            finance::format_rupiah(computed.summary.avg_monthly_net_profit),
            finance::format_rupiah(computed.capacity)
        )
    };
    ReadinessCard {
        score,
        category,
        bpr_category: computed.score.category.clone(),
        avg_monthly_revenue: computed.summary.avg_monthly_revenue,
        avg_monthly_expenses: computed.summary.avg_monthly_expenses,
        avg_monthly_net_profit: computed.summary.avg_monthly_net_profit,
        installment_capacity: computed.capacity,
        recommended_limit: computed.plan.recommended_limit,
        recommended_tenor_months: computed.plan.recommended_tenor_months,
        requested_amount: computed.plan.requested_amount,
        requested_installment: computed.plan.requested_installment,
        weeks_of_data: computed.summary.weeks_of_data,
        documents: computed.documents.clone(),
        steps,
        factors: computed.score.factors.clone(),
        summary,
        generated_at: Utc::now(),
    }
}

// ---------------------------------------------------------------------------
// Loading helpers
// ---------------------------------------------------------------------------

pub async fn get_applicant(pool: &PgPool, id: Uuid) -> AppResult<Applicant> {
    sqlx::query_as::<_, Applicant>("SELECT * FROM applicants WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::not_found("Data nasabah tidak ditemukan."))
}

pub async fn get_application(pool: &PgPool, id: Uuid) -> AppResult<Application> {
    sqlx::query_as::<_, Application>("SELECT * FROM applications WHERE id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::not_found("Pengajuan tidak ditemukan."))
}

pub async fn get_application_by_applicant(pool: &PgPool, applicant_id: Uuid) -> AppResult<Option<Application>> {
    Ok(sqlx::query_as::<_, Application>("SELECT * FROM applications WHERE applicant_id = $1")
        .bind(applicant_id)
        .fetch_optional(pool)
        .await?)
}

pub async fn get_transactions(pool: &PgPool, applicant_id: Uuid) -> AppResult<Vec<Transaction>> {
    Ok(sqlx::query_as::<_, Transaction>(&format!(
        "{TEXT_COLS} WHERE applicant_id = $1 ORDER BY date ASC, created_at ASC"
    ))
    .bind(applicant_id)
    .fetch_all(pool)
    .await?)
}

pub async fn get_documents(pool: &PgPool, applicant_id: Uuid) -> AppResult<Vec<Document>> {
    Ok(sqlx::query_as::<_, Document>(
        "SELECT * FROM documents WHERE applicant_id = $1 ORDER BY created_at ASC",
    )
    .bind(applicant_id)
    .fetch_all(pool)
    .await?)
}

pub async fn get_messages(pool: &PgPool, applicant_id: Uuid) -> AppResult<Vec<Message>> {
    Ok(sqlx::query_as::<_, Message>(
        "SELECT * FROM messages WHERE applicant_id = $1 ORDER BY created_at ASC, id ASC",
    )
    .bind(applicant_id)
    .fetch_all(pool)
    .await?)
}

pub async fn get_monitoring(pool: &PgPool, applicant_id: Uuid) -> AppResult<Vec<MonitoringSnapshot>> {
    Ok(sqlx::query_as::<_, MonitoringSnapshot>(
        "SELECT * FROM monitoring_snapshots WHERE applicant_id = $1 ORDER BY created_at DESC",
    )
    .bind(applicant_id)
    .fetch_all(pool)
    .await?)
}

// ---------------------------------------------------------------------------
// Small writes
// ---------------------------------------------------------------------------

pub async fn ensure_application(pool: &PgPool, applicant_id: Uuid) -> AppResult<Application> {
    Ok(sqlx::query_as::<_, Application>(
        "INSERT INTO applications (applicant_id) VALUES ($1) \
         ON CONFLICT (applicant_id) DO UPDATE SET applicant_id = EXCLUDED.applicant_id \
         RETURNING *",
    )
    .bind(applicant_id)
    .fetch_one(pool)
    .await?)
}

pub async fn upsert_document(pool: &PgPool, applicant_id: Uuid, doc_type: &str, status: &str) -> AppResult<Document> {
    Ok(sqlx::query_as::<_, Document>(
        "INSERT INTO documents (applicant_id, type, status) VALUES ($1, $2, $3) \
         ON CONFLICT (applicant_id, type) DO UPDATE SET status = EXCLUDED.status \
         RETURNING *",
    )
    .bind(applicant_id)
    .bind(doc_type)
    .bind(status)
    .fetch_one(pool)
    .await?)
}

pub async fn insert_message(
    pool: &PgPool,
    applicant_id: Uuid,
    role: &str,
    content: &str,
    image_url: Option<&str>,
) -> AppResult<Message> {
    Ok(sqlx::query_as::<_, Message>(
        "INSERT INTO messages (applicant_id, role, content, image_url) VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(applicant_id)
    .bind(role)
    .bind(content)
    .bind(image_url)
    .fetch_one(pool)
    .await?)
}

/// Inserts transactions inside a single database transaction.
pub async fn insert_transactions(pool: &PgPool, rows: &[Transaction]) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    for row in rows {
        sqlx::query(
            "INSERT INTO transactions (applicant_id, date, type, category, description, amount, source) \
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(row.applicant_id)
        .bind(row.date)
        .bind(&row.r#type)
        .bind(&row.category)
        .bind(&row.description)
        .bind(row.amount)
        .bind(&row.source)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Agent 1: readiness (compute + persist on the draft application)
// ---------------------------------------------------------------------------

pub async fn compute_readiness(pool: &PgPool, applicant_id: Uuid) -> AppResult<(ReadinessCard, Application)> {
    let applicant = get_applicant(pool, applicant_id).await?;
    let transactions = get_transactions(pool, applicant_id).await?;
    let documents = get_documents(pool, applicant_id).await?;
    let computed = compute(&applicant, &transactions, &documents);
    let card = build_readiness(&applicant, &computed);
    let card_value = serde_json::to_value(&card).map_err(|e| AppError::internal(e.into()))?;
    let application = ensure_application(pool, applicant_id).await?;
    let application = if application.status == "draft" {
        sqlx::query_as::<_, Application>(
            "UPDATE applications SET readiness = $1, updated_at = now() WHERE id = $2 RETURNING *",
        )
        .bind(&card_value)
        .bind(application.id)
        .fetch_one(pool)
        .await?
    } else {
        application
    };
    Ok((card, application))
}

// ---------------------------------------------------------------------------
// Agent 2: deterministic analysis (persist) + narrative (LLM or canned)
// ---------------------------------------------------------------------------

pub struct StoredAnalysis {
    pub application: Application,
    pub applicant: Applicant,
    pub computed: Computed,
}

/// Runs the deterministic engine and stores score, breakdown, flags and
/// recommendation on the application row. The narrative fields are added
/// afterwards by [`store_analysis`].
pub async fn compute_and_store(pool: &PgPool, applicant_id: Uuid) -> AppResult<StoredAnalysis> {
    let applicant = get_applicant(pool, applicant_id).await?;
    let application = ensure_application(pool, applicant_id).await?;
    let transactions = get_transactions(pool, applicant_id).await?;
    let documents = get_documents(pool, applicant_id).await?;
    let computed = compute(&applicant, &transactions, &documents);

    let breakdown = to_json(&computed.score)?;
    let flags = to_json(&computed.flags)?;
    let recommendation = to_json(&computed.recommendation)?;

    let application = sqlx::query_as::<_, Application>(
        "UPDATE applications SET score = $1, score_breakdown = $2, flags = $3, recommendation = $4, \
         updated_at = now() WHERE id = $5 RETURNING *",
    )
    .bind(computed.score.score as i32)
    .bind(&breakdown)
    .bind(&flags)
    .bind(&recommendation)
    .bind(application.id)
    .fetch_one(pool)
    .await?;

    Ok(StoredAnalysis { application, applicant, computed })
}

fn to_json<T: Serialize>(value: &T) -> AppResult<Value> {
    serde_json::to_value(value).map_err(|e| AppError::internal(e.into()))
}

/// Merges the AI-written narrative (executive summary, strengths, risks,
/// conditions, per-factor explanations) into `score_breakdown`. Numbers in the
/// breakdown stay exactly as computed by Rust.
pub async fn store_analysis(pool: &PgPool, application_id: Uuid, narrative: &AnalysisNarrative) -> AppResult<Application> {
    let current: Option<(Option<Value>,)> =
        sqlx::query_as("SELECT score_breakdown FROM applications WHERE id = $1")
            .bind(application_id)
            .fetch_optional(pool)
            .await?;
    let mut breakdown = current
        .and_then(|(value,)| value)
        .filter(|value| value.is_object())
        .unwrap_or_else(|| json!({}));

    if let Some(obj) = breakdown.as_object_mut() {
        obj.insert("executive_summary".into(), json!(narrative.executive_summary));
        obj.insert("strengths".into(), json!(narrative.strengths));
        obj.insert("risks".into(), json!(narrative.risks));
        obj.insert("suggested_conditions".into(), json!(narrative.suggested_conditions));
        obj.insert("factor_explanations".into(), json!(narrative.factor_explanations));
    }

    Ok(sqlx::query_as::<_, Application>(
        "UPDATE applications SET score_breakdown = $1, updated_at = now() WHERE id = $2 RETURNING *",
    )
    .bind(&breakdown)
    .bind(application_id)
    .fetch_one(pool)
    .await?)
}

pub async fn store_memo(pool: &PgPool, application_id: Uuid, memo: &MemoDocument) -> AppResult<Application> {
    let value = serde_json::to_value(memo).map_err(|e| AppError::internal(e.into()))?;
    Ok(sqlx::query_as::<_, Application>(
        "UPDATE applications SET memo = $1, updated_at = now() WHERE id = $2 RETURNING *",
    )
    .bind(&value)
    .bind(application_id)
    .fetch_one(pool)
    .await?)
}

// ---------------------------------------------------------------------------
// Dashboard list + detail views
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct ApplicationListItem {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub name: String,
    pub business_name: Option<String>,
    pub business_type: Option<String>,
    pub location: Option<String>,
    pub requested_amount: Option<i64>,
    pub status: String,
    pub score: Option<i32>,
    pub category: Option<String>,
    pub flag_count: usize,
    pub high_flag_count: usize,
    pub submitted_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub decided_at: Option<DateTime<Utc>>,
}

#[derive(FromRow)]
struct ApplicationListRow {
    id: Uuid,
    applicant_id: Uuid,
    name: String,
    business_name: Option<String>,
    business_type: Option<String>,
    location: Option<String>,
    requested_amount: Option<i64>,
    status: String,
    score: Option<i32>,
    flags: Option<Value>,
    submitted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    decided_at: Option<DateTime<Utc>>,
}

pub async fn list_applications(pool: &PgPool) -> AppResult<Vec<ApplicationListItem>> {
    let rows = sqlx::query_as::<_, ApplicationListRow>(
        "SELECT a.id, a.applicant_id, ap.name, ap.business_name, ap.business_type, ap.location, \
                ap.requested_amount, a.status, a.score, a.flags, a.submitted_at, a.created_at, \
                a.updated_at, a.decided_at \
         FROM applications a JOIN applicants ap ON ap.id = a.applicant_id \
         ORDER BY a.created_at DESC, a.id ASC",
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let flags: Vec<Flag> = row
                .flags
                .as_ref()
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default();
            let high_flag_count = flags.iter().filter(|f| f.severity == "high").count();
            ApplicationListItem {
                id: row.id,
                applicant_id: row.applicant_id,
                name: row.name,
                business_name: row.business_name,
                business_type: row.business_type,
                location: row.location,
                requested_amount: row.requested_amount,
                status: row.status,
                score: row.score,
                category: row.score.map(|s| scoring::score_category(s as i64).to_string()),
                flag_count: flags.len(),
                high_flag_count,
                submitted_at: row.submitted_at,
                created_at: row.created_at,
                updated_at: row.updated_at,
                decided_at: row.decided_at,
            }
        })
        .collect())
}

#[derive(Debug, Clone, Serialize)]
pub struct FinanceView {
    pub avg_monthly_revenue: i64,
    pub avg_monthly_expenses: i64,
    pub avg_monthly_net_profit: i64,
    pub span_days: i64,
    pub weeks_of_data: f64,
    pub transaction_count: usize,
    pub extrapolated: bool,
    pub months: Vec<MonthCashflow>,
    pub installment_capacity: i64,
    pub max_loan: i64,
    pub recommended_limit: i64,
    pub recommended_tenor_months: i64,
    pub requested_amount: i64,
    pub requested_installment: i64,
    pub installment_ratio: f64,
    pub seasonality_drop: f64,
    pub seasonality_basis: String,
    pub high_flag_count: usize,
    pub risk_level: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ApplicationDetail {
    pub application: Application,
    pub applicant: Applicant,
    pub finance: FinanceView,
    pub scoring: Option<ScoreResult>,
    pub flags: Vec<Flag>,
    pub documents: Vec<DocumentStatus>,
    pub recommendation: Option<Recommendation>,
    pub analysis: Option<AnalysisView>,
    pub monitoring: Vec<MonitoringSnapshot>,
}

pub fn analysis_from_breakdown(breakdown: &Option<Value>) -> Option<AnalysisView> {
    let map = breakdown.as_ref()?.as_object()?;
    let summary = map.get("executive_summary")?.as_str()?;
    let string_list = |key: &str| -> Vec<String> {
        map.get(key)
            .and_then(|v| v.as_array())
            .map(|items| items.iter().filter_map(|i| i.as_str().map(String::from)).collect())
            .unwrap_or_default()
    };
    let factor_explanations: Vec<FactorExplanation> = map
        .get("factor_explanations")
        .and_then(|v| serde_json::from_value(v.clone()).ok())
        .unwrap_or_default();
    Some(AnalysisView {
        executive_summary: summary.to_string(),
        strengths: string_list("strengths"),
        risks: string_list("risks"),
        suggested_conditions: string_list("suggested_conditions"),
        factor_explanations,
    })
}

pub async fn application_detail(pool: &PgPool, application_id: Uuid) -> AppResult<ApplicationDetail> {
    let application = get_application(pool, application_id).await?;
    let applicant = get_applicant(pool, application.applicant_id).await?;
    let transactions = get_transactions(pool, applicant.id).await?;
    let documents = get_documents(pool, applicant.id).await?;
    let monitoring = get_monitoring(pool, applicant.id).await?;
    let computed = compute(&applicant, &transactions, &documents);
    let has_data = !transactions.is_empty();

    let finance = FinanceView {
        avg_monthly_revenue: computed.summary.avg_monthly_revenue,
        avg_monthly_expenses: computed.summary.avg_monthly_expenses,
        avg_monthly_net_profit: computed.summary.avg_monthly_net_profit,
        span_days: computed.summary.span_days,
        weeks_of_data: computed.summary.weeks_of_data,
        transaction_count: computed.summary.transaction_count,
        extrapolated: computed.summary.extrapolated,
        months: computed.summary.months.clone(),
        installment_capacity: computed.plan.installment_capacity,
        max_loan: computed.plan.max_loan,
        recommended_limit: computed.plan.recommended_limit,
        recommended_tenor_months: computed.plan.recommended_tenor_months,
        requested_amount: computed.plan.requested_amount,
        requested_installment: computed.plan.requested_installment,
        installment_ratio: computed.plan.installment_ratio,
        seasonality_drop: computed.seasonality.drop,
        seasonality_basis: computed.seasonality.basis.clone(),
        high_flag_count: computed.flags.iter().filter(|f| f.severity == "high").count(),
        risk_level: computed.recommendation.risk_level.clone(),
    };

    Ok(ApplicationDetail {
        analysis: analysis_from_breakdown(&application.score_breakdown),
        application,
        applicant,
        finance,
        scoring: has_data.then_some(computed.score),
        flags: computed.flags,
        documents: computed.documents,
        recommendation: has_data.then_some(computed.recommendation),
        monitoring,
    })
}

// ---------------------------------------------------------------------------
// Bonus: post-disbursement monitoring simulation
// ---------------------------------------------------------------------------

const MONITORING_MONTH_INDEX: i32 = 6;
const MONITORING_DAYS: i64 = 56;
/// Recent daily revenue is simulated at 65% of the pre-monitoring baseline
/// (a ~35% drop), with a small deterministic day-to-day variation.
const MONITORING_REVENUE_FACTOR: f64 = 0.65;
const MONITORING_VARIATION: [f64; 7] = [-0.03, 0.01, 0.02, -0.01, 0.03, 0.0, -0.02];

pub async fn simulate_monitoring(pool: &PgPool, application_id: Uuid) -> AppResult<MonitoringSnapshot> {
    let application = get_application(pool, application_id).await?;
    let applicant_id = application.applicant_id;

    // Idempotent: a second click returns the existing snapshot without injecting again.
    let existing: Option<MonitoringSnapshot> = sqlx::query_as::<_, MonitoringSnapshot>(
        "SELECT * FROM monitoring_snapshots WHERE applicant_id = $1 ORDER BY created_at DESC LIMIT 1",
    )
    .bind(applicant_id)
    .fetch_optional(pool)
    .await?;
    if let Some(snapshot) = existing {
        return Ok(snapshot);
    }

    let baseline = get_transactions(pool, applicant_id).await?;
    if baseline.is_empty() {
        return Err(AppError::bad_request(
            "Belum ada data transaksi untuk dipantau. Lengkapi transaksi terlebih dahulu.",
        ));
    }
    let base_summary = finance::cashflow_summary(&baseline);
    if base_summary.avg_monthly_revenue <= 0 {
        return Err(AppError::bad_request("Pemasukan usaha belum tercatat, pemantauan belum bisa disimulasikan."));
    }
    let last_date = baseline.iter().map(|t| t.date).max().unwrap();

    let daily_revenue = base_summary.avg_monthly_revenue as f64 / finance::DAYS_PER_MONTH as f64 * MONITORING_REVENUE_FACTOR;
    let daily_expense = base_summary.avg_monthly_expenses as f64 / finance::DAYS_PER_MONTH as f64;

    let mut injected: Vec<Transaction> = Vec::new();
    let mut injected_revenue = 0i64;
    let mut injected_expense = 0i64;
    for day in 1..=MONITORING_DAYS {
        let date = last_date + Duration::days(day);
        let variation = 1.0 + MONITORING_VARIATION[(day as usize) % MONITORING_VARIATION.len()];
        let revenue = ((daily_revenue * variation) / 1_000.0).round() as i64 * 1_000;
        let expense = (daily_expense / 1_000.0).round() as i64 * 1_000;
        injected_revenue += revenue;
        injected_expense += expense;
        injected.push(Transaction {
            id: Uuid::new_v4(),
            applicant_id,
            date,
            r#type: "income".into(),
            category: "Penjualan harian (pemantauan)".into(),
            description: "Simulasi pemantauan bulan ke-6".into(),
            amount: revenue,
            source: "chat".into(),
            created_at: Utc::now(),
        });
        injected.push(Transaction {
            id: Uuid::new_v4(),
            applicant_id,
            date,
            r#type: "expense".into(),
            category: "Biaya operasional (pemantauan)".into(),
            description: "Simulasi pemantauan bulan ke-6".into(),
            amount: expense,
            source: "chat".into(),
            created_at: Utc::now(),
        });
    }

    insert_transactions(pool, &injected)
        .await
        .map_err(AppError::internal)?;

    let scale = finance::DAYS_PER_MONTH as f64 / MONITORING_DAYS as f64;
    let baseline_revenue = base_summary.avg_monthly_revenue;
    let recent_revenue = (injected_revenue as f64 * scale).round() as i64;
    let recent_expense = (injected_expense as f64 * scale).round() as i64;
    let drop_pct = ((1.0 - recent_revenue as f64 / baseline_revenue as f64) * 100.0)
        .round()
        .clamp(0.0, 100.0) as i64;
    let warning = format!(
        "Arus kas turun {}% dalam 2 bulan terakhir, pertimbangkan restrukturisasi",
        drop_pct
    );

    let metrics = json!({
        "month_index": MONITORING_MONTH_INDEX,
        "baseline_monthly_revenue": baseline_revenue,
        "baseline_monthly_expenses": base_summary.avg_monthly_expenses,
        "baseline_monthly_net_profit": base_summary.avg_monthly_net_profit,
        "recent_monthly_revenue": recent_revenue,
        "recent_monthly_expenses": recent_expense,
        "recent_monthly_net_profit": recent_revenue - recent_expense,
        "drop_pct": drop_pct,
        "period_days": MONITORING_DAYS,
        "warning": warning,
    });

    Ok(sqlx::query_as::<_, MonitoringSnapshot>(
        "INSERT INTO monitoring_snapshots (applicant_id, month_index, metrics, warning) \
         VALUES ($1, $2, $3, $4) RETURNING *",
    )
    .bind(applicant_id)
    .bind(MONITORING_MONTH_INDEX)
    .bind(&metrics)
    .bind(&warning)
    .fetch_one(pool)
    .await?)
}
