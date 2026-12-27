//! The cash-flow calendar: paydays and planned draws laid out day by day,
//! and what they do to the balance of each account money is kept in.
//!
//! Three things move a balance here:
//! - a payday puts one paycheck into the account its income stream names,
//!   on each day the stream's pay date and frequency land on;
//! - a planned draw takes its amount out on each day it falls, from the
//!   account it names, else its budget line's, else its bucket's;
//! - everyday spending, the part of a budget line not set aside in a bucket
//!   and not planned as dated draws, is taken out evenly, a little each day.
//!
//! Only checking and savings accounts carry a running balance. A draw paid
//! from a card or loan is listed, since it is still a bill, but moves no
//! cash on its day. Money moved between accounts is not modelled.
//!
//! Something with no account is taken from the account most pay lands in,
//! which is said in [`CashFlow::assumed`] rather than done quietly; with no
//! such account it is listed as unplaced instead.

use crate::calendar::days_in_month;
use crate::periods_per_year;
use crate::planning::{Day, draw_days};
use ledger_domain::records::IncomeStream;
use ledger_domain::{Ledger, Money};
use rust_decimal::Decimal;

/// The longest window the calendar lays out.
pub const MAX_DAYS: i64 = 366;

const CASH_TYPES: &[&str] = &["checking", "savings"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Payday,
    Draw,
}

/// One dated payday or draw.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub day: Day,
    pub source: Source,
    pub label: String,
    /// Positive in, negative out.
    pub amount: Money,
    /// Empty when it has no account and none could be assumed.
    pub account_id: String,
    /// False for one on an account that carries no running balance here.
    pub counted: bool,
    /// True when the account was assumed rather than named.
    pub assumed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccountFlow {
    pub id: String,
    pub name: String,
    pub start: Money,
    /// The balance at the end of each day of the window, `from` first.
    pub balances: Vec<Money>,
    pub end: Money,
    pub lowest: Money,
    pub lowest_on: Day,
    /// The first day the balance ends below the floor asked for.
    pub first_below: Option<Day>,
    /// Everyday spending taken from it each day.
    pub daily_spending: Money,
    pub paid_in: Money,
    pub paid_out: Money,
}

/// Something that would be on the calendar but cannot be placed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unplaced {
    pub label: String,
    /// "pay-date", "account" or "draw-date".
    pub missing: &'static str,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CashFlow {
    pub from: Day,
    pub to: Day,
    /// Earliest first.
    pub events: Vec<Event>,
    pub accounts: Vec<AccountFlow>,
    pub unplaced: Vec<Unplaced>,
    /// The account taken for anything that names none; empty when nothing
    /// needed one.
    pub assumed: String,
}

/// One paycheck from a stream: its monthly total over the paydays a month.
pub fn paycheck(stream: &IncomeStream) -> Money {
    let periods = Decimal::from(periods_per_year(&stream.frequency));
    Money::new(stream.monthly_total.inner() * Decimal::from(12) / periods)
}

/// The `n`th payday from the one recorded, either side of it.
fn nth_payday(anchor: Day, frequency: &str, n: i64) -> Day {
    match frequency {
        "weekly" => anchor.plus_days(7 * n),
        "monthly" => anchor.plus_months(n),
        "quarterly" => anchor.plus_months(3 * n),
        "annual" => anchor.plus_months(12 * n),
        // Twice a month: the recorded day, and fifteen days on, kept inside
        // its month.
        "semimonthly" => {
            let base = anchor.plus_months(n.div_euclid(2));
            if n.rem_euclid(2) == 0 {
                base
            } else {
                let (y, m, d) = base.ymd();
                Day::from_ymd(y, m, (d + 15).min(days_in_month(y, m)))
            }
        }
        _ => anchor.plus_days(14 * n),
    }
}

fn rough_days(frequency: &str) -> i64 {
    match frequency {
        "weekly" => 7,
        "semimonthly" => 15,
        "monthly" => 30,
        "quarterly" => 91,
        "annual" => 365,
        _ => 14,
    }
}

/// Every payday of a stream between two dates, both included.
pub fn paydays_between(stream: &IncomeStream, from: Day, to: Day) -> Vec<Day> {
    let Some(anchor) = Day::parse(&stream.pay_date) else {
        return Vec::new();
    };
    let step = rough_days(&stream.frequency);
    // Start a little before the window, then walk forward through it. The
    // bound covers a year of weekly pay many times over.
    let first = anchor.days_until(from).div_euclid(step) - 2;
    let mut days = Vec::new();
    for n in (first..).take(1000) {
        let day = nth_payday(anchor, &stream.frequency, n);
        if day > to {
            break;
        }
        if day >= from && days.last() != Some(&day) {
            days.push(day);
        }
    }
    days
}

