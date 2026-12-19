use serde::{Deserialize, Serialize};

use crate::anomalies::Flag;
use crate::finance::{
    format_decimal, format_percent, format_percent_round, format_rupiah, CashflowSummary, LoanPlan,
    Seasonality,
};
use crate::models::{document_label, Applicant, Document, DocumentStatus, Transaction, DOCUMENT_TYPES};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreFactor {
    pub name: String,
    pub weight: f64,
    pub points: f64,
    pub max_points: f64,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreResult {
    pub score: i64,
    pub category: String,
    pub factors: Vec<ScoreFactor>,
}

pub struct ScoreInput<'a> {
    pub applicant: &'a Applicant,
    pub transactions: &'a [Transaction],
    pub documents: &'a [Document],
    pub summary: &'a CashflowSummary,
    pub seasonality: &'a Seasonality,
    pub capacity: i64,
    pub requested_installment: i64,
}

struct RawFactor {
    name: &'static str,
    weight: f64,
    fraction: f64,
    reason: String,
}

impl RawFactor {
    fn points(&self) -> f64 {
        self.weight * self.fraction
    }
}

/// Rule-based, fully explainable score (0–100). Every factor carries the
/// Indonesian sentence that justifies its points.
pub fn score_business(input: &ScoreInput) -> ScoreResult {
    let raw = vec![
        factor_payment(input.capacity, input.requested_installment),
        factor_stability(input.transactions, input.seasonality),
        factor_business_age(input.applicant.years_running),
        factor_documents(input.documents),
        factor_margin(input.transactions, input.summary),
        factor_track_record(input.transactions, input.summary),
    ];

    let raw_total: f64 = raw.iter().map(|f| f.points()).sum();
    let score = (raw_total.round() as i64).clamp(0, 100);
    let factors = raw
        .into_iter()
        .map(|f| ScoreFactor {
            name: f.name.to_string(),
            weight: f.weight,
            points: round1(f.points()),
            max_points: f.weight,
            reason: f.reason,
        })
        .collect();

    ScoreResult { score, category: score_category(score).to_string(), factors }
}

fn round1(value: f64) -> f64 {
    (value * 10.0).round() / 10.0
}

/// 1. Kemampuan bayar (30).
fn factor_payment(capacity: i64, requested_installment: i64) -> RawFactor {
    let weight = 30.0;
    let (fraction, reason) = if requested_installment <= 0 {
        (0.0, "Belum ada nominal pengajuan yang bisa dinilai.".to_string())
    } else if capacity <= 0 {
        (
            0.0,
            format!(
                "Kemampuan angsuran belum terukur dari arus kas, sedangkan angsuran pengajuan {} per bulan.",
                format_rupiah(requested_installment)
            ),
        )
    } else {
        let ratio = requested_installment as f64 / capacity as f64;
        if ratio <= 0.7 {
            (
                1.0,
                format!(
                    "Angsuran pengajuan {} per bulan masih nyaman, yaitu {} dari kemampuan angsuran {} per bulan.",
                    format_rupiah(requested_installment),
                    format_percent_round(ratio),
                    format_rupiah(capacity)
                ),
            )
        } else if ratio <= 1.0 {
            (
                1.0 - 0.4 * (ratio - 0.7) / 0.3,
                format!(
                    "Angsuran pengajuan {} per bulan memakai {} dari kemampuan angsuran {} per bulan; masih mampu, tetapi ruangnya tipis.",
                    format_rupiah(requested_installment),
                    format_percent_round(ratio),
                    format_rupiah(capacity)
                ),
            )
        } else {
            (
                0.3 / ratio,
                format!(
                    "Angsuran pengajuan {} per bulan melebihi kemampuan angsuran {} per bulan (rasio {}), sehingga risiko gagal bayar meningkat.",
                    format_rupiah(requested_installment),
                    format_rupiah(capacity),
                    format_percent_round(ratio)
                ),
            )
        }
    };
    RawFactor { name: "Kemampuan bayar", weight, fraction, reason }
}

