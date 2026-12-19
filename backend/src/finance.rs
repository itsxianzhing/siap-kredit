//! Deterministic finance math. The LLM never does arithmetic: every number the
//! product shows comes from the functions in this module.

use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::models::{Applicant, Transaction};

pub const DAYS_PER_MONTH: i64 = 30;
pub const ANNUAL_RATE: f64 = 0.18;
/// Share of net profit that can safely go to a monthly installment.
pub const INSTALLMENT_SHARE: f64 = 0.33;
/// Limit is set to 85% of what the installment capacity could carry.
pub const LIMIT_BUFFER: f64 = 0.85;
pub const LIMIT_ROUNDING: i64 = 5_000_000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MonthCashflow {
    /// `YYYY-MM` (or the anchor month for an extrapolated 30-day projection).
    pub month: String,
    pub label: String,
    pub revenue: i64,
    pub expenses: i64,
    pub net_profit: i64,
    pub extrapolated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CashflowSummary {
    pub months: Vec<MonthCashflow>,
    pub avg_monthly_revenue: i64,
    pub avg_monthly_expenses: i64,
    pub avg_monthly_net_profit: i64,
    pub span_days: i64,
    pub weeks_of_data: f64,
    pub transaction_count: usize,
    pub extrapolated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Seasonality {
    /// 0.0 = flat, 0.3 = 30% gap between peak and trough.
    pub drop: f64,
    pub basis: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoanPlan {
    pub requested_amount: i64,
    pub installment_capacity: i64,
    /// Installment for the requested amount at the default 12-month tenor.
    pub requested_installment: i64,
    /// requested_installment / installment_capacity (0 when nothing is requested).
    pub installment_ratio: f64,
    pub recommended_tenor_months: i64,
    pub max_loan: i64,
    pub recommended_limit: i64,
}

// ---------------------------------------------------------------------------
// Cash flow
// ---------------------------------------------------------------------------

/// Groups transactions into calendar months. When the data covers less than a
/// month, it is extrapolated to a 30-day month using average daily values.
pub fn cashflow_summary(transactions: &[Transaction]) -> CashflowSummary {
    if transactions.is_empty() {
        return CashflowSummary::default();
    }

    let min_date = transactions.iter().map(|t| t.date).min().unwrap();
    let max_date = transactions.iter().map(|t| t.date).max().unwrap();
    let span_days = (max_date - min_date).num_days() + 1;
    let weeks_of_data = (span_days as f64 / 7.0 * 100.0).round() / 100.0;

    if span_days < DAYS_PER_MONTH {
        let (income, expense) = totals(transactions);
        let revenue = scale_to_month(income, span_days);
        let expenses = scale_to_month(expense, span_days);
        let label = format!(
            "Proyeksi 30 hari ({}–{})",
            format_date_id(min_date),
            format_date_id(max_date)
        );
        let month = MonthCashflow {
            month: format!("{:04}-{:02}", max_date.year(), max_date.month()),
            label,
            revenue,
            expenses,
            net_profit: revenue - expenses,
            extrapolated: true,
        };
        return CashflowSummary {
            months: vec![month],
            avg_monthly_revenue: revenue,
            avg_monthly_expenses: expenses,
            avg_monthly_net_profit: revenue - expenses,
            span_days,
            weeks_of_data,
            transaction_count: transactions.len(),
            extrapolated: true,
        };
    }

    let mut buckets: BTreeMap<(i32, u32), (i64, i64)> = BTreeMap::new();
    for tx in transactions {
        let entry = buckets
            .entry((tx.date.year(), tx.date.month()))
            .or_insert((0, 0));
        if tx.r#type == "income" {
            entry.0 += tx.amount;
        } else {
            entry.1 += tx.amount;
        }
    }

    let months: Vec<MonthCashflow> = buckets
        .into_iter()
        .map(|((year, month), (revenue, expenses))| MonthCashflow {
            month: format!("{year:04}-{month:02}"),
            label: format!("{} {year}", month_short_id(month)),
            revenue,
            expenses,
            net_profit: revenue - expenses,
            extrapolated: false,
        })
        .collect();

    let count = months.len().max(1) as i64;
    let total_revenue: i64 = months.iter().map(|m| m.revenue).sum();
    let total_expenses: i64 = months.iter().map(|m| m.expenses).sum();

    CashflowSummary {
        avg_monthly_revenue: total_revenue / count,
        avg_monthly_expenses: total_expenses / count,
        avg_monthly_net_profit: (total_revenue - total_expenses) / count,
        months,
        span_days,
        weeks_of_data,
        transaction_count: transactions.len(),
        extrapolated: false,
    }
}

fn totals(transactions: &[Transaction]) -> (i64, i64) {
    let mut income = 0i64;
    let mut expense = 0i64;
    for tx in transactions {
        if tx.r#type == "income" {
            income += tx.amount;
        } else {
            expense += tx.amount;
        }
    }
    (income, expense)
}

fn scale_to_month(amount: i64, span_days: i64) -> i64 {
    ((amount as f64 / span_days as f64) * DAYS_PER_MONTH as f64).round() as i64
}

/// `(avg of best 3 months - avg of worst month) / avg of best 3 months`.
/// With only 1–2 months of data, falls back to the profile's daily revenue spread.
pub fn seasonality_drop(summary: &CashflowSummary, applicant: &Applicant) -> Seasonality {
    let actual_months: Vec<f64> = summary
        .months
        .iter()
        .filter(|m| !m.extrapolated && m.revenue > 0)
        .map(|m| m.revenue as f64)
        .collect();

    if actual_months.len() >= 3 {
        let mut sorted = actual_months.clone();
        sorted.sort_by(|a, b| b.partial_cmp(a).unwrap_or(std::cmp::Ordering::Equal));
        let best3 = (sorted[0] + sorted[1] + sorted[2]) / 3.0;
        let worst = sorted[sorted.len() - 1];
        let drop = if best3 > 0.0 { ((best3 - worst) / best3).max(0.0) } else { 0.0 };
        return Seasonality {
            drop: round3(drop),
            basis: "selisih rata-rata 3 bulan terbaik dengan bulan terlemah".into(),
        };
    }

    let spread = match (applicant.daily_revenue_min, applicant.daily_revenue_max) {
        (Some(min), Some(max)) if max > 0 && max >= min => (max - min) as f64 / max as f64,
        _ => 0.0,
    };
    Seasonality {
        drop: round3(spread),
        basis: "rentang omzet harian terendah–tertinggi".into(),
    }
}

// ---------------------------------------------------------------------------
// Installments & loan sizing
// ---------------------------------------------------------------------------

/// Monthly annuity payment for `principal` over `months` at `annual_rate`.
pub fn installment(principal: i64, months: i64, annual_rate: f64) -> i64 {
    if principal <= 0 || months <= 0 {
        return 0;
    }
    let r = annual_rate / 12.0;
    let payment = if r.abs() < f64::EPSILON {
        principal as f64 / months as f64
    } else {
        principal as f64 * r / (1.0 - (1.0 + r).powi(-(months as i32)))
    };
    payment.round() as i64
}

/// 33% of average monthly net profit, floored to the nearest Rp100.000.
pub fn installment_capacity(avg_net_profit: i64) -> i64 {
    if avg_net_profit <= 0 {
        return 0;
    }
    floor_to((avg_net_profit as f64 * INSTALLMENT_SHARE).round() as i64, 100_000)
}

/// The principal a bank can lend for a given monthly installment:
/// `installment * (1 - (1 + r)^-n) / r`, with `r = annual_rate / 12`.
pub fn max_loan_from_installment(installment: i64, tenor_months: i64, annual_rate: f64) -> i64 {
    if installment <= 0 || tenor_months <= 0 {
        return 0;
    }
    let r = annual_rate / 12.0;
    let factor = if r.abs() < f64::EPSILON {
        tenor_months as f64
    } else {
        (1.0 - (1.0 + r).powi(-(tenor_months as i32))) / r
    };
    (installment as f64 * factor).round() as i64
}

/// 12 months by default, 18 for requests above Rp40jt, 6 when capacity is tight
/// (the requested installment at 12 months already exceeds capacity).
pub fn recommended_tenor(requested_amount: i64, requested_installment: i64, capacity: i64) -> i64 {
    if requested_amount > 40_000_000 {
        18
    } else if requested_installment > capacity {
        6
    } else {
        12
    }
}

pub fn loan_plan(requested_amount: i64, capacity: i64) -> LoanPlan {
    let requested_installment = installment(requested_amount, 12, ANNUAL_RATE);
    let installment_ratio = if requested_amount <= 0 {
        0.0
    } else if capacity > 0 {
        requested_installment as f64 / capacity as f64
    } else {
        9.99
    };
    let tenor = recommended_tenor(requested_amount, requested_installment, capacity);
    let max_loan = max_loan_from_installment(capacity, tenor, ANNUAL_RATE);
    let recommended_limit =
        floor_to((max_loan as f64 * LIMIT_BUFFER).round() as i64, LIMIT_ROUNDING);
    LoanPlan {
        requested_amount,
        installment_capacity: capacity.max(0),
        requested_installment,
        installment_ratio: round3(installment_ratio),
        recommended_tenor_months: tenor,
        max_loan,
        recommended_limit,
    }
}

// ---------------------------------------------------------------------------
// Small numeric / formatting helpers
// ---------------------------------------------------------------------------

pub fn floor_to(value: i64, step: i64) -> i64 {
    if step <= 0 {
        return value;
    }
    let v = value as f64;
    let s = step as f64;
    ((v / s).floor() * s) as i64
}

fn round3(value: f64) -> f64 {
    (value * 1000.0).round() / 1000.0
}

/// "Rp 28.000.000" (locale-style dot thousands separator).
pub fn format_rupiah(amount: i64) -> String {
    format_rupiah_plain(amount)
}

/// Alias that keeps call sites readable when building Indonesian sentences.
pub fn format_rupiah_plain(amount: i64) -> String {
    let sign = if amount < 0 { "-" } else { "" };
    let digits = amount.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            grouped.push('.');
        }
        grouped.push(ch);
    }
    format!("{sign}Rp {grouped}")
}

