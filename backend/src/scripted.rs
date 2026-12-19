//! Scripted demo mode and canned fallbacks.
//!
//! - [`scripted_chat`] replays a pre-written Indonesian conversation for the
//!   hero scenario (Dapur Bu Rina) while writing the same data to the database
//!   that the live LLM tools would write.
//! - [`canned_analysis`] and [`canned_memo`] build narrative text from the
//!   deterministic numbers, so scripted mode and LLM failures still produce
//!   consistent, figure-accurate output.

use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::engine::{self, Computed, ReadinessCard};
use crate::error::AppResult;
use crate::finance::{
    format_decimal, format_percent, format_percent_round, format_rupiah, installment,
};
use crate::fixtures;
use crate::models::{
    AnalysisNarrative, Applicant, FactorExplanation, MemoDraft, Transaction,
};

pub struct ChatReply {
    pub reply: String,
    pub readiness_card: Option<ReadinessCard>,
}

// ---------------------------------------------------------------------------
// Scripted conversation lines
// ---------------------------------------------------------------------------

const SCRIPT_GREETING: &str = "Halo, Bu Rina! Senang bertemu 😊 Saya Pendamping UMKM dari SiapKredit. Tugas saya bantu rapikan catatan usaha Dapur Bu Rina supaya lebih siap kalau mau mengajukan KUR atau kredit mikro.\n\nBoleh cerita dulu, usaha kateringnya sudah jalan berapa lama ya?";

const SCRIPT_DURATION: &str = "Wah, 2,5 tahun dan sudah punya pelanggan tetap — keren, Bu! Berarti Dapur Bu Rina sudah cukup dikenal di Sumedang ya.\n\nSekarang saya mau tahu soal pemasukannya. Dalam sehari biasanya omset katering sekitar berapa? Kalau nggak ingat persis, kira-kira aja, misalnya \"800rb\" atau \"1,2jt\".";

const SCRIPT_REVENUE: &str = "Siap, omset harian sekitar Rp800.000–Rp1.200.000 sudah saya catat ya, Bu.\n\nKalau untuk bahan baku, gas, kemasan, sewa dapur, dan upah, kira-kira berapa persen dari omset yang keluar tiap hari? Angka kasarnya aja boleh kok.";

const SCRIPT_COSTS: &str = "Oke, biaya operasional sekitar 65–70% dari omset. Berarti laba bersihnya masih sehat, Bu 👍\n\nRencananya pinjaman ini mau dipakai untuk apa, dan kira-kira butuh berapa? Sebut aja, misalnya \"30jt buat beli freezer\".";

const SCRIPT_PURPOSE: &str = "Baik, pengajuan Rp30.000.000 untuk beli freezer dan tambah kapasitas produksi sudah saya catat.\n\nSupaya pengajuannya makin kuat, saya perlu lihat bukti usahanya. Boleh kirim foto catatan penjualan, struk, atau bukti transaksi 3–4 minggu terakhir? Bisa juga screenshot mutasi rekening atau marketplace. Tinggal tekan tombol kamera di bawah, atau coba tombol \"Pakai foto contoh\" ya, Bu.";

const PHOTO_REPLY: &str = "Wah, catatannya lumayan rapi, Bu! Sudah saya baca dan saya masukkan ke laporan: ada 28 hari transaksi, mulai dari pemasukan penjualan sampai pengeluaran bahan, gas, kemasan, upah, sewa, dan listrik.\n\nSatu lagi nih, Bu: dari KTP, NIB, NPWP, dan rekening khusus usaha, dokumen apa saja yang sudah Bu Rina punya?";

const PHOTO_FOLLOWUP_REPLY: &str = "Fotonya sudah saya terima dan catatannya sudah masuk ke laporan, Bu 😊\n\nSekarang, dari KTP, NIB, NPWP, dan rekening khusus usaha, dokumen apa saja yang sudah Bu Rina punya?";

// ---------------------------------------------------------------------------
// Scripted chat (state is derived from what is already in the database)
// ---------------------------------------------------------------------------

