//! The cash-flow calendar screen: paydays and planned draws day by day, and
//! each account's balance as they land.

use crate::commands::{Answer, CommandError};
use crate::state::AppState;
use ledger_domain::{Ledger, Money};
use ledger_math::cashflow::{self, Source};
use ledger_math::planning::Day;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EventView {
    /// "payday" or "draw".
    pub source: &'static str,
    pub label: String,
    /// Positive in, negative out.
    pub amount: String,
    pub account_id: String,
    pub account: String,
    /// False when it is on an account with no running balance here, such as
    /// a card.
    pub counted: bool,
    /// True when no account was named and the usual one was taken.
    pub assumed: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayView {
    pub date: String,
    pub events: Vec<EventView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountFlowView {
    pub id: String,
    pub name: String,
    pub start: String,
    pub end: String,
    pub lowest: String,
    pub lowest_on: String,
    /// The first day it ends below the floor, or None.
    pub first_below: Option<String>,
    pub daily_spending: String,
    pub paid_in: String,
    pub paid_out: String,
    /// Its balance at the end of each day, `from` first.
    pub balances: Vec<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnplacedView {
    pub label: String,
    /// "pay-date", "account" or "draw-date".
    pub missing: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CashFlowView {
    pub from: String,
    pub to: String,
    pub floor: String,
    /// Only the days something lands on, earliest first.
    pub days: Vec<DayView>,
    pub accounts: Vec<AccountFlowView>,
    pub unplaced: Vec<UnplacedView>,
    /// The account taken for what names none; empty when nothing did.
    pub assumed: String,
}

/// `from` is today as the window sees it; `floor` is the balance to warn
/// below, as a plain amount.
pub async fn cash_flow(
    state: &AppState,
    from: String,
    to: String,
    floor: String,
) -> Answer<CashFlowView> {
    let (Some(from), Some(to)) = (Day::parse(&from), Day::parse(&to)) else {
        return Err(CommandError::Message("dates must be yyyy-mm-dd".into()));
    };
    if to < from {
        return Err(CommandError::Message("choose a date from today on".into()));
    }
    let floor = floor
        .trim()
        .parse::<rust_decimal::Decimal>()
        .map(Money::new)
        .unwrap_or(Money::ZERO);
    let shown = crate::commands::shown(state).await?;
    Ok(cash_flow_view(&shown.ledger, from, to, floor))
}

pub fn cash_flow_view(doc: &Ledger, from: Day, to: Day, floor: Money) -> CashFlowView {
    let flow = cashflow::cash_flow(doc, from, to, floor);
    let name_of = |id: &str| doc.account(id).map(|a| a.name.clone()).unwrap_or_default();

    let mut days: Vec<DayView> = Vec::new();
    for event in flow.events {
        let view = EventView {
            source: match event.source {
                Source::Payday => "payday",
                Source::Draw => "draw",
            },
            label: event.label,
            amount: event.amount.to_string(),
            account: name_of(&event.account_id),
            account_id: event.account_id,
            counted: event.counted,
            assumed: event.assumed,
        };
        let date = event.day.iso();
        match days.last_mut() {
            Some(last) if last.date == date => last.events.push(view),
            _ => days.push(DayView {
                date,
                events: vec![view],
            }),
        }
    }

    CashFlowView {
        from: flow.from.iso(),
        to: flow.to.iso(),
        floor: floor.to_string(),
        days,
        accounts: flow
            .accounts
            .into_iter()
            .map(|a| AccountFlowView {
                id: a.id,
                name: a.name,
                start: a.start.to_string(),
                end: a.end.to_string(),
                lowest: a.lowest.to_string(),
                lowest_on: a.lowest_on.iso(),
                first_below: a.first_below.map(Day::iso),
                daily_spending: a.daily_spending.to_string(),
                paid_in: a.paid_in.to_string(),
                paid_out: a.paid_out.to_string(),
                balances: a.balances.iter().map(Money::to_string).collect(),
            })
            .collect(),
        unplaced: flow
            .unplaced
            .into_iter()
            .map(|u| UnplacedView {
                label: u.label,
                missing: u.missing,
            })
            .collect(),
        assumed: flow.assumed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_domain::records::{Account, BudgetItem, IncomeStream, PlannedExpense};

    #[test]
    fn events_on_one_day_are_grouped_and_name_their_account() {
        let mut doc = Ledger::default();
        doc.accounts.push(Account {
            id: "c".into(),
            name: "Checking".into(),
            kind: "checking".into(),
            total: Some(Money::from(500)),
            ..Default::default()
        });
        doc.income.push(IncomeStream {
            name: "Salary".into(),
            monthly_total: Money::from(2_000),
            frequency: "monthly".into(),
            account_id: "c".into(),
            pay_date: "2026-03-01".into(),
            ..Default::default()
        });
        doc.budget.push(BudgetItem {
            name: "Phone".into(),
            monthly_amount: Money::from(50),
            account_id: "c".into(),
            expenses: vec![PlannedExpense {
                name: "Phone bill".into(),
                amount: Money::from(50),
                recurring: true,
                interval: "monthly".into(),
                draw_date: "2026-03-01".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let from = Day::parse("2026-03-01").unwrap();
        let to = Day::parse("2026-03-10").unwrap();
        let view = cash_flow_view(&doc, from, to, Money::from(100));
        assert_eq!(view.days.len(), 1);
        assert_eq!(view.days[0].date, "2026-03-01");
        // Pay first, then the bill.
        let sources: Vec<_> = view.days[0].events.iter().map(|e| e.source).collect();
        assert_eq!(sources, ["payday", "draw"]);
        assert_eq!(view.days[0].events[1].account, "Checking");
        assert_eq!(view.accounts[0].balances.len(), 10);
        assert_eq!(view.accounts[0].end, "2450.00");
        assert_eq!(view.accounts[0].first_below, None);
    }
}
