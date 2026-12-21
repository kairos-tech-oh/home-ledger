//! The hard figures a review is scored against, worked out here so the AI judges rather than counts.

use ledger_domain::reviews::Figure;
use ledger_domain::{Ledger, Money};
use ledger_math::calendar::Day;
use ledger_math::spending::{self, Status};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde_json::{Value, json};
use std::collections::HashSet;

/// An APR at or above this counts as high-interest debt.
const HIGH_RATE: i64 = 8;
/// The retirement rate the app plans on, from the four it projects.
const PLAN_RATE: u32 = 6;
/// Annual spending times this is the nest egg a 4% withdrawal supports.
const NEST_EGG_YEARS: i64 = 25;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Metrics {
    pub income: Money,
    pub budgeted: Money,
    pub unbudgeted: Money,
    pub saving: Money,
    pub savings_rate: Option<f64>,
    pub liquid: Money,
    pub essentials: Money,
    pub emergency_months: Option<f64>,
    pub assets: Money,
    pub debts: Money,
    pub net_worth: Money,
    pub debt_payments: Money,
    pub debt_to_income: Option<f64>,
    pub high_interest_debt: Money,
    pub credit_use: Option<f64>,
    pub invested: Money,
    pub largest_holding_share: Option<f64>,
    pub retirement_balance: Money,
    pub retirement_monthly: Money,
    pub retirement_year: Option<i32>,
    pub retirement_projected: Option<Money>,
    pub retirement_need: Money,
    pub retirement_on_track: Option<f64>,
    pub goals: usize,
    pub goals_funded: Option<f64>,
    pub spent_monthly: Option<Money>,
}

fn ratio(top: Money, bottom: Money) -> Option<f64> {
    (bottom.inner() > Decimal::ZERO)
        .then(|| (top.inner() / bottom.inner()).to_f64())
        .flatten()
}

fn is_saving_type(kind: &str) -> bool {
    let kind = kind.to_lowercase();
    kind.contains("saving") || kind.contains("invest")
}