pub async fn scripted_chat(pool: &PgPool, applicant_id: Uuid, has_image: bool) -> AppResult<ChatReply> {
    let applicant = engine::get_applicant(pool, applicant_id).await?;
    let transactions = engine::get_transactions(pool, applicant_id).await?;
    let application = engine::get_application_by_applicant(pool, applicant_id).await?;
    let readiness: Option<ReadinessCard> = application
        .as_ref()
        .and_then(|a| a.readiness.as_ref())
        .and_then(|value| serde_json::from_value(value.clone()).ok());

    // 1. Image message: load the hidden hero fixture (or acknowledge extra photos).
    if has_image {
        if transactions.is_empty() {
            apply_hero_profile(pool, applicant_id).await?;
            load_hero_fixture(pool, &applicant).await?;
            return Ok(ChatReply { reply: PHOTO_REPLY.to_string(), readiness_card: None });
        }
        return Ok(ChatReply { reply: PHOTO_FOLLOWUP_REPLY.to_string(), readiness_card: None });
    }

    // 2. Readiness already computed: helpful follow-up answers.
    if let Some(card) = readiness {
        let messages = engine::get_messages(pool, applicant_id).await?;
        let last_user_text = messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("");
        return Ok(ChatReply {
            reply: follow_up_reply(&applicant, &card, last_user_text),
            readiness_card: None,
        });
    }

    // 3. Transactions exist but readiness not computed yet -> the user is
    //    answering the document question. Mark documents and compute readiness.
    if !transactions.is_empty() {
        for (doc_type, status) in [
            ("KTP", "provided"),
            ("NIB", "provided"),
            ("NPWP", "provided"),
            ("REKENING_USAHA", "missing"),
        ] {
            engine::upsert_document(pool, applicant_id, doc_type, status).await?;
        }
        let (card, _application) = engine::compute_readiness(pool, applicant_id).await?;
        let reply = readiness_reply(&card);
        return Ok(ChatReply { reply, readiness_card: Some(card) });
    }

    // 4. Text conversation before any transaction exists: advance the script.
    let messages = engine::get_messages(pool, applicant_id).await?;
    let step = messages
        .iter()
        .filter(|m| m.role == "user" && m.image_url.is_none())
        .count();

    let reply = match step {
        1 => {
            apply_hero_profile(pool, applicant_id).await?;
            SCRIPT_GREETING.to_string()
        }
        2 => {
            set_years_if_missing(pool, applicant_id, 2.5).await?;
            SCRIPT_DURATION.to_string()
        }
        3 => {
            set_daily_revenue_if_missing(pool, applicant_id, 800_000, 1_200_000).await?;
            SCRIPT_REVENUE.to_string()
        }
        4 => SCRIPT_COSTS.to_string(),
        5 => {
            set_request_if_missing(pool, applicant_id, fixtures::HERO_REQUESTED_AMOUNT, fixtures::HERO_PURPOSE)
                .await?;
            SCRIPT_PURPOSE.to_string()
        }
        _ => {
            // The user kept typing instead of sending a photo: treat it as typed sales notes.
            apply_hero_profile(pool, applicant_id).await?;
            set_daily_revenue_if_missing(pool, applicant_id, 800_000, 1_200_000).await?;
            set_request_if_missing(pool, applicant_id, fixtures::HERO_REQUESTED_AMOUNT, fixtures::HERO_PURPOSE)
                .await?;
            load_hero_fixture(pool, &applicant).await?;
            PHOTO_REPLY.to_string()
        }
    };

    Ok(ChatReply { reply, readiness_card: None })
}

async fn load_hero_fixture(pool: &PgPool, applicant: &Applicant) -> AppResult<()> {
    let today = Utc::now().date_naive();
    let rows: Vec<Transaction> = fixtures::hero_transactions(applicant.id, today);
    engine::insert_transactions(pool, &rows)
        .await
        .map_err(crate::error::AppError::internal)
}

async fn apply_hero_profile(pool: &PgPool, applicant_id: Uuid) -> AppResult<()> {
    sqlx::query(
        "UPDATE applicants SET \
            business_name = COALESCE(business_name, $2), \
            business_type = COALESCE(business_type, $3), \
            location = COALESCE(location, $4), \
            years_running = COALESCE(years_running, $5) \
         WHERE id = $1",
    )
    .bind(applicant_id)
    .bind(fixtures::HERO_BUSINESS)
    .bind(fixtures::HERO_BUSINESS_TYPE)
    .bind(fixtures::HERO_LOCATION)
    .bind(2.5_f64)
    .execute(pool)
    .await?;
    Ok(())
}

async fn set_years_if_missing(pool: &PgPool, applicant_id: Uuid, years: f64) -> AppResult<()> {
    sqlx::query("UPDATE applicants SET years_running = COALESCE(years_running, $2) WHERE id = $1")
        .bind(applicant_id)
        .bind(years)
        .execute(pool)
        .await?;
    Ok(())
}

async fn set_daily_revenue_if_missing(pool: &PgPool, applicant_id: Uuid, min: i64, max: i64) -> AppResult<()> {
    sqlx::query(
        "UPDATE applicants SET \
            daily_revenue_min = COALESCE(daily_revenue_min, $2), \
            daily_revenue_max = COALESCE(daily_revenue_max, $3) \
         WHERE id = $1",
    )
    .bind(applicant_id)
    .bind(min)
    .bind(max)
    .execute(pool)
    .await?;
    Ok(())
}