/// The calendar from `from` to `to`, both included, warning of any account
/// that ends a day below `floor`.
pub fn cash_flow(ledger: &Ledger, from: Day, to: Day, floor: Money) -> CashFlow {
    let to = to.min(from.plus_days(MAX_DAYS - 1)).max(from);
    let is_cash = |id: &str| {
        ledger
            .account(id)
            .is_some_and(|a| CASH_TYPES.contains(&a.kind.as_str()))
    };
    let mut unplaced = Vec::new();

    // Where most pay lands: what anything with no account is taken from.
    let mut pay_into: Vec<(String, Money)> = Vec::new();
    for stream in &ledger.income {
        if is_cash(&stream.account_id) {
            match pay_into.iter_mut().find(|(id, _)| *id == stream.account_id) {
                Some((_, total)) => *total += stream.monthly_total,
                None => pay_into.push((stream.account_id.clone(), stream.monthly_total)),
            }
        }
    }
    let fallback = pay_into
        .iter()
        .max_by_key(|(_, total)| *total)
        .map(|(id, _)| id.clone());
    let mut used_fallback = false;
    let mut place =
        |named: &str, label: &str, unplaced: &mut Vec<Unplaced>| -> Option<(String, bool)> {
            if !named.is_empty() && ledger.account(named).is_some() {
                return Some((named.to_string(), false));
            }
            match &fallback {
                Some(id) => {
                    used_fallback = true;
                    Some((id.clone(), true))
                }
                None => {
                    unplaced.push(Unplaced {
                        label: label.to_string(),
                        missing: "account",
                    });
                    None
                }
            }
        };

    let mut events = Vec::new();
    for stream in &ledger.income {
        if stream.monthly_total.inner() <= Decimal::ZERO {
            continue;
        }
        let label = if stream.owner.is_empty() {
            stream.name.clone()
        } else {
            format!("{} ({})", stream.name, stream.owner)
        };
        if Day::parse(&stream.pay_date).is_none() {
            unplaced.push(Unplaced {
                label,
                missing: "pay-date",
            });
            continue;
        }
        // Pay is never assumed into an account: it lands where it is sent.
        if stream.account_id.is_empty() || ledger.account(&stream.account_id).is_none() {
            unplaced.push(Unplaced {
                label,
                missing: "account",
            });
            continue;
        }
        let amount = paycheck(stream);
        for day in paydays_between(stream, from, to) {
            events.push(Event {
                day,
                source: Source::Payday,
                label: label.clone(),
                amount,
                account_id: stream.account_id.clone(),
                counted: is_cash(&stream.account_id),
                assumed: false,
            });
        }
    }

    let mut spending: Vec<(String, Money)> = Vec::new();
    for item in &ledger.budget {
        let bucket_account = ledger
            .bucket(&item.bucket_id)
            .map(|b| b.linked_account_id.clone())
            .unwrap_or_default();
        for expense in &item.expenses {
            let label = format!("{} · {}", expense.name, item.name);
            if Day::parse(&expense.draw_date).is_none() {
                unplaced.push(Unplaced {
                    label,
                    missing: "draw-date",
                });
                continue;
            }
            let days = draw_days(expense, from, to);
            if days.is_empty() {
                continue;
            }
            let named = [&expense.account_id, &item.account_id, &bucket_account]
                .into_iter()
                .find(|id| !id.is_empty() && ledger.account(id).is_some())
                .cloned()
                .unwrap_or_default();
            let Some((account_id, assumed)) = place(&named, &label, &mut unplaced) else {
                continue;
            };
            let counted = is_cash(&account_id);
            for day in days {
                events.push(Event {
                    day,
                    source: Source::Draw,
                    label: label.clone(),
                    amount: -expense.amount,
                    account_id: account_id.clone(),
                    counted,
                    assumed,
                });
            }
        }

        // What the line spends day to day: not set aside, not dated.
        if !item.bucket_id.is_empty() {
            continue;
        }
        let undated = item.monthly_amount - crate::planned_monthly(item);
        if undated.inner() <= Decimal::ZERO {
            continue;
        }
        let Some((account_id, _)) = place(&item.account_id, &item.name, &mut unplaced) else {
            continue;
        };
        if !is_cash(&account_id) {
            continue;
        }
        match spending.iter_mut().find(|(id, _)| *id == account_id) {
            Some((_, monthly)) => *monthly += undated,
            None => spending.push((account_id, undated)),
        }
    }
    events.sort_by(|a, b| a.day.cmp(&b.day).then(b.amount.cmp(&a.amount)));

    let days = from.days_until(to) + 1;
    let accounts = ledger
        .accounts
        .iter()
        .filter(|a| CASH_TYPES.contains(&a.kind.as_str()))
        .map(|account| {
            let monthly = spending
                .iter()
                .find(|(id, _)| *id == account.id)
                .map(|(_, m)| *m)
                .unwrap_or(Money::ZERO);
            let daily = Money::new(monthly.inner() * Decimal::from(12) / Decimal::from(365));
            let start = account.total.unwrap_or(Money::ZERO);
            let mut balance = start;
            let mut balances = Vec::with_capacity(days as usize);
            let (mut lowest, mut lowest_on) = (start, from);
            let mut first_below = None;
            let (mut paid_in, mut paid_out) = (Money::ZERO, Money::ZERO);
            for offset in 0..days {
                let day = from.plus_days(offset);
                for event in events
                    .iter()
                    .filter(|e| e.day == day && e.counted && e.account_id == account.id)
                {
                    balance += event.amount;
                    if event.amount.is_negative() {
                        paid_out -= event.amount;
                    } else {
                        paid_in += event.amount;
                    }
                }
                balance -= daily;
                paid_out += daily;
                if balance < lowest {
                    lowest = balance;
                    lowest_on = day;
                }
                if first_below.is_none() && balance < floor {
                    first_below = Some(day);
                }
                balances.push(balance);
            }
            AccountFlow {
                id: account.id.clone(),
                name: account.name.clone(),
                start,
                end: balance,
                balances,
                lowest,
                lowest_on,
                first_below,
                daily_spending: daily,
                paid_in,
                paid_out,
            }
        })
        .collect();

    CashFlow {
        from,
        to,
        events,
        accounts,
        unplaced,
        assumed: if used_fallback {
            fallback
                .and_then(|id| ledger.account(&id).map(|a| a.name.clone()))
                .unwrap_or_default()
        } else {
            String::new()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_domain::records::{Account, Bucket, BudgetItem, PlannedExpense};

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    /// Checking holding 1,000, paid 2,600 a month every two weeks from
    /// 2 January; rent of 1,500 on the 1st; 304.17 a month of groceries.
    fn household() -> Ledger {
        let mut ledger = Ledger::default();
        ledger.accounts.push(Account {
            id: "chk".into(),
            name: "Checking".into(),
            kind: "checking".into(),
            total: Some(Money::from(1_000)),
            ..Default::default()
        });
        ledger.accounts.push(Account {
            id: "card".into(),
            name: "Card".into(),
            kind: "credit".into(),
            ..Default::default()
        });
        ledger.income.push(IncomeStream {
            name: "Salary".into(),
            owner: "Alex".into(),
            monthly_total: Money::from(2_600),
            frequency: "biweekly".into(),
            account_id: "chk".into(),
            pay_date: "2026-01-02".into(),
            ..Default::default()
        });
        ledger.budget.push(BudgetItem {
            name: "Housing".into(),
            monthly_amount: Money::from(1_500),
            account_id: "chk".into(),
            expenses: vec![PlannedExpense {
                name: "Rent".into(),
                amount: Money::from(1_500),
                recurring: true,
                interval: "monthly".into(),
                draw_date: "2026-01-01".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        ledger.budget.push(BudgetItem {
            name: "Groceries".into(),
            // 10 a day over a 365-day year.
            monthly_amount: Money::new(Decimal::new(30_417, 2)),
            account_id: "chk".into(),
            ..Default::default()
        });
        ledger
    }

    fn checking(flow: &CashFlow) -> &AccountFlow {
        flow.accounts.iter().find(|a| a.id == "chk").unwrap()
    }

    #[test]
    fn a_biweekly_stream_lands_every_fourteen_days_from_its_pay_date() {
        let stream = &household().income[0];
        let days: Vec<_> = paydays_between(stream, day("2026-01-10"), day("2026-02-28"))
            .into_iter()
            .map(Day::iso)
            .collect();
        assert_eq!(
            days,
            ["2026-01-16", "2026-01-30", "2026-02-13", "2026-02-27"]
        );
        // 2,600 a month is 1,200 a paycheck over 26 a year.
        assert_eq!(paycheck(stream), Money::from(1_200));
    }

    #[test]
    fn a_pay_date_after_the_window_still_places_the_paydays_before_it() {
        let mut stream = household().income[0].clone();
        stream.pay_date = "2026-12-25".into();
        let days = paydays_between(&stream, day("2026-01-01"), day("2026-01-31"));
        assert_eq!(days.len(), 2);
        assert_eq!(days[0].days_until(days[1]), 14);
    }

    #[test]
    fn twice_a_month_is_the_pay_date_and_fifteen_days_on_inside_the_month() {
        let mut stream = household().income[0].clone();
        stream.frequency = "semimonthly".into();
        stream.pay_date = "2026-01-15".into();
        let days: Vec<_> = paydays_between(&stream, day("2026-01-01"), day("2026-02-28"))
            .into_iter()
            .map(Day::iso)
            .collect();
        assert_eq!(
            days,
            ["2026-01-15", "2026-01-30", "2026-02-15", "2026-02-28"]
        );
    }

    #[test]
    fn the_balance_follows_paydays_draws_and_daily_spending() {
        let flow = cash_flow(
            &household(),
            day("2026-01-01"),
            day("2026-01-31"),
            Money::ZERO,
        );
        let chk = checking(&flow);
        // Rent on the 1st, paydays on the 2nd, 16th and 30th, 10 a day.
        assert_eq!(chk.paid_in, Money::from(3_600));
        let spent = chk.paid_out.inner().round();
        assert_eq!(spent, Decimal::from(1_500 + 310));
        assert_eq!(chk.end, chk.start + chk.paid_in - chk.paid_out);
        assert_eq!(chk.balances.len(), 31);
        // Rent the first day takes it below zero before the first payday.
        assert_eq!(chk.lowest_on, day("2026-01-01"));
        assert_eq!(chk.first_below, Some(day("2026-01-01")));
        assert!(chk.lowest.is_negative());
    }

    #[test]
    fn the_floor_warns_of_the_first_day_below_it() {
        let mut ledger = household();
        ledger.accounts[0].total = Some(Money::from(2_000));
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        assert_eq!(checking(&flow).first_below, None);
        let flow = cash_flow(
            &ledger,
            day("2026-01-01"),
            day("2026-01-31"),
            Money::from(600),
        );
        assert_eq!(checking(&flow).first_below, Some(day("2026-01-01")));
    }

    #[test]
    fn a_draw_paid_by_card_is_listed_but_moves_no_cash() {
        let mut ledger = household();
        ledger.budget[0].expenses[0].account_id = "card".into();
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        let rent = flow
            .events
            .iter()
            .find(|e| e.label.starts_with("Rent"))
            .unwrap();
        assert!(!rent.counted);
        assert_eq!(checking(&flow).paid_out.inner().round(), Decimal::from(310));
        assert!(
            flow.accounts.iter().all(|a| a.id != "card"),
            "a card carries no running balance"
        );
    }

    #[test]
    fn money_set_aside_in_a_bucket_is_not_spent_until_it_is_drawn() {
        let mut ledger = household();
        ledger.buckets.push(Bucket {
            id: "trip".into(),
            name: "Trip".into(),
            linked_account_id: "chk".into(),
            ..Default::default()
        });
        ledger.budget.push(BudgetItem {
            name: "Trip fund".into(),
            monthly_amount: Money::from(400),
            bucket_id: "trip".into(),
            expenses: vec![PlannedExpense {
                name: "Flights".into(),
                amount: Money::from(900),
                draw_date: "2026-01-20".into(),
                ..Default::default()
            }],
            ..Default::default()
        });
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        let flights = flow
            .events
            .iter()
            .find(|e| e.label.starts_with("Flights"))
            .unwrap();
        assert_eq!(
            flights.account_id, "chk",
            "drawn from the account the bucket is kept in"
        );
        assert!(!flights.assumed);
        assert_eq!(
            checking(&flow).paid_out.inner().round(),
            Decimal::from(1_500 + 310 + 900)
        );
    }

    #[test]
    fn what_names_no_account_comes_from_where_most_pay_lands_and_says_so() {
        let mut ledger = household();
        ledger.budget[1].account_id.clear();
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        assert_eq!(flow.assumed, "Checking");
        assert_eq!(
            checking(&flow).daily_spending.inner().round(),
            Decimal::from(10)
        );
    }

    #[test]
    fn what_cannot_be_placed_is_listed_with_what_it_lacks() {
        let mut ledger = household();
        ledger.income[0].account_id.clear();
        ledger.budget[0].expenses[0].draw_date.clear();
        ledger.budget[1].account_id.clear();
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        let missing: Vec<_> = flow.unplaced.iter().map(|u| u.missing).collect();
        // Pay goes nowhere known, so there is no account to assume spending
        // comes from either.
        assert_eq!(missing, ["account", "draw-date", "account"]);
        assert!(flow.events.is_empty());

        let mut ledger = household();
        ledger.income[0].pay_date.clear();
        let flow = cash_flow(&ledger, day("2026-01-01"), day("2026-01-31"), Money::ZERO);
        assert_eq!(flow.unplaced[0].missing, "pay-date");
    }

    #[test]
    fn the_window_is_capped_at_a_year() {
        let flow = cash_flow(
            &household(),
            day("2026-01-01"),
            day("2030-01-01"),
            Money::ZERO,
        );
        assert_eq!(checking(&flow).balances.len() as i64, MAX_DAYS);
    }
}
