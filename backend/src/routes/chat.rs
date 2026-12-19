use std::path::Path as FsPath;

use async_trait::async_trait;
use axum::extract::{Path, State};
use axum::Json;
use base64::Engine as _;
use chrono::{NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::engine::{self, ReadinessCard};
use crate::error::{AppError, AppResult};
use crate::llm::{ChatTurn, ImageInput, ToolDef, ToolExecutor};
use crate::models::{Applicant, DocumentStatus, Message, Transaction};
use crate::prompts;
use crate::scripted::{self, ChatReply};

use super::{ApiJson, AppState};

// ---------------------------------------------------------------------------
// HTTP handlers
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub applicant_id: Uuid,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub image_base64: Option<String>,
    #[serde(default)]
    pub image_mime: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ChatResponse {
    pub reply: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub readiness_card: Option<ReadinessCard>,
}

struct DecodedImage {
    bytes: Vec<u8>,
    ext: &'static str,
    mime: String,
}

fn decode_image(req: &ChatRequest) -> AppResult<Option<DecodedImage>> {
    let Some(raw) = req.image_base64.as_deref().map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let (prefix_mime, data) = match raw.strip_prefix("data:") {
        Some(rest) => match rest.split_once(',') {
            Some((meta, payload)) => (meta.split(';').next().map(str::to_string), payload),
            None => (None, raw),
        },
        None => (None, raw),
    };
    let mime = req
        .image_mime
        .clone()
        .filter(|m| !m.trim().is_empty())
        .or(prefix_mime)
        .unwrap_or_else(|| "image/jpeg".into())
        .trim()
        .to_lowercase();
    if !["image/jpeg", "image/jpg", "image/png", "image/webp", "image/gif"].contains(&mime.as_str()) {
        return Err(AppError::bad_request(
            "Format foto belum didukung. Gunakan JPG, PNG, atau WEBP ya.",
        ));
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(data.trim())
        .map_err(|_| AppError::bad_request("Foto tidak bisa dibaca. Coba kirim ulang ya."))?;
    if bytes.is_empty() {
        return Err(AppError::bad_request("Foto kosong. Coba kirim ulang ya."));
    }
    if bytes.len() > 10 * 1024 * 1024 {
        return Err(AppError::bad_request("Ukuran foto terlalu besar (maksimal 10 MB)."));
    }
    let (mime, ext) = match mime.as_str() {
        "image/png" => ("image/png".to_string(), "png"),
        "image/webp" => ("image/webp".to_string(), "webp"),
        "image/gif" => ("image/gif".to_string(), "gif"),
        _ => ("image/jpeg".to_string(), "jpg"),
    };
    Ok(Some(DecodedImage { bytes, ext, mime }))
}

async fn save_upload(upload_dir: &str, image: &DecodedImage) -> AppResult<(String, ImageInput)> {
    tokio::fs::create_dir_all(upload_dir)
        .await
        .map_err(|err| AppError::internal(err.into()))?;
    let filename = format!("{}.{}", Uuid::new_v4(), image.ext);
    tokio::fs::write(FsPath::new(upload_dir).join(&filename), &image.bytes)
        .await
        .map_err(|err| AppError::internal(err.into()))?;
    let url = format!("/uploads/{filename}");
    let data_base64 = base64::engine::general_purpose::STANDARD.encode(&image.bytes);
    Ok((url, ImageInput { media_type: image.mime.clone(), data_base64 }))
}

/// `POST /api/chat` — Agent 1 "Pendamping UMKM".
pub async fn chat(
    State(state): State<AppState>,
    ApiJson(req): ApiJson<ChatRequest>,
) -> AppResult<Json<ChatResponse>> {
    let applicant = engine::get_applicant(&state.pool, req.applicant_id).await?;
    let decoded = decode_image(&req)?;

    let mut text = req.message.trim().to_string();
    if text.is_empty() {
        if decoded.is_some() {
            text = "Ini foto catatan usaha saya.".to_string();
        } else {
            return Err(AppError::bad_request("Pesan tidak boleh kosong."));
        }
    }
    if text.chars().count() > 4000 {
        text = text.chars().take(4000).collect();
    }

    let saved = match &decoded {
        Some(image) => Some(save_upload(&state.config.upload_dir, image).await?),
        None => None,
    };
    let image_url = saved.as_ref().map(|(url, _)| url.clone());
    let image_input = saved.map(|(_, input)| input);
    let has_image = image_url.is_some();

    // Persist the user's message first; both the live and the scripted path build on it.
    engine::insert_message(&state.pool, applicant.id, "user", &text, image_url.as_deref()).await?;

    let result: anyhow::Result<ChatReply> = if state.config.demo_mode.is_scripted() {
        scripted::scripted_chat(&state.pool, applicant.id, has_image)
            .await
            .map_err(anyhow::Error::new)
    } else {
        match live_chat(&state, &applicant, image_input.as_ref()).await {
            Ok(reply) => Ok(reply),
            Err(err) => {
                tracing::warn!("live chat failed, falling back to scripted flow: {err:#}");
                scripted::scripted_chat(&state.pool, applicant.id, has_image)
                    .await
                    .map_err(anyhow::Error::new)
            }
        }
    };
    let mut reply = result.map_err(AppError::internal)?;

    engine::insert_message(&state.pool, applicant.id, "assistant", &reply.reply, None).await?;

    // Always return the persisted readiness card if one exists.
    if reply.readiness_card.is_none() {
        reply.readiness_card = load_readiness(&state, applicant.id).await;
    }

    Ok(Json(ChatResponse { reply: reply.reply, readiness_card: reply.readiness_card }))
}

async fn load_readiness(state: &AppState, applicant_id: Uuid) -> Option<ReadinessCard> {
    let application = engine::get_application_by_applicant(&state.pool, applicant_id).await.ok().flatten()?;
    let value = application.readiness?;
    serde_json::from_value(value).ok()
}

#[derive(Debug, Serialize)]
pub struct MessagesResponse {
    pub applicant: Applicant,
    pub application_id: Option<Uuid>,
    pub status: Option<String>,
    pub messages: Vec<Message>,
    pub readiness_card: Option<ReadinessCard>,
    pub documents: Vec<DocumentStatus>,
}

/// `GET /api/applicants/:id/messages` — chat history + readiness card + status.
pub async fn messages(
    State(state): State<AppState>,
    Path(applicant_id): Path<Uuid>,
) -> AppResult<Json<MessagesResponse>> {
    let applicant = engine::get_applicant(&state.pool, applicant_id).await?;
    let messages = engine::get_messages(&state.pool, applicant_id).await?;
    let documents = engine::get_documents(&state.pool, applicant_id).await?;
    let application = engine::get_application_by_applicant(&state.pool, applicant_id).await?;
    let readiness_card = application
        .as_ref()
        .and_then(|a| a.readiness.as_ref())
        .and_then(|value| serde_json::from_value::<ReadinessCard>(value.clone()).ok());

    Ok(Json(MessagesResponse {
        applicant,
        application_id: application.as_ref().map(|a| a.id),
        status: application.as_ref().map(|a| a.status.clone()),
        messages,
        readiness_card,
        documents: engine::document_statuses(&documents),
    }))
}

// ---------------------------------------------------------------------------
// Live path: LLM + tools
// ---------------------------------------------------------------------------

async fn live_chat(state: &AppState, applicant: &Applicant, image: Option<&ImageInput>) -> anyhow::Result<ChatReply> {
    let llm = state
        .llm
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("LLM is not configured (set LLM_MODEL and LLM_API_KEY)"))?;

    let messages = engine::get_messages(&state.pool, applicant.id).await?;
    let transactions = engine::get_transactions(&state.pool, applicant.id).await?;
    let documents = engine::get_documents(&state.pool, applicant.id).await?;
    let computed = engine::compute(applicant, &transactions, &documents);
    let application = engine::get_application_by_applicant(&state.pool, applicant.id).await.ok().flatten();
    let has_readiness = application.as_ref().and_then(|a| a.readiness.as_ref()).is_some();
    let system = prompts::chat_system_prompt(Utc::now().date_naive(), applicant, &computed, has_readiness);

    // Last 24 messages as conversation history; the newest user turn carries the image (if any).
    let recent: Vec<&Message> = messages.iter().rev().take(24).collect::<Vec<_>>().into_iter().rev().collect();
    let mut turns: Vec<ChatTurn> = Vec::new();
    for (index, message) in recent.iter().enumerate() {
        let is_last = index + 1 == recent.len();
        if message.role == "assistant" {
            turns.push(ChatTurn::assistant(message.content.clone()));
        } else if is_last {
            match image {
                Some(img) => turns.push(ChatTurn::user_with_image(message.content.clone(), img.clone())),
                None => turns.push(ChatTurn::user(message.content.clone())),
            }
        } else {
            turns.push(ChatTurn::user(message.content.clone()));
        }
    }

    let tools = tool_defs();
    let executor = ChatToolExecutor {
        pool: state.pool.clone(),
        applicant_id: applicant.id,
        readiness: Mutex::new(None),
    };
    let reply = llm.chat_with_tools(&system, &turns, &tools, &executor).await?;
    let card = executor.readiness.lock().await.clone();
    Ok(ChatReply { reply, readiness_card: card })
}

fn tool_defs() -> Vec<ToolDef> {
    vec![
        ToolDef::new(
            "update_business_profile",
            "Simpan atau perbarui profil usaha nasabah. Panggil setiap kali nasabah menyebut data usaha. Isi hanya field yang disebutkan; field lain dibiarkan.",
            json!({
                "type": "object",
                "properties": {
                    "business_name": { "type": "string", "description": "Nama usaha" },
                    "business_type": { "type": "string", "description": "Jenis usaha, misalnya katering rumahan, toko kelontong, fashion online" },
                    "years_running": { "type": "number", "description": "Lama usaha berjalan dalam tahun, misalnya 2.5" },
                    "daily_revenue_min": { "type": "integer", "description": "Omzet harian terendah dalam rupiah penuh, misalnya 800000" },
                    "daily_revenue_max": { "type": "integer", "description": "Omzet harian tertinggi dalam rupiah penuh, misalnya 1200000" },
                    "requested_amount": { "type": "integer", "description": "Jumlah pinjaman yang diajukan dalam rupiah penuh" },
                    "purpose": { "type": "string", "description": "Tujuan penggunaan pinjaman" },
                    "location": { "type": "string", "description": "Kota atau kabupaten usaha" }
                }
            }),
        ),
        ToolDef::new(
            "add_transactions",
            "Simpan daftar transaksi pemasukan (type=income) atau pengeluaran (type=expense) yang disebut nasabah lewat teks atau yang diekstrak dari foto catatan penjualan, struk, mutasi rekening, atau screenshot marketplace.",
            json!({
                "type": "object",
                "properties": {
                    "transactions": {
                        "type": "array",
                        "description": "Daftar transaksi. Maksimal 300 transaksi per panggilan.",
                        "items": {
                            "type": "object",
                            "properties": {
                                "date": { "type": "string", "description": "Tanggal transaksi format YYYY-MM-DD" },
                                "type": { "type": "string", "enum": ["income", "expense"] },
                                "category": { "type": "string", "description": "Kategori singkat, misalnya Penjualan, Bahan baku, Operasional" },
                                "description": { "type": "string", "description": "Keterangan singkat transaksi" },
                                "amount": { "type": "integer", "description": "Nominal dalam rupiah penuh, misalnya 850000" },
                                "source": { "type": "string", "enum": ["chat", "photo", "bank_statement", "marketplace"], "description": "photo untuk foto catatan/struk, bank_statement untuk mutasi rekening, marketplace untuk screenshot marketplace, chat untuk teks" }
                            },
                            "required": ["date", "type", "category", "amount"]
                        }
                    }
                },
                "required": ["transactions"]
            }),
        ),
        ToolDef::new(
            "mark_document",
            "Tandai dokumen yang dimiliki atau belum dimiliki nasabah.",
            json!({
                "type": "object",
                "properties": {
                    "type": { "type": "string", "enum": ["KTP", "NIB", "NPWP", "REKENING_USAHA"] },
                    "status": { "type": "string", "enum": ["missing", "provided"] }
                },
                "required": ["type", "status"]
            }),
        ),
        ToolDef::new(
            "compute_readiness",
            "Hitung kesiapan kredit usaha dari data yang tersimpan (omzet bulanan, biaya, laba, kemampuan angsuran, skor, checklist dokumen, langkah perbaikan). Panggil setelah data transaksi dan dokumen terkumpul, lalu jelaskan hasilnya dengan bahasa sederhana.",
            json!({ "type": "object", "properties": {} }),
        ),
    ]
}

struct ChatToolExecutor {
    pool: sqlx::PgPool,
    applicant_id: Uuid,
    readiness: Mutex<Option<ReadinessCard>>,
}

#[async_trait]
impl ToolExecutor for ChatToolExecutor {
    async fn execute(&self, name: &str, args: Value) -> anyhow::Result<Value> {
        match name {
            "update_business_profile" => tool_update_profile(&self.pool, self.applicant_id, args).await,
            "add_transactions" => tool_add_transactions(&self.pool, self.applicant_id, args).await,
            "mark_document" => tool_mark_document(&self.pool, self.applicant_id, args).await,
            "compute_readiness" => {
                let (card, _application) = engine::compute_readiness(&self.pool, self.applicant_id)
                    .await
                    .map_err(anyhow::Error::new)?;
                let value = serde_json::to_value(&card)?;
                *self.readiness.lock().await = Some(card);
                Ok(value)
            }
            other => anyhow::bail!("unknown tool: {other}"),
        }
    }
}

#[derive(Debug, Default, Deserialize)]
struct ProfileArgs {
    business_name: Option<String>,
    business_type: Option<String>,
    years_running: Option<f64>,
    daily_revenue_min: Option<i64>,
    daily_revenue_max: Option<i64>,
    requested_amount: Option<i64>,
    purpose: Option<String>,
    location: Option<String>,
}

fn clean_opt(value: Option<String>) -> Option<String> {
    value.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
}

async fn tool_update_profile(pool: &sqlx::PgPool, applicant_id: Uuid, args: Value) -> anyhow::Result<Value> {
    let args: ProfileArgs = serde_json::from_value(args)?;
    let applicant: Applicant = sqlx::query_as(
        "UPDATE applicants SET \
            business_name = COALESCE($2, business_name), \
            business_type = COALESCE($3, business_type), \
            years_running = COALESCE($4, years_running), \
            daily_revenue_min = COALESCE($5, daily_revenue_min), \
            daily_revenue_max = COALESCE($6, daily_revenue_max), \
            requested_amount = COALESCE($7, requested_amount), \
            purpose = COALESCE($8, purpose), \
            location = COALESCE($9, location) \
         WHERE id = $1 RETURNING *",
    )
    .bind(applicant_id)
    .bind(clean_opt(args.business_name))
    .bind(clean_opt(args.business_type))
    .bind(args.years_running.filter(|y| *y >= 0.0 && *y < 80.0))
    .bind(args.daily_revenue_min.filter(|v| *v > 0))
    .bind(args.daily_revenue_max.filter(|v| *v > 0))
    .bind(args.requested_amount.filter(|v| *v > 0))
    .bind(clean_opt(args.purpose))
    .bind(clean_opt(args.location))
    .fetch_one(pool)
    .await?;
    Ok(json!({ "status": "ok", "profile": applicant }))
}

#[derive(Debug, Deserialize)]
struct AddTransactionsArgs {
    transactions: Vec<TxArg>,
}

#[derive(Debug, Deserialize)]
struct TxArg {
    date: String,
    #[serde(rename = "type")]
    kind: String,
    category: Option<String>,
    description: Option<String>,
    amount: i64,
    source: Option<String>,
}

fn parse_date(raw: &str) -> Option<NaiveDate> {
    let raw = raw.trim();
    for format in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%Y/%m/%d"] {
        if let Ok(date) = NaiveDate::parse_from_str(raw, format) {
            return Some(date);
        }
    }
    None
}