async fn set_request_if_missing(
    pool: &PgPool,
    applicant_id: Uuid,
    amount: i64,
    purpose: &str,
) -> AppResult<()> {
    sqlx::query(
        "UPDATE applicants SET \
            requested_amount = COALESCE(requested_amount, $2), \
            purpose = COALESCE(purpose, $3) \
         WHERE id = $1",
    )
    .bind(applicant_id)
    .bind(amount)
    .bind(purpose)
    .execute(pool)
    .await?;
    Ok(())
}

fn readiness_reply(card: &ReadinessCard) -> String {
    let limit_text = if card.recommended_limit > 0 {
        format!(
            "{} (tenor {} bulan)",
            format_rupiah(card.recommended_limit),
            card.recommended_tenor_months
        )
    } else {
        "belum dapat direkomendasikan".to_string()
    };
    let steps: String = card
        .steps
        .iter()
        .enumerate()
        .map(|(i, step)| format!("{}. {}", i + 1, step))
        .collect::<Vec<_>>()
        .join("\n");

    format!(
        "Makasih, Bu Rina! Semua data sudah saya rekap. Ini ringkasan kesiapan usaha Dapur Bu Rina:\n\n\
         📊 Skor kesiapan: {score}/100 — {category} (penilaian bank: \"{bpr}\")\n\
         💰 Rata-rata omzet: {revenue}/bulan\n\
         🧾 Rata-rata biaya: {expenses}/bulan\n\
         ✅ Laba bersih: {net}/bulan\n\
         🏦 Kemampuan angsuran: {capacity}/bulan\n\
         🤝 Saran plafon: {limit}\n\n\
         Yang bisa ditingkatkan biar makin siap:\n{steps}\n\n\
         Kalau sudah siap, tekan tombol \"Kirim ke BPR\" di kartu ringkasan ya, Bu. Nanti analis BPR yang akan meninjau. Saya tidak bisa menjanjikan pinjaman disetujui, tapi dengan catatan serapi ini peluang Dapur Bu Rina dinilai layak jauh lebih besar 😊",
        score = card.score,
        category = card.category,
        bpr = card.bpr_category,
        revenue = format_rupiah(card.avg_monthly_revenue),
        expenses = format_rupiah(card.avg_monthly_expenses),
        net = format_rupiah(card.avg_monthly_net_profit),
        capacity = format_rupiah(card.installment_capacity),
        limit = limit_text,
        steps = steps,
    )
}

fn follow_up_reply(applicant: &Applicant, card: &ReadinessCard, last_user_text: &str) -> String {
    let lower = last_user_text.to_lowercase();
    let name = applicant.name.clone();

    if lower.contains("rekening") {
        return "Rekening khusus usaha bisa dibuka di bank terdekat, Bu, cukup bawa KTP dan NIB. Nanti kalau sudah ada, lampirkan rekening koran 3 bulan terakhir waktu mengajukan ya. Ada lagi yang mau ditanyakan?".to_string();
    }
    if lower.contains("skor") || lower.contains("nilai") {
        return format!(
            "Skor kesiapan {} sekarang {}/100 ({}), Bu. Rinciannya ada di kartu ringkasan di bawah, lengkap dengan langkah yang bisa ditingkatkan. Kalau mau, kita bahas satu per satu?",
            applicant.business_name.clone().unwrap_or_else(|| "usaha".into()),
            card.score,
            card.category
        );
    }
    if lower.contains("terima kasih") || lower.contains("makasih") || lower.contains("thanks") {
        return format!(
            "Sama-sama, {name}! Semoga makin lancar usahanya 😊 Kalau sudah yakin, tekan tombol \"Kirim ke BPR\" di kartu ringkasan ya."
        );
    }
    if lower.contains("kirim") || lower.contains("ajukan") || lower.contains("bpr") {
        return "Siap! Pengajuan dikirim lewat tombol \"Kirim ke BPR\" di kartu ringkasan ya, Bu. Setelah terkirim, analis BPR yang akan meninjau dan menghubungi Bu Rina. Saya tidak bisa menjanjikan persetujuan, tetapi catatan Bu Rina sudah jauh lebih siap.".to_string();
    }
    "Semua catatan Bu Rina sudah tersimpan aman. Kalau sudah yakin, tekan tombol \"Kirim ke BPR\" di kartu ringkasan ya, Bu. Ada lagi yang mau ditanyakan?".to_string()
}

// ---------------------------------------------------------------------------
// Canned analysis (deterministic numbers -> Indonesian narrative)
// ---------------------------------------------------------------------------

