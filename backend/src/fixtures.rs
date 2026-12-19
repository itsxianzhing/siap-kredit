//! Deterministic demo fixtures. The hero fixture is hidden until the UMKM
//! sends a photo (or mentions sales notes), then it is loaded as transactions.

use chrono::{Datelike, Duration, NaiveDate, Utc};
use uuid::Uuid;

use crate::models::{Document, Transaction, DOCUMENT_TYPES};

pub const HERO_NAME: &str = "Bu Rina";
pub const HERO_BUSINESS: &str = "Dapur Bu Rina";
pub const HERO_BUSINESS_TYPE: &str = "Katering rumahan";
pub const HERO_LOCATION: &str = "Sumedang";
pub const HERO_PURPOSE: &str = "Beli freezer dan tambah kapasitas produksi";
pub const HERO_REQUESTED_AMOUNT: i64 = 30_000_000;

pub const DEDI_NAME: &str = "Pak Dedi";
pub const DEDI_BUSINESS: &str = "Toko Kelontong Pak Dedi";
pub const DEDI_BUSINESS_TYPE: &str = "Toko kelontong";
pub const DEDI_LOCATION: &str = "Garut";

pub const SARI_NAME: &str = "Ibu Sari";
pub const SARI_BUSINESS: &str = "Sari Collection";
pub const SARI_BUSINESS_TYPE: &str = "Fashion online (marketplace)";
pub const SARI_LOCATION: &str = "Bandung";

pub fn tx(
    applicant_id: Uuid,
    date: NaiveDate,
    kind: &str,
    category: &str,
    description: &str,
    amount: i64,
    source: &str,
) -> Transaction {
    Transaction {
        id: Uuid::new_v4(),
        applicant_id,
        date,
        r#type: kind.to_string(),
        category: category.to_string(),
        description: description.to_string(),
        amount,
        source: source.to_string(),
        created_at: Utc::now(),
    }
}

/// Builds the four document rows; types listed in `provided` are "provided".
pub fn documents(applicant_id: Uuid, provided: &[&str]) -> Vec<Document> {
    DOCUMENT_TYPES
        .iter()
        .map(|doc_type| Document {
            id: Uuid::new_v4(),
            applicant_id,
            r#type: doc_type.to_string(),
            status: if provided.contains(doc_type) { "provided" } else { "missing" }.to_string(),
            created_at: Utc::now(),
        })
        .collect()
}

/// The `count` most recent full calendar months before `today`, oldest first.
pub fn last_full_months(today: NaiveDate, count: usize) -> Vec<(i32, u32)> {
    let mut result = Vec::new();
    let mut year = today.year();
    let mut month = today.month();
    for _ in 0..count {
        if month == 1 {
            month = 12;
            year -= 1;
        } else {
            month -= 1;
        }
        result.push((year, month));
    }
    result.reverse();
    result
}

fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 { (year + 1, 1) } else { (year, month + 1) };
    (NaiveDate::from_ymd_opt(next_year, next_month, 1).unwrap() - Duration::days(1)).day()
}

fn date_of(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).unwrap()
}

// ---------------------------------------------------------------------------
// HERO: Dapur Bu Rina — 28 days ending on `end_date`
// Monthly projection: omzet ~Rp27,8jt, biaya ~Rp18,9jt, laba ~Rp8,9jt,
// kemampuan angsuran Rp2,9jt, skor ~70.
// ---------------------------------------------------------------------------

const HERO_INCOME: [[i64; 7]; 4] = [
    [772_000, 863_000, 847_000, 905_000, 972_000, 1_108_000, 1_014_000],
    [758_000, 881_000, 834_000, 922_000, 995_000, 1_082_000, 1_038_000],
    [786_000, 849_000, 872_000, 898_000, 1_015_000, 1_123_000, 991_000],
    [764_000, 867_000, 828_000, 911_000, 968_000, 1_096_000, 1_022_000],
];