/// 2. Stabilitas arus kas (20).
fn factor_stability(transactions: &[Transaction], seasonality: &Seasonality) -> RawFactor {
    let weight = 20.0;
    if transactions.is_empty() {
        return RawFactor {
            name: "Stabilitas arus kas",
            weight,
            fraction: 0.0,
            reason: "Belum ada data pemasukan untuk menilai stabilitas arus kas.".into(),
        };
    }
    let drop = seasonality.drop;
    let (fraction, verdict) = if drop < 0.15 {
        (1.0, "tergolong stabil")
    } else if drop <= 0.30 {
        (0.7, "masih wajar, namun perlu dicermati")
    } else {
        (0.4, "cukup berfluktuasi")
    };
    RawFactor {
        name: "Stabilitas arus kas",
        weight,
        fraction,
        reason: format!(
            "Pemasukan {} ({}) berdasarkan {}.",
            verdict,
            format_percent(drop),
            seasonality.basis
        ),
    }
}

/// 3. Lama usaha (15).
fn factor_business_age(years_running: Option<f64>) -> RawFactor {
    let weight = 15.0;
    let (fraction, reason) = match years_running {
        None => (0.3, "Lama usaha belum dicatat.".to_string()),
        Some(y) if y >= 3.0 => (1.0, format!("Usaha sudah berjalan {} tahun (≥ 3 tahun).", format_decimal(y, 1))),
        Some(y) if y >= 1.0 => (
            0.7,
            format!("Usaha sudah berjalan {} tahun (1–3 tahun).", format_decimal(y, 1)),
        ),
        Some(y) => (0.3, format!("Usaha baru berjalan {} tahun (< 1 tahun).", format_decimal(y, 1))),
    };
    RawFactor { name: "Lama usaha", weight, fraction, reason }
}

/// 4. Kelengkapan dokumen (15).
fn factor_documents(documents: &[Document]) -> RawFactor {
    let weight = 15.0;
    let (provided, missing) = split_documents(documents);
    let fraction = provided.len() as f64 / DOCUMENT_TYPES.len() as f64;
    let provided_names: Vec<&str> = provided.iter().map(|d| doc_name(d.as_str())).collect();
    let missing_names: Vec<&str> = missing.iter().map(|d| doc_name(d.as_str())).collect();
    let reason = match (provided_names.is_empty(), missing_names.is_empty()) {
        (true, false) => format!(
            "Belum ada dokumen yang tersedia ({} belum ada).",
            missing_names.join(", ")
        ),
        (false, true) => format!(
            "{}/{} dokumen lengkap ({}).",
            provided.len(),
            DOCUMENT_TYPES.len(),
            provided_names.join(", ")
        ),
        (false, false) => format!(
            "{}/{} dokumen tersedia ({} sudah ada; {} belum).",
            provided.len(),
            DOCUMENT_TYPES.len(),
            provided_names.join(", "),
            missing_names.join(", ")
        ),
        (true, true) => "Belum ada data dokumen.".to_string(),
    };
    RawFactor { name: "Kelengkapan dokumen", weight, fraction, reason }
}

/// 5. Margin laba (10).
fn factor_margin(transactions: &[Transaction], summary: &CashflowSummary) -> RawFactor {
    let weight = 10.0;
    if transactions.is_empty() || summary.avg_monthly_revenue <= 0 {
        return RawFactor {
            name: "Margin laba",
            weight,
            fraction: 0.0,
            reason: "Belum ada data pemasukan dan pengeluaran untuk menghitung margin.".into(),
        };
    }
    let margin = summary.avg_monthly_net_profit as f64 / summary.avg_monthly_revenue as f64;
    let (fraction, verdict) = if summary.avg_monthly_net_profit <= 0 {
        (0.15, "usaha masih merugi")
    } else if margin >= 0.30 {
        (1.0, "sehat")
    } else if margin >= 0.15 {
        (0.7, "cukup tipis")
    } else {
        (0.3, "sangat tipis")
    };
    RawFactor {
        name: "Margin laba",
        weight,
        fraction,
        reason: format!(
            "Margin laba bersih {} — {}; laba {} dari omzet {} per bulan.",
            format_percent(margin),
            verdict,
            format_rupiah(summary.avg_monthly_net_profit),
            format_rupiah(summary.avg_monthly_revenue)
        ),
    }
}

