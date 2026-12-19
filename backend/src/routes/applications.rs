use axum::extract::{Path, State};
use axum::Json;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::engine::{self, ApplicationDetail, ApplicationListItem};
use crate::error::{AppError, AppResult};
use crate::llm::generate_json;
use crate::models::{AnalysisNarrative, Application, MemoDocument, MemoDraft};
use crate::prompts;
use crate::scripted;

use super::{ApiJson, AppState};

#[derive(Serialize)]
pub struct ListResponse {
    pub applications: Vec<ApplicationListItem>,
}

/// `GET /api/applications` — dashboard list (polled every 3s).
pub async fn list(State(state): State<AppState>) -> AppResult<Json<ListResponse>> {
    let applications = engine::list_applications(&state.pool).await?;
    Ok(Json(ListResponse { applications }))
}

/// `GET /api/applications/:id` — full detail with live deterministic numbers.
pub async fn detail(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<ApplicationDetail>> {
    Ok(Json(engine::application_detail(&state.pool, id).await?))
}

/// `POST /api/applications/:id/submit` — UMKM sends the draft to the BPR.
pub async fn submit(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let application = engine::get_application(&state.pool, id).await?;
    let updated = match application.status.as_str() {
        "draft" => {
            sqlx::query_as::<_, Application>(
                "UPDATE applications SET status = 'submitted', submitted_at = now(), updated_at = now() \
                 WHERE id = $1 RETURNING *",
            )
            .bind(id)
            .fetch_one(&state.pool)
            .await?
        }
        "submitted" => application,
        _ => {
            return Err(AppError::conflict(
                "Pengajuan ini sudah diputuskan dan tidak dapat dikirim ulang.",
            ))
        }
    };
    Ok(Json(json!({ "application": updated })))
}

/// `POST /api/applications/:id/analyze` — deterministic scoring + AI narrative.
pub async fn analyze(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<ApplicationDetail>> {
    let application = engine::get_application(&state.pool, id).await?;
    let transactions = engine::get_transactions(&state.pool, application.applicant_id).await?;
    if transactions.is_empty() {
        return Err(AppError::bad_request(
            "Belum ada data transaksi untuk dianalisis. Lengkapi catatan usaha lewat chat Pendamping UMKM terlebih dahulu.",
        ));
    }

    // Deterministic numbers are always computed and stored first.
    let stored = engine::compute_and_store(&state.pool, application.applicant_id).await?;
    let canned = scripted::canned_analysis(&stored.applicant, &stored.computed);

    let narrative = if state.config.demo_mode.is_scripted() {
        canned
    } else {
        match &state.llm {
            Some(llm) => {
                let prompt = prompts::analysis_prompt(&stored.applicant, &stored.computed);
                match generate_json::<AnalysisNarrative>(llm.as_ref(), prompts::ANALYZE_SYSTEM_PROMPT, &prompt).await {
                    Ok(llm_narrative) => scripted::merge_analysis(llm_narrative, canned),
                    Err(err) => {
                        tracing::warn!("analyze: LLM failed, using canned narrative: {err:#}");
                        canned
                    }
                }
            }
            None => {
                tracing::warn!("analyze: LLM not configured, using canned narrative");
                canned
            }
        }
    };

    engine::store_analysis(&state.pool, stored.application.id, &narrative).await?;
    Ok(Json(engine::application_detail(&state.pool, id).await?))
}

/// `POST /api/applications/:id/memo` — generate the editable credit memo draft.
pub async fn generate_memo(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let application = engine::get_application(&state.pool, id).await?;
    let applicant = engine::get_applicant(&state.pool, application.applicant_id).await?;
    let transactions = engine::get_transactions(&state.pool, applicant.id).await?;
    if transactions.is_empty() {
        return Err(AppError::bad_request(
            "Belum ada data transaksi. Lengkapi catatan usaha lewat chat Pendamping UMKM sebelum menyusun memo.",
        ));
    }
    let documents = engine::get_documents(&state.pool, applicant.id).await?;
    let computed = engine::compute(&applicant, &transactions, &documents);

    let canned_narrative = scripted::canned_analysis(&applicant, &computed);
    let canned = scripted::canned_memo(&applicant, &computed, &canned_narrative);

    let (draft, source) = if state.config.demo_mode.is_scripted() {
        (canned, "scripted")
    } else {
        match &state.llm {
            Some(llm) => {
                let prompt = prompts::memo_prompt(&applicant, &computed);
                match generate_json::<MemoDraft>(llm.as_ref(), prompts::MEMO_SYSTEM_PROMPT, &prompt).await {
                    Ok(llm_draft) => (scripted::merge_memo(llm_draft, canned), "ai"),
                    Err(err) => {
                        tracing::warn!("memo: LLM failed, using canned memo: {err:#}");
                        (canned, "scripted")
                    }
                }
            }
            None => {
                tracing::warn!("memo: LLM not configured, using canned memo");
                (canned, "scripted")
            }
        }
    };

    let memo = MemoDocument::from_draft(draft, source);
    engine::store_memo(&state.pool, application.id, &memo).await?;
    Ok(Json(json!({ "memo": memo })))
}

#[derive(Debug, Deserialize)]
pub struct MemoSectionEdit {
    pub key: String,
    pub content: String,
}

#[derive(Debug, Deserialize)]
pub struct PatchMemoRequest {
    #[serde(default)]
    pub sections: Vec<MemoSectionEdit>,
    #[serde(default)]
    pub analyst_note: Option<String>,
}

/// `PATCH /api/applications/:id/memo` — analyst inline edits + note.
pub async fn patch_memo(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    ApiJson(req): ApiJson<PatchMemoRequest>,
) -> AppResult<Json<Value>> {
    let application = engine::get_application(&state.pool, id).await?;
    let memo_value = application
        .memo
        .clone()
        .ok_or_else(|| AppError::bad_request("Memo belum dibuat. Generate credit memo terlebih dahulu."))?;
    let mut memo: MemoDocument =
        serde_json::from_value(memo_value).map_err(|err| AppError::internal(err.into()))?;

    for edit in &req.sections {
        if let Some(section) = memo.sections.iter_mut().find(|s| s.key == edit.key) {
            let content: String = edit.content.chars().take(20_000).collect();
            section.edited = content.trim() != section.original_content.trim();
            section.content = content;
        }
    }
    memo.updated_at = Utc::now();

    let memo_json = serde_json::to_value(&memo).map_err(|err| AppError::internal(err.into()))?;
    let note: Option<String> = req
        .analyst_note
        .map(|value| value.trim().chars().take(2000).collect());

    let updated = sqlx::query_as::<_, Application>(
        "UPDATE applications SET memo = $1, analyst_note = COALESCE($2, analyst_note), updated_at = now() \
         WHERE id = $3 RETURNING *",
    )
    .bind(&memo_json)
    .bind(note)
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(json!({ "memo": memo, "analyst_note": updated.analyst_note })))
}

#[derive(Debug, Deserialize)]
pub struct DecisionRequest {
    pub decision: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub analyst_note: Option<String>,
}

/// `POST /api/applications/:id/decision` — human approval / rejection (reason required).
pub async fn decide(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    ApiJson(req): ApiJson<DecisionRequest>,
) -> AppResult<Json<Value>> {
    if req.decision != "approved" && req.decision != "rejected" {
        return Err(AppError::bad_request("Keputusan tidak dikenal. Gunakan 'approved' atau 'rejected'."));
    }
    let reason = req.reason.trim().to_string();
    if reason.is_empty() {
        return Err(AppError::bad_request(
            "Alasan keputusan wajib diisi sebelum menyetujui atau menolak pengajuan.",
        ));
    }
    if reason.chars().count() > 2000 {
        return Err(AppError::bad_request("Alasan keputusan terlalu panjang (maksimal 2000 karakter)."));
    }

    let application = engine::get_application(&state.pool, id).await?;
    if application.status == "draft" {
        return Err(AppError::conflict(
            "Pengajuan masih berstatus draft. Minta nasabah mengirim pengajuan ke BPR terlebih dahulu.",
        ));
    }

    let note: Option<String> = req
        .analyst_note
        .map(|value| value.trim().chars().take(2000).collect());
    let updated = sqlx::query_as::<_, Application>(
        "UPDATE applications SET status = $1, decision_reason = $2, decided_at = now(), updated_at = now(), \
         analyst_note = COALESCE($3, analyst_note) WHERE id = $4 RETURNING *",
    )
    .bind(&req.decision)
    .bind(&reason)
    .bind(note)
    .bind(id)
    .fetch_one(&state.pool)
    .await?;

    tracing::info!(application_id = %id, decision = %req.decision, "human decision recorded");
    Ok(Json(json!({ "application": updated })))
}

/// `POST /api/applications/:id/monitor-demo` — bonus: simulate month-6 monitoring.
pub async fn monitor_demo(State(state): State<AppState>, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let snapshot = engine::simulate_monitoring(&state.pool, id).await?;
    Ok(Json(json!({ "snapshot": snapshot })))
}