const HERO_INCOME_DESC: [(&str, &str); 7] = [
    ("Nasi box harian", "Penjualan nasi box harian"),
    ("Katering kantor", "Paket katering kantor 25 porsi"),
    ("Snack box rapat", "Snack box rapat 30 kotak"),
    ("Pesanan keluarga", "Pesanan acara keluarga"),
    ("Nasi box harian", "Penjualan nasi box harian"),
    ("Katering hajatan", "Katering hajatan 80 porsi"),
    ("Katering arisan", "Katering arisan ibu-ibu"),
];

/// Cash purchases per week: [belanja pasar, ayam & daging].
const HERO_BAHAN: [[i64; 2]; 4] = [
    [1_790_000, 894_000],
    [1_812_000, 894_000],
    [1_768_000, 883_000],
    [1_750_000, 874_000],
];
const HERO_GAS: [i64; 4] = [336_000, 349_000, 341_000, 344_000];
const HERO_KEMASAN: [i64; 4] = [274_000, 281_000, 287_000, 270_000];
const HERO_SEWA: i64 = 450_000;
const HERO_UPAH: i64 = 600_000;
const HERO_LISTRIK: i64 = 300_000;

pub fn hero_transactions(applicant_id: Uuid, end_date: NaiveDate) -> Vec<Transaction> {
    let mut rows = Vec::new();
    let start_date = end_date - Duration::days(27);

    for week in 0..4usize {
        let week_start = start_date + Duration::days((week * 7) as i64);
        for day in 0..7usize {
            let date = week_start + Duration::days(day as i64);
            let (category, description) = HERO_INCOME_DESC[day];
            rows.push(tx(
                applicant_id,
                date,
                "income",
                category,
                description,
                HERO_INCOME[week][day],
                "photo",
            ));
        }

        let bahan = HERO_BAHAN[week];
        rows.push(tx(applicant_id, week_start, "expense", "Bahan baku", "Belanja bahan pasar", bahan[0], "photo"));
        rows.push(tx(applicant_id, week_start + Duration::days(1), "expense", "Bahan baku", "Ayam & daging", bahan[1], "photo"));
        rows.push(tx(applicant_id, week_start + Duration::days(2), "expense", "Operasional", "Gas & transport belanja", HERO_GAS[week], "photo"));
        rows.push(tx(applicant_id, week_start + Duration::days(3), "expense", "Kemasan", "Kemasan & perlengkapan", HERO_KEMASAN[week], "photo"));
        if week == 1 {
            rows.push(tx(applicant_id, week_start + Duration::days(4), "expense", "Utilitas", "Listrik & air", HERO_LISTRIK, "photo"));
        }
        rows.push(tx(applicant_id, week_start + Duration::days(5), "expense", "Tenaga kerja", "Upah 2 kuli harian", HERO_UPAH, "photo"));
        rows.push(tx(applicant_id, week_start + Duration::days(6), "expense", "Sewa", "Sewa dapur & tempat", HERO_SEWA, "photo"));
    }

    rows.sort_by_key(|t| (t.date, t.r#type != "income"));
    rows
}

// ---------------------------------------------------------------------------
// Pak Dedi — 6 full months, steady grocery store, complete documents, score ~85
// ---------------------------------------------------------------------------

const DEDI_REV_DELTAS: [i64; 7] = [-42_000, 18_000, -24_000, 36_000, -12_000, 28_000, -4_000];
const DEDI_EXP_DELTAS: [i64; 7] = [-14_000, 9_000, -6_000, 21_000, -18_000, 12_000, -4_000];
const DEDI_BASE_REVENUE: i64 = 1_030_000;
const DEDI_WORST_MONTH_REVENUE: i64 = 800_000;
const DEDI_BASE_EXPENSE: i64 = 620_000;

pub fn dedi_transactions(applicant_id: Uuid, today: NaiveDate) -> Vec<Transaction> {
    let mut rows = Vec::new();
    for (index, (year, month)) in last_full_months(today, 6).into_iter().enumerate() {
        let days = days_in_month(year, month);
        let worst = index == 2;
        let base = if worst { DEDI_WORST_MONTH_REVENUE } else { DEDI_BASE_REVENUE };
        for day in 1..=days {
            let date = date_of(year, month, day);
            let revenue = base + DEDI_REV_DELTAS[((day as usize) + (month as usize)) % 7];
            let expense = DEDI_BASE_EXPENSE + DEDI_EXP_DELTAS[((day as usize) * 3 + (month as usize)) % 7];
            rows.push(tx(applicant_id, date, "income", "Penjualan harian", "Penjualan toko (harian)", revenue, "photo"));
            rows.push(tx(applicant_id, date, "expense", "Pembelian stok", "Belanja stok sembako & minuman", expense, "chat"));
        }
        rows.push(tx(applicant_id, date_of(year, month, 5), "expense", "Utilitas", "Listrik & air", 450_000, "chat"));
        rows.push(tx(applicant_id, date_of(year, month, 25), "expense", "Tenaga kerja", "Gaji 1 pegawai toko", 1_500_000, "chat"));
    }
    rows.sort_by_key(|t| (t.date, t.r#type != "income"));
    rows
}

// ---------------------------------------------------------------------------
// Ibu Sari — 3 full months, online fashion seller with a spike + large deposit
// ---------------------------------------------------------------------------

const SARI_REV_DELTAS: [i64; 7] = [-28_000, -11_000, 5_000, 18_000, -15_000, 10_000, 21_000];
const SARI_EXP_DELTAS: [i64; 7] = [-8_000, 6_000, -12_000, 15_000, -4_000, 9_000, -6_000];
const SARI_BASE_REVENUE: i64 = 295_000;
const SARI_BASE_EXPENSE: i64 = 225_000;

pub fn sari_transactions(applicant_id: Uuid, today: NaiveDate) -> Vec<Transaction> {
    let mut rows = Vec::new();
    for (index, (year, month)) in last_full_months(today, 3).into_iter().enumerate() {
        let days = days_in_month(year, month);
        for day in 1..=days {
            let date = date_of(year, month, day);
            let revenue = SARI_BASE_REVENUE + SARI_REV_DELTAS[((day as usize) + (month as usize)) % 7];
            let expense = SARI_BASE_EXPENSE + SARI_EXP_DELTAS[((day as usize) * 2 + (month as usize)) % 7];
            rows.push(tx(applicant_id, date, "income", "Penjualan marketplace", "Penjualan fashion online", revenue, "marketplace"));
            rows.push(tx(applicant_id, date, "expense", "Pembelian stok", "Belanja stok koleksi", expense, "chat"));
        }
        rows.push(tx(applicant_id, date_of(year, month, 3), "expense", "Pemasaran", "Iklan marketplace", 350_000, "chat"));
        rows.push(tx(applicant_id, date_of(year, month, 10), "expense", "Utilitas", "Listrik & internet", 200_000, "chat"));

        if index == 1 {
            // Spike week: a large, unexplained cash deposit lands in one week.
            rows.push(tx(
                applicant_id,
                date_of(year, month, 15),
                "income",
                "Setoran tunai",
                "Setoran tunai tanpa keterangan",
                4_800_000,
                "bank_statement",
            ));
            rows.push(tx(
                applicant_id,
                date_of(year, month, 16),
                "expense",
                "Pembelian stok",
                "Tambah stok koleksi promo",
                3_600_000,
                "chat",
            ));
        }
    }
    rows.sort_by_key(|t| (t.date, t.r#type != "income"));
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::{build_readiness, compute};
    use crate::models::Applicant;

    fn anchor() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 12, 19).unwrap()
    }

    fn applicant(
        name: &str,
        business: &str,
        years: Option<f64>,
        daily_min: Option<i64>,
        daily_max: Option<i64>,
        requested: Option<i64>,
    ) -> Applicant {
        Applicant {
            id: Uuid::new_v4(),
            name: name.into(),
            phone: None,
            business_name: Some(business.into()),
            business_type: Some("Usaha demo".into()),
            years_running: years,
            location: Some("Jawa Barat".into()),
            daily_revenue_min: daily_min,
            daily_revenue_max: daily_max,
            requested_amount: requested,
            purpose: Some("Menambah kapasitas usaha".into()),
            created_at: Utc::now(),
        }
    }

    #[test]
    fn hero_fixture_lands_in_expected_ranges() {
        let applicant = applicant(
            HERO_NAME,
            HERO_BUSINESS,
            Some(2.5),
            Some(800_000),
            Some(1_200_000),
            Some(HERO_REQUESTED_AMOUNT),
        );
        let docs = documents(applicant.id, &["KTP", "NIB", "NPWP"]);
        let txs = hero_transactions(applicant.id, anchor());
        assert_eq!(txs.len(), 53, "28 daily incomes + 25 expense entries");
        let computed = compute(&applicant, &txs, &docs);

        // Avg monthly revenue ~Rp28jt, expenses ~Rp19jt, net ~Rp9jt.
        assert!(
            (27_500_000..=28_500_000).contains(&computed.summary.avg_monthly_revenue),
            "avg revenue = {}",
            computed.summary.avg_monthly_revenue
        );
        assert!(
            (18_500_000..=19_500_000).contains(&computed.summary.avg_monthly_expenses),
            "avg expenses = {}",
            computed.summary.avg_monthly_expenses
        );
        assert!(
            (8_500_000..=9_400_000).contains(&computed.summary.avg_monthly_net_profit),
            "avg net = {}",
            computed.summary.avg_monthly_net_profit
        );
        // Installment capacity Rp2,7–3,0jt and score in 68–78 (lands at 70).
        assert!(
            (2_700_000..=3_000_000).contains(&computed.plan.installment_capacity),
            "capacity = {}",
            computed.plan.installment_capacity
        );
        assert!(
            (68..=78).contains(&computed.score.score),
            "hero score = {} ({:?})",
            computed.score.score,
            computed.score.factors.iter().map(|f| (f.name.clone(), f.points)).collect::<Vec<_>>()
        );
        assert_eq!(computed.score.category, "Layak dengan catatan");
        assert_eq!(computed.score.factors.len(), 6);
        for factor in &computed.score.factors {
            assert!(!factor.reason.trim().is_empty(), "factor {} needs a reason", factor.name);
            assert!(factor.points >= 0.0 && factor.points <= factor.max_points);
        }
        let total: f64 = computed.score.factors.iter().map(|f| f.points).sum();
        assert!((total - computed.score.score as f64).abs() <= 1.0, "factor sum {total} vs score {}", computed.score.score);

        // No anomalies in the hero fixture.
        assert!(computed.flags.is_empty(), "unexpected hero flags: {:?}", computed.flags);

        // Loan sizing: 12 months default, Rp25jt recommended limit.
        assert_eq!(computed.plan.recommended_tenor_months, 12);
        assert_eq!(computed.plan.recommended_limit, 25_000_000);
        assert_eq!(computed.recommendation.risk_level, "sedang");

        // UMKM readiness reuses the same score.
        let card = build_readiness(&applicant, &computed);
        assert_eq!(card.score, computed.score.score);
        assert_eq!(card.category, "Cukup siap");
        assert_eq!(card.documents.len(), 4);
        assert!(card.steps.iter().any(|s| s.to_lowercase().contains("rekening")), "steps: {:?}", card.steps);
        assert!(card.steps.iter().any(|s| s.contains("25.000.000")), "steps: {:?}", card.steps);
    }

    #[test]
    fn hero_fixture_is_deterministic_for_any_anchor_date() {
        let applicant = applicant(HERO_NAME, HERO_BUSINESS, Some(2.5), Some(800_000), Some(1_200_000), Some(30_000_000));
        let docs = documents(applicant.id, &["KTP", "NIB", "NPWP"]);
        let mut results = Vec::new();
        for day in [1, 15, 28, 31] {
            let date = NaiveDate::from_ymd_opt(2026, 1, day).unwrap();
            let computed = compute(&applicant, &hero_transactions(applicant.id, date), &docs);
            results.push((computed.summary.avg_monthly_revenue, computed.score.score, computed.plan.installment_capacity));
        }
        assert!(results.windows(2).all(|pair| pair[0] == pair[1]), "results differ across anchors: {results:?}");
    }

    #[test]
    fn dedi_fixture_is_strong_and_clean() {
        let applicant = applicant(DEDI_NAME, DEDI_BUSINESS, Some(5.0), Some(900_000), Some(1_200_000), Some(30_000_000));
        let docs = documents(applicant.id, &["KTP", "NIB", "NPWP", "REKENING_USAHA"]);
        let txs = dedi_transactions(applicant.id, anchor());
        let computed = compute(&applicant, &txs, &docs);

        assert!(
            (82..=88).contains(&computed.score.score),
            "dedi score = {} ({:?}) category={}",
            computed.score.score,
            computed.score.factors.iter().map(|f| (f.name.clone(), f.points)).collect::<Vec<_>>(),
            computed.score.category
        );
        assert_eq!(computed.score.category, "Layak");
        assert!(computed.flags.is_empty(), "unexpected dedi flags: {:?}", computed.flags);
        assert_eq!(computed.plan.recommended_limit, 25_000_000);
        assert_eq!(computed.recommendation.risk_level, "rendah");
        assert!(computed.summary.months.len() == 6, "expected 6 monthly buckets, got {}", computed.summary.months.len());
        assert!((0.15..=0.30).contains(&computed.seasonality.drop), "drop = {}", computed.seasonality.drop);
    }

    #[test]
    fn sari_fixture_is_not_eligible_with_high_flags() {
        let applicant = applicant(SARI_NAME, SARI_BUSINESS, Some(0.7), Some(250_000), Some(600_000), Some(12_000_000));
        let docs = documents(applicant.id, &["KTP", "NIB"]);
        let txs = sari_transactions(applicant.id, anchor());
        let computed = compute(&applicant, &txs, &docs);

        assert!(
            (45..=49).contains(&computed.score.score),
            "sari score = {} ({:?}) category={}",
            computed.score.score,
            computed.score.factors.iter().map(|f| (f.name.clone(), f.points)).collect::<Vec<_>>(),
            computed.score.category
        );
        assert_eq!(computed.score.category, "Belum layak");
        assert_eq!(computed.recommendation.risk_level, "tinggi");

        let high_titles: Vec<&str> = computed.flags.iter().filter(|f| f.severity == "high").map(|f| f.title.as_str()).collect();
        assert!(high_titles.contains(&"Lonjakan pendapatan mingguan"), "flags: {:?}", computed.flags);
        assert!(high_titles.contains(&"Setoran bank besar perlu dijelaskan"), "flags: {:?}", computed.flags);
        assert!(computed.flags.iter().all(|f| !f.detail.trim().is_empty() && !f.title.trim().is_empty()));
    }

    #[test]
    fn empty_transactions_never_panic() {
        let applicant = applicant(HERO_NAME, HERO_BUSINESS, None, None, None, None);
        let docs = documents(applicant.id, &[]);
        let computed = compute(&applicant, &[], &docs);
        assert_eq!(computed.summary.avg_monthly_revenue, 0);
        assert_eq!(computed.flags.len(), 0);
        assert!(computed.score.score < 50);
    }
}