async fn tool_add_transactions(pool: &sqlx::PgPool, applicant_id: Uuid, args: Value) -> anyhow::Result<Value> {
    let args: AddTransactionsArgs = serde_json::from_value(args)?;
    if args.transactions.is_empty() {
        anyhow::bail!("transactions tidak boleh kosong");
    }
    if args.transactions.len() > 300 {
        anyhow::bail!("maksimal 300 transaksi per panggilan, kirim sebagian dulu");
    }

    let now = Utc::now();
    let mut rows: Vec<Transaction> = Vec::with_capacity(args.transactions.len());
    for (index, item) in args.transactions.into_iter().enumerate() {
        let position = index + 1;
        let date = parse_date(&item.date)
            .ok_or_else(|| anyhow::anyhow!("transaksi ke-{position}: tanggal '{}' tidak valid, gunakan format YYYY-MM-DD", item.date))?;
        if item.kind != "income" && item.kind != "expense" {
            anyhow::bail!("transaksi ke-{position}: type harus 'income' atau 'expense'");
        }
        if item.amount <= 0 {
            anyhow::bail!("transaksi ke-{position}: amount harus lebih dari 0 (rupiah penuh)");
        }
        let source = match item.source.as_deref() {
            Some(s @ ("chat" | "photo" | "bank_statement" | "marketplace")) => s.to_string(),
            _ => "chat".to_string(),
        };
        rows.push(Transaction {
            id: Uuid::new_v4(),
            applicant_id,
            date,
            r#type: item.kind,
            category: clean_opt(item.category).unwrap_or_else(|| "Lainnya".into()),
            description: clean_opt(item.description).unwrap_or_default(),
            amount: item.amount,
            source,
            created_at: now,
        });
    }

    let saved = rows.len();
    engine::insert_transactions(pool, &rows).await?;
    let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM transactions WHERE applicant_id = $1")
        .bind(applicant_id)
        .fetch_one(pool)
        .await?;
    Ok(json!({ "status": "ok", "saved": saved, "total_transactions": total }))
}

#[derive(Debug, Deserialize)]
struct MarkDocumentArgs {
    #[serde(rename = "type")]
    doc_type: String,
    status: String,
}

async fn tool_mark_document(pool: &sqlx::PgPool, applicant_id: Uuid, args: Value) -> anyhow::Result<Value> {
    let args: MarkDocumentArgs = serde_json::from_value(args)?;
    if !["KTP", "NIB", "NPWP", "REKENING_USAHA"].contains(&args.doc_type.as_str()) {
        anyhow::bail!("type dokumen harus KTP, NIB, NPWP, atau REKENING_USAHA");
    }
    if !["missing", "provided"].contains(&args.status.as_str()) {
        anyhow::bail!("status dokumen harus missing atau provided");
    }
    let document = engine::upsert_document(pool, applicant_id, &args.doc_type, &args.status)
        .await
        .map_err(anyhow::Error::new)?;
    Ok(json!({ "status": "ok", "document": document }))
}