/// `today` and `offset` come from the window, so the spending window ends on the person's day.
pub fn metrics(
    doc: &Ledger,
    target_year: Option<i32>,
    this_year: i32,
    months_elapsed: u32,
    today: Day,
    offset: i64,
) -> Metrics {
    let income = ledger_math::monthly_income(doc);
    let budgeted = ledger_math::monthly_budget(doc);
    let sheet = ledger_math::net_worth(doc);

    // Budget lines aimed at a retirement account count once, typed contributions on top.
    let mut saving_lines: HashSet<&str> = doc
        .budget
        .iter()
        .filter(|b| is_saving_type(&b.kind))
        .map(|b| b.id.as_str())
        .collect();
    let mut typed = Money::ZERO;
    for account in doc.accounts.iter().filter(|a| a.is_retirement()) {
        typed += ledger_math::retirement_standing(doc, &account.id).monthly;
        for b in &doc.budget {
            let feeds = b.account_id == account.id
                || doc
                    .bucket(&b.bucket_id)
                    .is_some_and(|k| k.linked_account_id == account.id);
            if feeds {
                saving_lines.insert(b.id.as_str());
            }
        }
    }
    let saving = typed
        + doc
            .budget
            .iter()
            .filter(|b| saving_lines.contains(b.id.as_str()))
            .map(|b| b.monthly_amount)
            .sum::<Money>();

    let liquid: Money = doc
        .accounts
        .iter()
        .filter(|a| matches!(a.kind.as_str(), "checking" | "savings"))
        .map(|a| a.total.unwrap_or(Money::ZERO))
        .sum();
    let living: Money = doc
        .budget
        .iter()
        .filter(|b| b.kind.eq_ignore_ascii_case("living"))
        .map(|b| b.monthly_amount)
        .sum();
    let essentials = if living.is_zero() { budgeted } else { living };

    let debt_lines = doc.accounts.iter().flat_map(|a| a.debts.iter());
    let debt_payments: Money = debt_lines.clone().map(|d| d.payment).sum();
    let high_interest_debt: Money = debt_lines
        .filter(|d| d.rate.inner() >= Decimal::from(HIGH_RATE))
        .map(|d| d.balance.abs())
        .sum();

    let (mut owed, mut limit) = (Money::ZERO, Money::ZERO);
    for card in doc.accounts.iter().filter(|a| a.takes_credit_limit()) {
        let used = ledger_math::gross_owed(card);
        owed += used;
        limit += used + card.available_credit.unwrap_or(Money::ZERO).floor_at_zero();
    }

    let holdings = ledger_math::holdings_total(&doc.investments);
    let largest = doc
        .investments
        .iter()
        .map(ledger_math::holding_worth)
        .max()
        .unwrap_or(Money::ZERO);

    let rollup = ledger_math::retirement_rollup(doc);
    let retirement_need = Money::new(budgeted.inner() * Decimal::from(12 * NEST_EGG_YEARS));
    let retirement_projected = target_year.map(|year| {
        let years = ledger_math::years_until(year, this_year, months_elapsed);
        ledger_math::retirement_projection(doc, years, &[Decimal::from(PLAN_RATE)])
            .lines
            .first()
            .map(|l| l.value)
            .unwrap_or(rollup.total)
    });

    let targets: Vec<f64> = doc
        .goals
        .iter()
        .filter_map(|g| ledger_math::goal_progress(doc, g).map(|p| p / 100.0))
        .collect();

    let window = spending::range("3m", "", "", today);
    let report = spending::analyse(doc, window, Status::parse("all"), offset);
    let spent_monthly =
        (report.count > 0).then(|| Money::new(report.total.inner() / Decimal::from(3)));

    Metrics {
        income,
        budgeted,
        unbudgeted: income - budgeted,
        saving,
        savings_rate: ratio(saving, income),
        liquid,
        essentials,
        emergency_months: ratio(liquid, essentials),
        assets: sheet.assets,
        debts: sheet.debts,
        net_worth: sheet.net,
        debt_payments,
        debt_to_income: ratio(debt_payments, income),
        high_interest_debt,
        credit_use: ratio(owed, limit),
        invested: holdings.value,
        largest_holding_share: ratio(largest, holdings.value),
        retirement_balance: rollup.total,
        retirement_monthly: rollup.monthly,
        retirement_year: target_year,
        retirement_projected,
        retirement_need,
        retirement_on_track: retirement_projected.and_then(|p| ratio(p, retirement_need)),
        goals: doc.goals.len(),
        goals_funded: (!targets.is_empty())
            .then(|| targets.iter().sum::<f64>() / targets.len() as f64),
        spent_monthly,
    }
}

fn round(value: Option<f64>, places: i32) -> Value {
    let scale = 10f64.powi(places);
    value.map_or(Value::Null, |v| json!((v * scale).round() / scale))
}

fn money(value: Money) -> Value {
    json!(value.inner().round_dp(0).to_i64().unwrap_or(0))
}

pub fn dollars(value: Money) -> String {
    let whole = value.inner().round_dp(0).to_i64().unwrap_or(0);
    let digits = whole.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{}${out}", if whole < 0 { "-" } else { "" })
}

fn percent(value: Option<f64>) -> String {
    value.map_or("—".into(), |v| format!("{:.0}%", v * 100.0))
}

impl Metrics {
    /// For the prompt: whole dollars and plain ratios, null where there is nothing to divide by.
    pub fn to_json(&self) -> Value {
        json!({
            "monthlyIncome": money(self.income),
            "monthlyBudgeted": money(self.budgeted),
            "monthlyUnbudgeted": money(self.unbudgeted),
            "monthlySaving": money(self.saving),
            "savingsRate": round(self.savings_rate, 3),
            "liquidCash": money(self.liquid),
            "monthlyEssentials": money(self.essentials),
            "emergencyFundMonths": round(self.emergency_months, 1),
            "assets": money(self.assets),
            "debts": money(self.debts),
            "netWorth": money(self.net_worth),
            "monthlyDebtPayments": money(self.debt_payments),
            "debtToIncome": round(self.debt_to_income, 3),
            "highInterestDebt": money(self.high_interest_debt),
            "creditUtilisation": round(self.credit_use, 3),
            "invested": money(self.invested),
            "largestHoldingShare": round(self.largest_holding_share, 3),
            "retirementBalance": money(self.retirement_balance),
            "retirementMonthly": money(self.retirement_monthly),
            "retirementTargetYear": self.retirement_year,
            "retirementProjectedAt6Percent": self.retirement_projected.map(money),
            "retirementNeed25xSpending": money(self.retirement_need),
            "retirementOnTrack": round(self.retirement_on_track, 2),
            "goals": self.goals,
            "goalsFundedAverage": round(self.goals_funded, 2),
            "actualMonthlySpendingLast3Months": self.spent_monthly.map(money),
        })
    }