/// Indonesian decimal formatting: 31.907 -> "31,9".
pub fn format_decimal(value: f64, decimals: usize) -> String {
    format!("{:.*}", decimals, value).replace('.', ",")
}

/// 0.31907 -> "31,9%".
pub fn format_percent(fraction: f64) -> String {
    format!("{}%", format_decimal(fraction * 100.0, 1))
}

/// 0.31907 -> "32%" (rounded, for compact sentences).
pub fn format_percent_round(fraction: f64) -> String {
    format!("{}%", (fraction * 100.0).round() as i64)
}

/// "2026-12-19" -> "19 Des 2026".
pub fn format_date_id(date: NaiveDate) -> String {
    format!("{} {} {}", date.day(), month_short_id(date.month()), date.year())
}

pub fn month_short_id(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "Mei",
        6 => "Jun",
        7 => "Jul",
        8 => "Agu",
        9 => "Sep",
        10 => "Okt",
        11 => "Nov",
        12 => "Des",
        _ => "-",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rupiah_with_dot_separators() {
        assert_eq!(format_rupiah(28_000_000), "Rp 28.000.000");
        assert_eq!(format_rupiah(2_750_400), "Rp 2.750.400");
        assert_eq!(format_rupiah(0), "Rp 0");
        assert_eq!(format_rupiah(-1_500), "-Rp 1.500");
    }

    #[test]
    fn installment_uses_annuity_formula() {
        // Rp30jt, 12 months, 18% p.a. -> Rp2.750.400
        assert_eq!(installment(30_000_000, 12, 0.18), 2_750_400);
        assert_eq!(installment(0, 12, 0.18), 0);
    }

    #[test]
    fn installment_capacity_is_33_percent_floored_to_100k() {
        assert_eq!(installment_capacity(8_929_286), 2_900_000);
        assert_eq!(installment_capacity(9_000_000), 2_900_000);
        assert_eq!(installment_capacity(0), 0);
        assert_eq!(installment_capacity(-5_000_000), 0);
    }

    #[test]
    fn max_loan_is_annuity_factor_times_installment() {
        // 2.9jt capacity, 12 months, 18% -> about Rp31,63jt
        let max_loan = max_loan_from_installment(2_900_000, 12, 0.18);
        assert!((31_500_000..=31_800_000).contains(&max_loan), "max_loan={max_loan}");
        assert_eq!(max_loan_from_installment(0, 12, 0.18), 0);
    }

    #[test]
    fn recommended_limit_floors_to_5_million() {
        let plan = loan_plan(30_000_000, 2_900_000);
        assert_eq!(plan.recommended_tenor_months, 12);
        assert_eq!(plan.recommended_limit, 25_000_000);
        assert!(
            (31_500_000..=31_800_000).contains(&plan.max_loan),
            "max_loan={}",
            plan.max_loan
        );
    }

    #[test]
    fn tenor_rules() {
        // > 40jt -> 18 months
        let big = loan_plan(50_000_000, 10_000_000);
        assert_eq!(big.recommended_tenor_months, 18);
        // requested installment exceeds capacity -> 6 months
        let tight = loan_plan(30_000_000, 2_000_000);
        assert_eq!(tight.recommended_tenor_months, 6);
        assert!(tight.requested_installment > tight.installment_capacity);
    }

    #[test]
    fn floor_to_works_for_negatives_and_zero_step() {
        assert_eq!(floor_to(25_123_456, 5_000_000), 25_000_000);
        assert_eq!(floor_to(4_999_999, 5_000_000), 0);
        assert_eq!(floor_to(123, 0), 123);
    }
}