/// 6. Rekam jejak transaksi (10).
fn factor_track_record(transactions: &[Transaction], summary: &CashflowSummary) -> RawFactor {
    let weight = 10.0;
    if transactions.is_empty() {
        return RawFactor {
            name: "Rekam jejak transaksi",
            weight,
            fraction: 0.0,
            reason: "Belum ada riwayat transaksi yang tercatat.".into(),
        };
    }
    let weeks = summary.weeks_of_data;
    let (fraction, verdict) = if weeks >= 4.0 {
        (1.0, "sudah memadai")
    } else if weeks >= 2.0 {
        (0.6, "masih terbatas")
    } else {
        (0.3, "sangat terbatas")
    };
    RawFactor {
        name: "Rekam jejak transaksi",
        weight,
        fraction,
        reason: format!(
            "Tersedia {} hari data transaksi ({} minggu) — {}.",
            summary.span_days,
            format_decimal(weeks, 1),
            verdict
        ),
    }
}

pub fn score_category(score: i64) -> &'static str {
    if score >= 80 {
        "Layak"
    } else if score >= 65 {
        "Layak dengan catatan"
    } else if score >= 50 {
        "Perlu perbaikan"
    } else {
        "Belum layak"
    }
}

/// Agent 1 (UMKM-facing) readiness label, using the same score.
pub fn readiness_category(score: i64) -> &'static str {
    if score >= 75 {
        "Siap"
    } else if score >= 60 {
        "Cukup siap"
    } else {
        "Belum siap"
    }
}

// ---------------------------------------------------------------------------
// Recommendation (rule-based, deterministic)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Recommendation {
    pub requested_amount: i64,
    pub recommended_limit: i64,
    pub recommended_tenor_months: i64,
    pub max_loan: i64,
    pub installment_capacity: i64,
    pub requested_installment: i64,
    pub installment_ratio: f64,
    pub risk_level: String,
    pub main_risks: Vec<String>,
    pub conditions: Vec<String>,
}