    /// For the screen and the kept review.
    pub fn figures(&self) -> Vec<Figure> {
        let f = |label: &str, value: String| Figure {
            label: label.into(),
            value,
        };
        let months = self
            .emergency_months
            .map_or("—".into(), |m| format!("{m:.1} months"));
        let mut out = vec![
            f("Monthly income", dollars(self.income)),
            f("Monthly budget", dollars(self.budgeted)),
            f("Savings rate", percent(self.savings_rate)),
            f("Emergency fund", months),
            f("Net worth", dollars(self.net_worth)),
            f("Debt", dollars(self.debts)),
            f("Debt payments to income", percent(self.debt_to_income)),
            f("High-interest debt", dollars(self.high_interest_debt)),
            f("Credit used", percent(self.credit_use)),
            f("Invested", dollars(self.invested)),
            f("Retirement saved", dollars(self.retirement_balance)),
        ];
        if let Some(year) = self.retirement_year {
            out.push(f("Retirement on track", percent(self.retirement_on_track)));
            out.push(f("Retirement year", year.to_string()));
        }
        if self.goals > 0 {
            out.push(f("Goals funded", percent(self.goals_funded)));
        }
        if let Some(spent) = self.spent_monthly {
            out.push(f("Spent a month (3 mo.)", dollars(spent)));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ledger() -> Ledger {
        serde_json::from_value(json!({
            "accounts": [
                { "id": "c", "name": "Main", "type": "checking", "total": 6000 },
                { "id": "s", "name": "Rainy", "type": "savings", "total": 12000 },
                { "id": "v", "name": "Card", "type": "credit", "total": -1000, "availableCredit": 4000,
                  "debts": [{ "id": "d", "balance": 1000, "rate": 24, "payment": 200 }] },
                { "id": "r", "name": "401k", "type": "retirement-traditional", "total": 50000,
                  "retirement": { "monthlyContribution": 500 } }
            ],
            "income": [{ "id": "i", "name": "Pay", "monthlyTotal": 5000 }],
            "budget": [
                { "id": "b1", "name": "Rent", "type": "Living", "monthlyAmount": 3000 },
                { "id": "b2", "name": "Fund", "type": "Savings (Needs)", "monthlyAmount": 500 }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn the_figures_come_from_the_ledger() {
        let m = metrics(
            &ledger(),
            None,
            2026,
            11,
            Day::parse("2026-12-21").unwrap(),
            0,
        );
        assert_eq!(m.income, Money::from(5000));
        assert_eq!(m.saving, Money::from(1000));
        assert_eq!(m.savings_rate, Some(0.2));
        assert_eq!(m.liquid, Money::from(18000));
        assert_eq!(m.emergency_months, Some(6.0));
        assert_eq!(m.debt_payments, Money::from(200));
        assert_eq!(m.high_interest_debt, Money::from(1000));
        assert_eq!(m.credit_use, Some(0.2));
        assert_eq!(m.retirement_projected, None);
        assert_eq!(m.spent_monthly, None);
    }

    #[test]
    fn nothing_to_divide_by_reads_as_unknown() {
        let m = metrics(
            &Ledger::default(),
            Some(2050),
            2026,
            11,
            Day::parse("2026-12-21").unwrap(),
            0,
        );
        assert_eq!(m.savings_rate, None);
        assert_eq!(m.emergency_months, None);
        assert_eq!(m.to_json()["savingsRate"], Value::Null);
        assert_eq!(dollars(Money::from(-1234567)), "-$1,234,567");
    }
}
