use chrono::{DateTime, NaiveDate, Utc};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Applicant {
    pub id: Uuid,
    pub name: String,
    pub phone: Option<String>,
    pub business_name: Option<String>,
    pub business_type: Option<String>,
    pub years_running: Option<f64>,
    pub location: Option<String>,
    pub daily_revenue_min: Option<i64>,
    pub daily_revenue_max: Option<i64>,
    pub requested_amount: Option<i64>,
    pub purpose: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Message {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub role: String,
    pub content: String,
    pub image_url: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Transaction {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub date: NaiveDate,
    pub r#type: String,
    pub category: String,
    pub description: String,
    pub amount: i64,
    pub source: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Document {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub r#type: String,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Application {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub status: String,
    pub submitted_at: Option<DateTime<Utc>>,
    pub readiness: Option<Value>,
    pub score: Option<i32>,
    pub score_breakdown: Option<Value>,
    pub flags: Option<Value>,
    pub recommendation: Option<Value>,
    pub memo: Option<Value>,
    pub analyst_note: Option<String>,
    pub decision_reason: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct MonitoringSnapshot {
    pub id: Uuid,
    pub applicant_id: Uuid,
    pub month_index: i32,
    pub metrics: Value,
    pub warning: String,
    pub created_at: DateTime<Utc>,
}

/// All four document types, in the order shown to users.
pub const DOCUMENT_TYPES: [&str; 4] = ["KTP", "NIB", "NPWP", "REKENING_USAHA"];

pub const MEMO_DISCLAIMER: &str =
    "Draft dibuat oleh AI. Keputusan akhir ada pada analis kredit.";

// ---------------------------------------------------------------------------
// JSON shapes stored in JSONB columns / returned by the API
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocumentStatus {
    pub r#type: String,
    pub label: String,
    pub provided: bool,
}

/// Agent 2's narrative around the deterministic score (stored inside score_breakdown).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AnalysisView {
    pub executive_summary: String,
    pub strengths: Vec<String>,
    pub risks: Vec<String>,
    pub suggested_conditions: Vec<String>,
    pub factor_explanations: Vec<FactorExplanation>,
}

/// Structured output shape produced by the LLM for `POST /analyze`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct AnalysisNarrative {
    /// Ringkasan eksekutif 2–3 kalimat dalam Bahasa Indonesia, hanya memakai angka yang diberikan.
    pub executive_summary: String,
    /// Kekuatan pengajuan (2–4 poin singkat).
    pub strengths: Vec<String>,
    /// Risiko utama (2–4 poin singkat).
    pub risks: Vec<String>,
    /// Syarat tambahan yang disarankan (1–4 poin singkat).
    pub suggested_conditions: Vec<String>,
    /// Penjelasan satu kalimat untuk tiap faktor skor. `factor` harus sama persis dengan nama faktor.
    pub factor_explanations: Vec<FactorExplanation>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct FactorExplanation {
    /// Nama faktor, persis: "Kemampuan bayar", "Stabilitas arus kas", "Lama usaha", "Kelengkapan dokumen", "Margin laba", atau "Rekam jejak transaksi".
    pub factor: String,
    /// Penjelasan satu kalimat dalam Bahasa Indonesia, memakai angka dari data yang diberikan.
    pub explanation: String,
}

/// Structured output shape produced by the LLM for `POST /memo`.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
pub struct MemoDraft {
    /// Isi bagian "Ringkasan Pengajuan" (1 paragraf).
    pub ringkasan_pengajuan: String,
    /// Isi bagian "Profil Usaha" (1 paragraf).
    pub profil_usaha: String,
    /// Isi bagian "Analisis Keuangan" (1–2 paragraf, memakai angka dari data).
    pub analisis_keuangan: String,
    /// Isi bagian "Analisis Arus Kas" (1–2 paragraf, memakai angka dari data).
    pub analisis_arus_kas: String,
    /// Isi bagian "Risiko Utama" (poin-poin dengan baris baru).
    pub risiko_utama: String,
    /// Isi bagian "Mitigasi" (poin-poin dengan baris baru).
    pub mitigasi: String,
    /// Isi bagian "Rekomendasi" (plafon, tenor, syarat tambahan).
    pub rekomendasi: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoSection {
    pub key: String,
    pub title: String,
    pub content: String,
    pub original_content: String,
    pub edited: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoDocument {
    pub sections: Vec<MemoSection>,
    pub generated_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub disclaimer: String,
    /// "ai" or "scripted" (canned fallback in scripted mode / on LLM failure).
    pub source: String,
}

/// Canonical ordering and titles of credit memo sections.
pub const MEMO_SECTION_ORDER: [(&str, &str); 7] = [
    ("ringkasan_pengajuan", "Ringkasan Pengajuan"),
    ("profil_usaha", "Profil Usaha"),
    ("analisis_keuangan", "Analisis Keuangan"),
    ("analisis_arus_kas", "Analisis Arus Kas"),
    ("risiko_utama", "Risiko Utama"),
    ("mitigasi", "Mitigasi"),
    ("rekomendasi", "Rekomendasi"),
];

impl MemoDocument {
    pub fn from_draft(draft: MemoDraft, source: &str) -> Self {
        let now = Utc::now();
        let contents: [(&str, &str); 7] = [
            ("ringkasan_pengajuan", &draft.ringkasan_pengajuan),
            ("profil_usaha", &draft.profil_usaha),
            ("analisis_keuangan", &draft.analisis_keuangan),
            ("analisis_arus_kas", &draft.analisis_arus_kas),
            ("risiko_utama", &draft.risiko_utama),
            ("mitigasi", &draft.mitigasi),
            ("rekomendasi", &draft.rekomendasi),
        ];
        let sections = MEMO_SECTION_ORDER
            .iter()
            .zip(contents.iter())
            .map(|((key, title), (_, content))| MemoSection {
                key: key.to_string(),
                title: title.to_string(),
                content: content.to_string(),
                original_content: content.to_string(),
                edited: false,
            })
            .collect();
        Self {
            sections,
            generated_at: now,
            updated_at: now,
            disclaimer: MEMO_DISCLAIMER.to_string(),
            source: source.to_string(),
        }
    }
}

pub fn document_label(doc_type: &str) -> &'static str {
    match doc_type {
        "KTP" => "KTP pemilik",
        "NIB" => "NIB",
        "NPWP" => "NPWP",
        "REKENING_USAHA" => "Rekening usaha",
        _ => "Dokumen",
    }
}