pub fn build_recommendation(
    applicant: &Applicant,
    score: &ScoreResult,
    flags: &[Flag],
    plan: &LoanPlan,
    summary: &CashflowSummary,
    seasonality: &Seasonality,
    documents: &[Document],
) -> Recommendation {
    let high_flags = flags.iter().filter(|f| f.severity == "high").count();
    let risk_level = if score.score >= 80 && high_flags == 0 {
        "rendah"
    } else if score.score >= 65 && high_flags == 0 {
        "sedang"
    } else {
        "tinggi"
    };

    let mut main_risks: Vec<String> = Vec::new();
    let mut conditions: Vec<String> = Vec::new();
    let (_, missing) = split_documents(documents);

    // Payment capacity
    if plan.requested_amount > 0 {
        if plan.installment_capacity <= 0 {
            main_risks.push("Kemampuan angsuran bulanan belum terukur dari arus kas.".into());
            conditions.push("Minta bukti arus kas minimal 4 minggu sebelum plafon ditetapkan.".into());
        } else if plan.installment_ratio > 1.0 {
            main_risks.push(format!(
                "Angsuran pengajuan {} per bulan melebihi kemampuan angsuran {} per bulan.",
                format_rupiah(plan.requested_installment),
                format_rupiah(plan.installment_capacity)
            ));
        } else if plan.installment_ratio > 0.7 {
            main_risks.push(format!(
                "Angsuran pengajuan {} per bulan menyerap {} dari kemampuan angsuran bulanan.",
                format_rupiah(plan.requested_installment),
                format_percent_round(plan.installment_ratio)
            ));
        }
    }

    if plan.recommended_limit < plan.requested_amount && plan.recommended_limit > 0 {
        conditions.push(format!(
            "Sesuaikan plafon pengajuan menjadi maksimal {}.",
            format_rupiah(plan.recommended_limit)
        ));
    }
    if plan.recommended_tenor_months != 12 {
        conditions.push(format!(
            "Gunakan tenor {} bulan sesuai simulasi kemampuan angsuran.",
            plan.recommended_tenor_months
        ));
    }

    // Cash-flow stability
    if !summary.months.is_empty() {
        if seasonality.drop > 0.30 {
            main_risks.push(format!(
                "Pemasukan berfluktuasi {}; arus kas belum stabil.",
                format_percent(seasonality.drop)
            ));
            conditions.push(
                "Minta rekening koran 3 bulan terakhir untuk memverifikasi kestabilan arus kas.".into(),
            );
        } else if seasonality.drop > 0.15 {
            main_risks.push(format!(
                "Pemasukan cukup berfluktuasi ({}).",
                format_percent(seasonality.drop)
            ));
        }
    }

    // Margin
    if summary.avg_monthly_revenue > 0 {
        let margin = summary.avg_monthly_net_profit as f64 / summary.avg_monthly_revenue as f64;
        if summary.avg_monthly_net_profit <= 0 {
            main_risks.push("Usaha mencatat kerugian pada periode yang dianalisis.".into());
            conditions.push(
                "Minta rencana perbaikan margin dan bukti pemisahan keuangan usaha–rumah tangga.".into(),
            );
        } else if margin < 0.15 {
            main_risks.push(format!("Margin laba bersih sangat tipis ({}).", format_percent(margin)));
            conditions.push(
                "Verifikasi harga pokok penjualan dan pisahkan pengeluaran usaha dari rumah tangga.".into(),
            );
        } else if margin < 0.30 {
            main_risks.push(format!("Margin laba bersih {} masih sedang.", format_percent(margin)));
            conditions.push(
                "Lakukan verifikasi harga pokok penjualan sebelum plafon dinaikkan.".into(),
            );
        }
    }

    // Business age
    if let Some(years) = applicant.years_running {
        if years < 1.0 {
            main_risks.push(format!(
                "Usaha baru berjalan {} tahun sehingga rekam jejaknya masih singkat.",
                format_decimal(years, 1)
            ));
            conditions.push("Verifikasi lapangan dan wawancara nasabah untuk memastikan kapasitas usaha.".into());
        } else if years < 3.0 {
            main_risks.push(format!(
                "Usaha berjalan {} tahun, belum melewati 3 tahun.",
                format_decimal(years, 1)
            ));
        }
    } else {
        main_risks.push("Lama usaha belum tercatat.".into());
    }

    // Documents
    if !missing.is_empty() {
        let names: Vec<&str> = missing.iter().map(|d| doc_name(d.as_str())).collect();
        main_risks.push(format!("Dokumen belum lengkap: {}.", names.join(", ")));
        for doc in &missing {
            conditions.push(format!("Lampirkan {} sebelum pencairan.", doc_name(doc.as_str())));
        }
    }

    // Anomaly flags
    for flag in flags.iter().filter(|f| f.severity == "high") {
        main_risks.push(flag.title.clone());
    }
    if high_flags > 0 {
        conditions.push("Minta penjelasan tertulis dan bukti pendukung atas temuan risiko berlabel tinggi.".into());
    }

    if conditions.is_empty() {
        conditions.push("Lakukan verifikasi lapangan dan wawancara nasabah sebelum keputusan akhir.".into());
    }

    Recommendation {
        requested_amount: plan.requested_amount,
        recommended_limit: plan.recommended_limit,
        recommended_tenor_months: plan.recommended_tenor_months,
        max_loan: plan.max_loan,
        installment_capacity: plan.installment_capacity,
        requested_installment: plan.requested_installment,
        installment_ratio: plan.installment_ratio,
        risk_level: risk_level.to_string(),
        main_risks,
        conditions,
    }
}