fn push_unique(list: &mut Vec<String>, item: String) {
    if !item.trim().is_empty() && !list.iter().any(|existing| existing == &item) {
        list.push(item);
    }
}

fn lowercase_first(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => {
            let rest: String = chars.collect();
            let rest_starts_upper = rest.chars().next().map(|c| c.is_uppercase()).unwrap_or(false);
            if rest_starts_upper {
                format!("{first}{rest}")
            } else {
                format!("{}{}", first.to_lowercase(), rest)
            }
        }
        None => String::new(),
    }
}

pub fn canned_analysis(applicant: &Applicant, computed: &Computed) -> AnalysisNarrative {
    let summary = &computed.summary;
    let plan = &computed.plan;
    let score = &computed.score;
    let rec = &computed.recommendation;
    let business = applicant.business_name.clone().unwrap_or_else(|| applicant.name.clone());
    let purpose = lowercase_first(
        applicant.purpose.as_deref().unwrap_or("kebutuhan usaha"),
    );
    let requested_label = if plan.requested_amount > 0 {
        format_rupiah(plan.requested_amount)
    } else {
        "yang belum disebutkan nominalnya".to_string()
    };
    let high_flags: Vec<&crate::anomalies::Flag> =
        computed.flags.iter().filter(|f| f.severity == "high").collect();
    let provided_count = computed.documents.iter().filter(|d| d.provided).count();
    let margin = if summary.avg_monthly_revenue > 0 {
        summary.avg_monthly_net_profit as f64 / summary.avg_monthly_revenue as f64
    } else {
        0.0
    };

    // Executive summary ------------------------------------------------------
    let mut executive_summary = format!(
        "{} ({}) mengajukan kredit {} untuk {}. Skor kredit {}/100 ({}). Rata-rata omzet {} per bulan dengan laba bersih {} dan kemampuan angsuran {} per bulan; sistem merekomendasikan plafon {} dengan tenor {} bulan.",
        applicant.name,
        business,
        requested_label,
        purpose,
        score.score,
        score.category,
        format_rupiah(summary.avg_monthly_revenue),
        format_rupiah(summary.avg_monthly_net_profit),
        format_rupiah(plan.installment_capacity),
        format_rupiah(plan.recommended_limit),
        plan.recommended_tenor_months
    );
    if !high_flags.is_empty() {
        executive_summary.push_str(&format!(
            " Terdapat {} temuan risiko tinggi yang perlu diverifikasi sebelum keputusan diambil.",
            high_flags.len()
        ));
    }
    executive_summary.push_str(" Keputusan akhir tetap berada pada analis kredit.");

    // Strengths --------------------------------------------------------------
    let mut strengths: Vec<String> = Vec::new();
    if plan.requested_amount > 0 && plan.installment_capacity > 0 && plan.installment_ratio <= 1.0 {
        let label = if plan.installment_ratio <= 0.7 {
            "hanya"
        } else {
            "masih"
        };
        strengths.push(format!(
            "Kemampuan angsuran {} per bulan {} menutup angsuran pengajuan {} per bulan ({} dari kemampuan).",
            format_rupiah(plan.installment_capacity),
            label,
            format_rupiah(plan.requested_installment),
            format_percent_round(plan.installment_ratio)
        ));
    }
    if computed.seasonality.drop < 0.15 {
        strengths.push(format!(
            "Pemasukan relatif stabil dengan variasi {} antar periode.",
            format_percent(computed.seasonality.drop)
        ));
    }
    if let Some(years) = applicant.years_running {
        if years >= 3.0 {
            strengths.push(format!(
                "Usaha sudah berjalan {} tahun sehingga rekam jejak operasionalnya panjang.",
                format_decimal(years, 1)
            ));
        }
    }
    if margin >= 0.30 && summary.avg_monthly_net_profit > 0 {
        strengths.push(format!(
            "Margin laba bersih {} dari omzet {} per bulan tergolong sehat.",
            format_percent(margin),
            format_rupiah(summary.avg_monthly_revenue)
        ));
    }
    if summary.weeks_of_data >= 4.0 {
        strengths.push(format!(
            "Data transaksi tersedia {} hari ({} minggu), cukup untuk membaca pola arus kas.",
            summary.span_days,
            format_decimal(summary.weeks_of_data, 1)
        ));
    }
    if provided_count >= 3 {
        strengths.push(format!("{} dari 4 dokumen utama sudah tersedia.", provided_count));
    }
    if strengths.is_empty() {
        strengths.push("Pengajuan sudah dilengkapi profil usaha dan data transaksi untuk dianalisis.".into());
    }
    strengths.truncate(4);

    // Risks ------------------------------------------------------------------
    let mut risks: Vec<String> = Vec::new();
    for flag in &computed.flags {
        if flag.severity == "high" {
            push_unique(&mut risks, format!("{}: {}", flag.title, flag.detail));
        }
    }
    for risk in &rec.main_risks {
        push_unique(&mut risks, risk.clone());
    }
    for flag in &computed.flags {
        if flag.severity == "medium" {
            push_unique(&mut risks, format!("{}: {}", flag.title, flag.detail));
        }
    }
    if risks.is_empty() {
        risks.push("Tidak ada risiko utama yang menonjol dari data yang tersedia; verifikasi lapangan tetap diperlukan.".into());
    }
    risks.truncate(5);

    // Suggested conditions ---------------------------------------------------
    let mut suggested_conditions: Vec<String> = Vec::new();
    for condition in &rec.conditions {
        push_unique(&mut suggested_conditions, condition.clone());
    }
    for flag in &computed.flags {
        let extra = match flag.title.as_str() {
            "Pola angka bulat pada pemasukan" => {
                Some("Minta contoh struk atau screenshot pesanan untuk memverifikasi transaksi bernominal bulat.")
            }
            "Lonjakan pendapatan mingguan" => {
                Some("Minta bukti transaksi pendukung pada minggu dengan lonjakan pendapatan (misalnya pesanan besar atau pencairan marketplace).")
            }
            "Rasio biaya terlalu rendah" => {
                Some("Verifikasi seluruh komponen biaya usaha di lapangan.")
            }
            "Rasio biaya terlalu tinggi" => {
                Some("Minta rincian biaya dan rencana efisiensi sebelum plafon ditetapkan.")
            }
            "Data transaksi masih minim" => {
                Some("Kumpulkan data transaksi minimal 4 minggu sebelum keputusan kredit.")
            }
            _ => None,
        };
        if let Some(extra) = extra {
            push_unique(&mut suggested_conditions, extra.to_string());
        }
    }

    // Per-factor explanations ------------------------------------------------
    let payment = if plan.requested_amount <= 0 {
        "Belum ada nominal pengajuan yang dapat dinilai.".to_string()
    } else if plan.installment_capacity <= 0 {
        format!(
            "Kemampuan angsuran belum terukur dari arus kas, sehingga angsuran pengajuan {} per bulan belum dapat dinilai aman.",
            format_rupiah(plan.requested_installment)
        )
    } else if plan.installment_ratio <= 0.7 {
        format!(
            "Angsuran pengajuan {} per bulan hanya {} dari kemampuan angsuran {} sehingga cicilan tidak membebani arus kas.",
            format_rupiah(plan.requested_installment),
            format_percent_round(plan.installment_ratio),
            format_rupiah(plan.installment_capacity)
        )
    } else if plan.installment_ratio <= 1.0 {
        format!(
            "Angsuran pengajuan {} per bulan menyerap {} dari kemampuan angsuran {}; masih terbayar tetapi sisa arus kas tipis.",
            format_rupiah(plan.requested_installment),
            format_percent_round(plan.installment_ratio),
            format_rupiah(plan.installment_capacity)
        )
    } else {
        format!(
            "Angsuran pengajuan {} per bulan melampaui kemampuan angsuran {} ({}), sehingga perlu penyesuaian plafon atau tenor.",
            format_rupiah(plan.requested_installment),
            format_rupiah(plan.installment_capacity),
            format_percent_round(plan.installment_ratio)
        )
    };

    let drop = computed.seasonality.drop;
    let stability = if drop < 0.15 {
        format!(
            "Pemasukan stabil dengan variasi hanya {} ({}) sehingga arus kas mudah diproyeksikan.",
            format_percent(drop),
            computed.seasonality.basis
        )
    } else if drop <= 0.30 {
        format!(
            "Variasi pemasukan {} ({}) masih wajar, namun perlu dicermati pada periode sepi.",
            format_percent(drop),
            computed.seasonality.basis
        )
    } else {
        format!(
            "Variasi pemasukan mencapai {} ({}) sehingga arus kas rentan naik-turun dan perlu penyangga.",
            format_percent(drop),
            computed.seasonality.basis
        )
    };

    let years = applicant.years_running.unwrap_or(0.0);
    let age = if applicant.years_running.is_none() {
        "Lama usaha belum tercatat sehingga belum dapat dinilai.".to_string()
    } else if years >= 3.0 {
        format!(
            "Usaha berjalan {} tahun, melewati batas 3 tahun yang menunjukkan rekam jejak matang.",
            format_decimal(years, 1)
        )
    } else if years >= 1.0 {
        format!(
            "Usaha berjalan {} tahun; sudah melewati fase awal tetapi belum mencapai 3 tahun.",
            format_decimal(years, 1)
        )
    } else {
        format!(
            "Usaha baru berjalan {} tahun sehingga rekam jejaknya masih singkat.",
            format_decimal(years, 1)
        )
    };

    let missing: Vec<String> = computed
        .documents
        .iter()
        .filter(|d| !d.provided)
        .map(|d| d.label.clone())
        .collect();
    let docs = if missing.is_empty() {
        format!("{provided_count} dari 4 dokumen tersedia; seluruh dokumen utama lengkap.")
    } else {
        format!(
            "{provided_count} dari 4 dokumen tersedia; yang belum ada: {}.",
            missing.join(", ")
        )
    };

    let profit = if summary.avg_monthly_revenue <= 0 {
        "Belum ada data pemasukan untuk menghitung margin.".to_string()
    } else if summary.avg_monthly_net_profit <= 0 {
        format!(
            "Usaha mencatat kerugian {} per bulan dari omzet {}.",
            format_rupiah(summary.avg_monthly_net_profit),
            format_rupiah(summary.avg_monthly_revenue)
        )
    } else {
        format!(
            "Margin laba bersih {} ({} per bulan dari omzet {}); {}.",
            format_percent(margin),
            format_rupiah(summary.avg_monthly_net_profit),
            format_rupiah(summary.avg_monthly_revenue),
            if margin >= 0.30 { "tergolong sehat" } else if margin >= 0.15 { "cukup tipis" } else { "sangat tipis" }
        )
    };

    let track = if summary.transaction_count == 0 {
        "Belum ada riwayat transaksi yang tercatat.".to_string()
    } else {
        format!(
            "Data transaksi mencakup {} hari ({} minggu) dengan {} entri; {}.",
            summary.span_days,
            format_decimal(summary.weeks_of_data, 1),
            summary.transaction_count,
            if summary.weeks_of_data >= 4.0 {
                "sudah memadai untuk analisis"
            } else if summary.weeks_of_data >= 2.0 {
                "masih terbatas"
            } else {
                "sangat terbatas"
            }
        )
    };

    let factor_explanations = vec![
        FactorExplanation { factor: "Kemampuan bayar".into(), explanation: payment },
        FactorExplanation { factor: "Stabilitas arus kas".into(), explanation: stability },
        FactorExplanation { factor: "Lama usaha".into(), explanation: age },
        FactorExplanation { factor: "Kelengkapan dokumen".into(), explanation: docs },
        FactorExplanation { factor: "Margin laba".into(), explanation: profit },
        FactorExplanation { factor: "Rekam jejak transaksi".into(), explanation: track },
    ];

    AnalysisNarrative { executive_summary, strengths, risks, suggested_conditions, factor_explanations }
}

