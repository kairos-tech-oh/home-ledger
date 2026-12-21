//! What a review sends: the ledger's figures, with names that could identify anyone replaced.
//! Budget, bucket and goal names stay, since they are categories the advice needs.

use super::metrics::Metrics;
use ledger_domain::{Ledger, Money};
use ledger_math::calendar::Day;
use ledger_math::spending::{self, Status};
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};
use std::collections::HashMap;

fn whole(value: Money) -> Value {
    json!(value.inner().round_dp(0).to_i64().unwrap_or(0))
}

fn opt(value: Option<Money>) -> Value {
    value.map_or(Value::Null, whole)
}

fn rate(value: Money) -> Value {
    json!(value.inner().round_dp(2).to_f64().unwrap_or(0.0))
}

fn letter(n: usize) -> String {
    let mut n = n;
    let mut out = String::new();
    loop {
        out.insert(0, (b'A' + (n % 26) as u8) as char);
        if n < 26 {
            return out;
        }
        n = n / 26 - 1;
    }
}

/// "Checking 1", "Checking 2": numbered within each type, in the ledger's order.
fn account_labels(doc: &Ledger) -> HashMap<&str, String> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    doc.accounts
        .iter()
        .map(|a| {
            let n = seen.entry(a.kind.as_str()).or_default();
            *n += 1;
            let kind = a.kind.replace('-', " ");
            let mut kind_cap = kind.clone();
            if let Some(first) = kind_cap.get_mut(..1) {
                first.make_ascii_uppercase();
            }
            (a.id.as_str(), format!("{kind_cap} {n}"))
        })
        .collect()
}

pub fn snapshot(doc: &Ledger, figures: &Metrics, today: Day, offset: i64) -> Value {
    let labels = account_labels(doc);
    let label = |id: &str| labels.get(id).cloned().unwrap_or_default();
    let bucket = |id: &str| doc.bucket(id).map(|b| b.name.clone()).unwrap_or_default();

    let mut earners: HashMap<&str, String> = HashMap::new();
    for s in &doc.income {
        let next = letter(earners.len());
        earners.entry(s.owner.as_str()).or_insert(next);
    }

    let accounts: Vec<Value> = doc
        .accounts
        .iter()
        .map(|a| {
            let debts: Vec<Value> = a
                .debts
                .iter()
                .map(|d| json!({ "kind": d.kind, "balance": whole(d.balance), "apr": rate(d.rate), "payment": whole(d.payment) }))
                .collect();
            json!({
                "label": label(&a.id),
                "type": a.kind,
                "balance": opt(a.total),
                "availableCredit": opt(a.available_credit),
                "debts": debts,
                "securedBy": (!a.loan_account_id.is_empty()).then(|| label(&a.loan_account_id)),
            })
        })
        .collect();

    let income: Vec<Value> = doc
        .income
        .iter()
        .enumerate()
        .map(|(i, s)| {
            json!({
                "label": format!("Income {}", i + 1),
                "earner": format!("Earner {}", earners.get(s.owner.as_str()).cloned().unwrap_or_default()),
                "monthly": whole(s.monthly_total),
                "frequency": s.frequency,
            })
        })
        .collect();

    let budget: Vec<Value> = doc
        .budget
        .iter()
        .map(|b| {
            let bills = ledger_math::planned_monthly(b);
            json!({
                "name": b.name,
                "type": b.kind,
                "monthly": whole(b.monthly_amount),
                "percentOfIncome": b.percent.map(rate),
                "intoBucket": bucket(&b.bucket_id),
                "scheduledBillsMonthly": whole(bills),
                "scheduledBills": b.expenses.len(),
            })
        })
        .collect();

    let buckets: Vec<Value> = doc
        .buckets
        .iter()
        .map(|b| json!({ "name": b.name, "balance": whole(b.current_total), "target": opt(b.target_amount), "locked": b.locked }))
        .collect();

    let goals: Vec<Value> = doc
        .goals
        .iter()
        .map(|g| {
            json!({
                "name": g.name,
                "target": opt(g.target_amount),
                "saved": whole(ledger_math::goal_saved(doc, g)),
                "bucket": bucket(&g.bucket_id),
            })
        })
        .collect();

    let holdings: Vec<Value> = doc
        .investments
        .iter()
        .enumerate()
        .map(|(i, h)| {
            let ticker = if h.ticker.trim().is_empty() {
                format!("Holding {}", i + 1)
            } else {
                h.ticker.trim().to_uppercase()
            };
            json!({
                "ticker": ticker,
                "type": h.kind,
                "assetClass": h.asset_class,
                "sector": h.sector,
                "value": whole(ledger_math::holding_worth(h)),
                "costBasis": opt(h.cost_basis),
                "account": label(&h.account_id),
            })
        })
        .collect();

    let window = spending::range("6m", "", "", today);
    let report = spending::analyse(doc, window, Status::parse("all"), offset);
    let group = |g: &spending::Group| json!({ "name": g.name, "amount": whole(g.amount), "charges": g.count });
    let months: Vec<Value> = report
        .months
        .iter()
        .filter(|g| g.key != "undated")
        .map(|g| json!({ "month": g.key, "amount": whole(g.amount), "charges": g.count }))
        .collect();

    json!({
        "asOf": today.iso(),
        "figures": figures.to_json(),
        "accounts": accounts,
        "income": income,
        "budget": budget,
        "buckets": buckets,
        "goals": goals,
        "holdings": holdings,
        "spendingLast6Months": {
            "total": whole(report.total),
            "charges": report.count,
            "everyday": whole(report.everyday),
            "fromBuckets": whole(report.from_buckets),
            "byMonth": months,
            "byBucket": report.bucket_spending.iter().map(group).collect::<Vec<_>>(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_review::metrics::metrics;

    #[test]
    fn names_that_could_identify_anyone_are_not_sent() {
        let doc: Ledger = serde_json::from_value(json!({
            "accounts": [
                { "id": "a", "name": "Chris joint at First Bank", "institution": "First Bank",
                  "type": "checking", "total": 100, "notes": "PIN in drawer" },
                { "id": "b", "name": "Emergency stash", "type": "checking", "total": 5 }
            ],
            "income": [
                { "id": "i", "name": "Chris Acme salary", "owner": "Chris", "monthlyTotal": 10 },
                { "id": "j", "name": "Sam side work", "owner": "Sam", "monthlyTotal": 5 }
            ],
            "budget": [{ "id": "x", "name": "Groceries", "type": "Living", "monthlyAmount": 4,
                "expenses": [{ "id": "e", "name": "Netflix", "amount": 15, "interval": "monthly" }] }]
        }))
        .unwrap();
        let today = Day::parse("2026-12-21").unwrap();
        let sent = snapshot(&doc, &metrics(&doc, None, 2026, 11, today, 0), today, 0);
        let text = sent.to_string();
        for private in [
            "Chris",
            "Sam",
            "First Bank",
            "PIN",
            "Acme",
            "Netflix",
            "stash",
        ] {
            assert!(!text.contains(private), "{private} was sent");
        }
        assert_eq!(sent["accounts"][1]["label"], "Checking 2");
        assert_eq!(sent["income"][1]["earner"], "Earner B");
        assert_eq!(sent["budget"][0]["name"], "Groceries");
        assert_eq!(letter(27), "AB");
    }
}