// ---------------------------------------------------------------------------
// Readiness steps (Agent 1)
// ---------------------------------------------------------------------------

pub fn readiness_steps(
    applicant: &Applicant,
    documents: &[DocumentStatus],
    summary: &CashflowSummary,
    seasonality: &Seasonality,
    plan: &LoanPlan,
) -> Vec<String> {
    let mut steps: Vec<String> = Vec::new();
    for doc in documents.iter().filter(|d| !d.provided) {
        steps.push(match doc.r#type.as_str() {
            "KTP" => "Lampirkan foto KTP pemilik usaha.".into(),
            "NIB" => "Urus dan lampirkan NIB (Nomor Induk Berusaha) lewat OSS.".into(),
            "NPWP" => "Lampirkan NPWP pemilik usaha.".into(),
            "REKENING_USAHA" => {
                "Buka rekening khusus usaha yang terpisah dari rekening pribadi, lalu lampirkan rekening koran 3 bulan terakhir.".into()
            }
            _ => "Lengkapi dokumen usaha.".into(),
        });
    }

    if summary.transaction_count == 0 || summary.weeks_of_data < 4.0 {
        steps.push("Catat penjualan harian minimal 4 minggu berturut-turut (foto catatan atau buku kas).".into());
    }

    if applicant.years_running.unwrap_or(0.0) < 3.0 {
        steps.push("Lengkapi bukti lama usaha (NIB, izin usaha, atau foto kegiatan usaha).".into());
    }

    if plan.requested_amount > 0 && plan.installment_ratio > 0.7 {
        if plan.recommended_limit > 0 {
            steps.push(format!(
                "Sesuaikan pengajuan ke sekitar {} atau minta tenor lebih panjang agar angsuran di bawah 70% kemampuan.",
                format_rupiah(plan.recommended_limit)
            ));
        } else {
            steps.push("Turunkan plafon pengajuan karena kemampuan angsuran belum cukup menutup angsuran saat ini.".into());
        }
    }

    if summary.avg_monthly_revenue > 0 {
        let margin = summary.avg_monthly_net_profit as f64 / summary.avg_monthly_revenue as f64;
        if margin < 0.30 {
            steps.push("Catat semua pengeluaran usaha (bahan, gas, kemasan) dan pisahkan dari pengeluaran rumah tangga agar margin terlihat jelas.".into());
        }
    }

    if !summary.months.is_empty() && seasonality.drop > 0.30 {
        steps.push("Catat pemasukan setiap hari secara rutin agar pola musiman terlihat wajar.".into());
    }

    if steps.is_empty() {
        steps.push("Pertahankan pencatatan rutin dan lampirkan bukti transaksi terbaru setiap bulan.".into());
    }
    steps
}

// ---------------------------------------------------------------------------
// Shared helpers
// ---------------------------------------------------------------------------

/// Short lowercase document name for use inside sentences.
pub fn doc_name(doc_type: &str) -> &'static str {
    match doc_type {
        "KTP" => "KTP",
        "NIB" => "NIB",
        "NPWP" => "NPWP",
        "REKENING_USAHA" => "rekening usaha",
        other => {
            // Fall back to the display label; keeps unknown types readable.
            let _ = other;
            document_label(other)
        }
    }
}

/// Splits documents into (provided, missing) across all four required types.
pub fn split_documents(documents: &[Document]) -> (Vec<String>, Vec<String>) {
    let mut provided = Vec::new();
    let mut missing = Vec::new();
    for doc_type in DOCUMENT_TYPES {
        let is_provided = documents
            .iter()
            .any(|d| d.r#type == doc_type && d.status == "provided");
        if is_provided {
            provided.push(doc_type.to_string());
        } else {
            missing.push(doc_type.to_string());
        }
    }
    (provided, missing)
}