// ---------------------------------------------------------------------------
// Canned credit memo
// ---------------------------------------------------------------------------

pub fn canned_memo(applicant: &Applicant, computed: &Computed, narrative: &AnalysisNarrative) -> MemoDraft {
    let summary = &computed.summary;
    let plan = &computed.plan;
    let score = &computed.score;
    let business = applicant.business_name.clone().unwrap_or_else(|| applicant.name.clone());
    let business_type = applicant.business_type.clone().unwrap_or_else(|| "usaha mikro".into());
    let location = applicant.location.clone().unwrap_or_else(|| "lokasi belum tercatat".into());
    let purpose = lowercase_first(applicant.purpose.as_deref().unwrap_or("kebutuhan usaha"));
    let years = applicant
        .years_running
        .map(|y| format!("{} tahun", format_decimal(y, 1)))
        .unwrap_or_else(|| "belum tercatat".into());
    let margin = if summary.avg_monthly_revenue > 0 {
        summary.avg_monthly_net_profit as f64 / summary.avg_monthly_revenue as f64
    } else {
        0.0
    };

    // 1. Ringkasan Pengajuan
    let ringkasan_pengajuan = format!(
        "Nasabah {} pemilik usaha {} ({}) di {} mengajukan kredit sebesar {} untuk {}. Berdasarkan analisis sistem, pengajuan memperoleh skor {}/100 dengan kategori \"{}\" dan tingkat risiko {}. Sistem merekomendasikan plafon {} dengan tenor {} bulan. Rekomendasi ini bukan keputusan kredit dan tetap menunggu penilaian analis.",
        applicant.name,
        business,
        business_type,
        location,
        format_rupiah(plan.requested_amount),
        purpose,
        score.score,
        score.category,
        computed.recommendation.risk_level,
        format_rupiah(plan.recommended_limit),
        plan.recommended_tenor_months
    );

    // 2. Profil Usaha
    let provided: Vec<String> = computed.documents.iter().filter(|d| d.provided).map(|d| d.label.clone()).collect();
    let missing: Vec<String> = computed.documents.iter().filter(|d| !d.provided).map(|d| d.label.clone()).collect();
    let daily_range = match (applicant.daily_revenue_min, applicant.daily_revenue_max) {
        (Some(min), Some(max)) => format!("{}–{}", format_rupiah(min), format_rupiah(max)),
        _ => "belum tercatat".to_string(),
    };
    let profil_usaha = format!(
        "Usaha {} bergerak di bidang {} dan telah berjalan {} di {}. Pemilik: {}. Omzet harian yang dilaporkan berkisar {}. Dokumen yang tersedia: {}. Dokumen yang belum tersedia: {}.",
        business,
        business_type,
        years,
        location,
        applicant.name,
        daily_range,
        if provided.is_empty() { "belum ada".to_string() } else { provided.join(", ") },
        if missing.is_empty() { "tidak ada".to_string() } else { missing.join(", ") }
    );

    // 3. Analisis Keuangan
    let analisis_keuangan = format!(
        "Rata-rata omzet bulanan {} dengan rata-rata biaya {} sehingga laba bersih {} (margin {}). Kemampuan angsuran dihitung 33% dari laba bersih, yaitu {} per bulan. Angsuran pengajuan {} per bulan (tenor 12 bulan, bunga 18% per tahun) menyerap {} dari kemampuan angsuran. Batas plafon maksimum berdasarkan kemampuan angsuran dan tenor yang disarankan adalah {}; plafon yang direkomendasikan {} (85% dari batas tersebut, dibulatkan ke bawah per Rp 5.000.000). {}",
        format_rupiah(summary.avg_monthly_revenue),
        format_rupiah(summary.avg_monthly_expenses),
        format_rupiah(summary.avg_monthly_net_profit),
        format_percent(margin),
        format_rupiah(plan.installment_capacity),
        format_rupiah(plan.requested_installment),
        format_percent_round(plan.installment_ratio),
        format_rupiah(plan.max_loan),
        format_rupiah(plan.recommended_limit),
        if computed.recommendation.risk_level == "rendah" {
            "Struktur angsuran tergolong ringan terhadap kemampuan nasabah."
        } else if computed.recommendation.risk_level == "sedang" {
            "Struktur angsuran masih dapat ditutup, namun ruang arus kas perlu dijaga."
        } else {
            "Struktur angsuran belum aman terhadap kemampuan nasabah sehingga perlu penyesuaian."
        }
    );

    // 4. Analisis Arus Kas
    let monthly_detail: String = summary
        .months
        .iter()
        .map(|m| {
            format!(
                "- {}: omzet {}, biaya {}, laba bersih {}{}",
                m.label,
                format_rupiah(m.revenue),
                format_rupiah(m.expenses),
                format_rupiah(m.net_profit),
                if m.extrapolated { " (proyeksi 30 hari dari rata-rata harian)" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let flags_text = if computed.flags.is_empty() {
        "Tidak ditemukan anomali signifikan pada data transaksi.".to_string()
    } else {
        format!(
            "Temuan anomali:\n{}",
            computed
                .flags
                .iter()
                .map(|f| format!("- [{}] {}: {}", f.severity.to_uppercase(), f.title, f.detail))
                .collect::<Vec<_>>()
                .join("\n")
        )
    };
    let analisis_arus_kas = format!(
        "Data transaksi mencakup {} hari ({} minggu, {} entri). {}Rata-rata pemasukan bulanan {} dan pengeluaran bulanan {}, dengan variasi pemasukan {} ({}).\n\nRincian per periode:\n{}\n\n{}",
        summary.span_days,
        format_decimal(summary.weeks_of_data, 1),
        summary.transaction_count,
        if summary.extrapolated {
            "Karena data kurang dari 30 hari, angka bulanan diproyeksikan ke 30 hari menggunakan rata-rata nilai harian. "
        } else {
            ""
        },
        format_rupiah(summary.avg_monthly_revenue),
        format_rupiah(summary.avg_monthly_expenses),
        format_percent(computed.seasonality.drop),
        computed.seasonality.basis,
        monthly_detail,
        flags_text
    );

    // 5. Risiko Utama
    let risiko_utama = narrative
        .risks
        .iter()
        .enumerate()
        .map(|(i, r)| format!("{}. {}", i + 1, r))
        .collect::<Vec<_>>()
        .join("\n");

    // 6. Mitigasi
    let mitigasi = narrative
        .suggested_conditions
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}. {}", i + 1, c))
        .collect::<Vec<_>>()
        .join("\n");

    // 7. Rekomendasi
    let limit_line = if plan.recommended_limit > 0 {
        let est = installment(plan.recommended_limit, plan.recommended_tenor_months, crate::finance::ANNUAL_RATE);
        format!(
            "- Plafon direkomendasikan: {}\n- Tenor: {} bulan\n- Estimasi angsuran: {} per bulan (asumsi bunga 18% per tahun, {})\n- Jumlah diminta nasabah: {} (angsuran 12 bulan: {} per bulan)",
            format_rupiah(plan.recommended_limit),
            plan.recommended_tenor_months,
            format_rupiah(est),
            if plan.requested_amount > plan.recommended_limit {
                format!("turun dari plafon yang diminta; selisih {}", format_rupiah(plan.requested_amount - plan.recommended_limit))
            } else {
                "sesuai kemampuan angsuran".to_string()
            },
            format_rupiah(plan.requested_amount),
            format_rupiah(plan.requested_installment)
        )
    } else {
        format!(
            "- Plafon direkomendasikan: belum dapat direkomendasikan (kemampuan angsuran {} per bulan belum memadai)\n- Tenor yang disarankan bila plafon disesuaikan: {} bulan\n- Jumlah diminta nasabah: {}",
            format_rupiah(plan.installment_capacity),
            plan.recommended_tenor_months,
            format_rupiah(plan.requested_amount)
        )
    };
    let rekomendasi = format!(
        "{}\n\nSyarat tambahan:\n{}\n\nCatatan: rekomendasi ini dihasilkan sistem berbasis aturan dan bukan keputusan kredit. Keputusan akhir berada pada analis kredit.",
        limit_line,
        narrative
            .suggested_conditions
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{}. {}", i + 1, c))
            .collect::<Vec<_>>()
            .join("\n")
    );

    MemoDraft {
        ringkasan_pengajuan,
        profil_usaha,
        analisis_keuangan,
        analisis_arus_kas,
        risiko_utama,
        mitigasi,
        rekomendasi,
    }
}

/// Keeps the AI's narrative but fills gaps from the deterministic canned text:
/// every score factor always gets an explanation, and empty fields fall back.
pub fn merge_analysis(llm: AnalysisNarrative, fallback: AnalysisNarrative) -> AnalysisNarrative {
    let AnalysisNarrative {
        executive_summary,
        strengths,
        risks,
        suggested_conditions,
        factor_explanations: llm_explanations,
    } = llm;

    let pick_text = |value: String, fb: String| if value.trim().is_empty() { fb } else { value.trim().to_string() };
    let pick_list = |value: Vec<String>, fb: Vec<String>| {
        let cleaned: Vec<String> = value
            .into_iter()
            .map(|item| item.trim().to_string())
            .filter(|item| !item.is_empty())
            .collect();
        if cleaned.is_empty() { fb } else { cleaned }
    };
    let factor_explanations = fallback
        .factor_explanations
        .iter()
        .map(|fb| {
            let found = llm_explanations
                .iter()
                .find(|item| item.factor.trim().eq_ignore_ascii_case(&fb.factor))
                .map(|item| item.explanation.trim().to_string())
                .filter(|text| !text.is_empty());
            FactorExplanation {
                factor: fb.factor.clone(),
                explanation: found.unwrap_or_else(|| fb.explanation.clone()),
            }
        })
        .collect();

    AnalysisNarrative {
        executive_summary: pick_text(executive_summary, fallback.executive_summary),
        strengths: pick_list(strengths, fallback.strengths),
        risks: pick_list(risks, fallback.risks),
        suggested_conditions: pick_list(suggested_conditions, fallback.suggested_conditions),
        factor_explanations,
    }
}

/// Keeps every non-empty memo section written by the AI; empty sections use canned text.
pub fn merge_memo(llm: MemoDraft, fallback: MemoDraft) -> MemoDraft {
    let pick = |value: String, fb: String| if value.trim().is_empty() { fb } else { value.trim().to_string() };
    MemoDraft {
        ringkasan_pengajuan: pick(llm.ringkasan_pengajuan, fallback.ringkasan_pengajuan),
        profil_usaha: pick(llm.profil_usaha, fallback.profil_usaha),
        analisis_keuangan: pick(llm.analisis_keuangan, fallback.analisis_keuangan),
        analisis_arus_kas: pick(llm.analisis_arus_kas, fallback.analisis_arus_kas),
        risiko_utama: pick(llm.risiko_utama, fallback.risiko_utama),
        mitigasi: pick(llm.mitigasi, fallback.mitigasi),
        rekomendasi: pick(llm.rekomendasi, fallback.rekomendasi),
    }
}
