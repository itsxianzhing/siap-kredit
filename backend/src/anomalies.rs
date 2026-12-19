//! Rule-based anomaly flags. Each flag is explainable in one sentence so the
//! analyst can decide what to verify in the field.

use std::collections::BTreeMap;

use chrono::{Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::finance::{format_date_id, format_decimal, format_percent_round, format_rupiah, CashflowSummary};
use crate::models::Transaction;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Flag {
    /// "high" | "medium" | "low"
    pub severity: String,
    pub title: String,
    pub detail: String,
}

pub fn detect(transactions: &[Transaction], summary: &CashflowSummary) -> Vec<Flag> {
    let mut flags = Vec::new();
    if transactions.is_empty() {
        return flags;
    }

    let incomes: Vec<&Transaction> = transactions.iter().filter(|t| t.r#type == "income").collect();
    let total_income: i64 = incomes.iter().map(|t| t.amount).sum();
    let total_expense: i64 = transactions
        .iter()
        .filter(|t| t.r#type == "expense")
        .map(|t| t.amount)
        .sum();

    // 1. Revenue spike: any week > 2x the median weekly revenue.
    if !incomes.is_empty() {
        let min_date = transactions.iter().map(|t| t.date).min().unwrap();
        let mut weeks: BTreeMap<i64, (i64, NaiveDate)> = BTreeMap::new();
        for tx in &incomes {
            let week = (tx.date - min_date).num_days() / 7;
            let entry = weeks.entry(week).or_insert((0, tx.date));
            entry.0 += tx.amount;
            if tx.date < entry.1 {
                entry.1 = tx.date;
            }
        }
        if weeks.len() >= 3 {
            let mut sorted: Vec<f64> = weeks.values().map(|(amount, _)| *amount as f64).collect();
            sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            let mid = sorted.len() / 2;
            let median = if sorted.len() % 2 == 0 {
                (sorted[mid - 1] + sorted[mid]) / 2.0
            } else {
                sorted[mid]
            };
            if median > 0.0 {
                for (week, (amount, first_date)) in &weeks {
                    let amount = *amount as f64;
                    if amount > 2.0 * median {
                        let ratio = amount / median;
                        let start = min_date + Duration::days(week * 7);
                        let end = start + Duration::days(6);
                        let severity = if ratio >= 3.0 { "high" } else { "medium" };
                        flags.push(Flag {
                            severity: severity.into(),
                            title: "Lonjakan pendapatan mingguan".into(),
                            detail: format!(
                                "Pendapatan {}–{} mencapai {} ({}x median mingguan {}). Pastikan sumbernya dan minta bukti transaksi.",
                                format_date_id(start),
                                format_date_id(end),
                                format_rupiah(amount as i64),
                                format_decimal(ratio, 1),
                                format_rupiah(median as i64)
                            ),
                        });
                        let _ = first_date;
                    }
                }
            }
        }
    }

    // 2. Cost ratio too low (<30%) or too high (>85%) of revenue.
    if total_income > 0 {
        let ratio = total_expense as f64 / total_income as f64;
        if ratio < 0.30 {
            flags.push(Flag {
                severity: "medium".into(),
                title: "Rasio biaya terlalu rendah".into(),
                detail: format!(
                    "Total biaya hanya {} dari omzet. Pastikan semua pengeluaran usaha tercatat dan tanyakan kemungkinan biaya yang belum dilaporkan.",
                    format_percent_round(ratio)
                ),
            });
        } else if ratio > 0.85 {
            flags.push(Flag {
                severity: "high".into(),
                title: "Rasio biaya terlalu tinggi".into(),
                detail: format!(
                    "Total biaya mencapai {} dari omzet, sehingga margin sangat tipis untuk membayar angsuran.",
                    format_percent_round(ratio)
                ),
            });
        }
    }

    // 3. Round-number pattern: >60% of income entries are exact multiples of Rp100.000.
    if !incomes.is_empty() {
        let round_count = incomes.iter().filter(|t| t.amount % 100_000 == 0).count();
        let share = round_count as f64 / incomes.len() as f64;
        if share > 0.60 {
            flags.push(Flag {
                severity: "medium".into(),
                title: "Pola angka bulat pada pemasukan".into(),
                detail: format!(
                    "{} dari {} transaksi pemasukan ({}) bernominal bulat kelipatan Rp100.000. Minta bukti transaksi pendukung (struk, mutasi, atau screenshot pesanan).",
                    round_count,
                    incomes.len(),
                    format_percent_round(share)
                ),
            });
        }
    }

    // 4. Large unexplained cash deposit recorded from a bank statement.
    if !incomes.is_empty() {
        let mut amounts: Vec<i64> = incomes.iter().map(|t| t.amount).collect();
        amounts.sort_unstable();
        let median_income = amounts[amounts.len() / 2] as f64;
        for tx in &incomes {
            let is_bank = tx.source == "bank_statement";
            let is_large = tx.amount >= 2_000_000 && tx.amount as f64 >= 3.0 * median_income;
            if is_bank && is_large {
                flags.push(Flag {
                    severity: "high".into(),
                    title: "Setoran bank besar perlu dijelaskan".into(),
                    detail: format!(
                        "{} sebesar {} pada {} tercatat di rekening koran, jauh di atas pemasukan biasa ({}). Minta penjelasan sumber dana.",
                        if tx.description.is_empty() { "Setoran" } else { tx.description.as_str() },
                        format_rupiah(tx.amount),
                        format_date_id(tx.date),
                        format_rupiah(median_income as i64)
                    ),
                });
            }
        }
    }

    // 5. Fewer than 14 days of data -> low confidence.
    if summary.span_days > 0 && summary.span_days < 14 {
        flags.push(Flag {
            severity: "low".into(),
            title: "Data transaksi masih minim".into(),
            detail: format!(
                "Data yang tersedia baru {} hari (kurang dari 14 hari), sehingga keyakinan penilaian masih rendah.",
                summary.span_days
            ),
        });
    }

    flags
}
