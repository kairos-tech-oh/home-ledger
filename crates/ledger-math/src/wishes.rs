//! When each wish could be bought from the bucket it is on.
//!
//! A bucket is carried forward day by day the way Planning carries it: the
//! budget lines feeding it go in evenly, the planned draws under them come
//! out on their days. A wish can be bought on the first day from which the
//! bucket holds its price for a year on end, so buying it never leaves a
//! planned draw short later in that year.
//!
//! Only cash counts. What is invested in a bucket's name is part of its
//! worth, but a purchase cannot be paid with it until it is sold.

use crate::planning::{Day, draw_days};
use ledger_domain::records::{WISH_PRIORITIES, Wish};
use ledger_domain::{Ledger, Money};
use rust_decimal::Decimal;

/// How far ahead a day to buy is looked for: ten years.
const HORIZON: usize = 3653;
/// How long the bucket must go on holding the price: a year, so every yearly
/// bill is met once.
const WINDOW: usize = 365;

/// When a price can be met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    NoPrice,
    /// No bucket, or one since deleted.
    NoBucket,
    Now,
    On(Day),
    /// Not with what is there, and nothing goes in.
    NotFed,
    /// Not within ten years at what goes in, less what is planned out.
    OutOfReach,
}

/// One wish still on the list.
#[derive(Clone, Debug, PartialEq)]
pub struct WishOutlook {
    pub id: String,
    /// Bought on its own, before anything else on the list.
    pub alone: When,
    /// The bucket holds the price today, whatever `alone` says: planned
    /// draws need it.
    pub spoken_for: bool,
    /// The priced wishes on the same bucket that come before it.
    pub ahead: Vec<String>,
    /// Bought after all of those. The same as `alone` with none ahead.
    pub in_turn: When,
}

/// A bucket's cash at the end of each day from today.
struct Forecast {
    cash: Money,
    fed: bool,
    days: Vec<Money>,
    from: Day,
}

impl Forecast {
    fn of(ledger: &Ledger, bucket_id: &str, today: Day) -> Option<Forecast> {
        let cash = ledger.bucket(bucket_id)?.current_total;
        let last = HORIZON + WINDOW;
        let end = today.plus_days(last as i64);
        let mut monthly = Money::ZERO;
        let mut out = vec![Money::ZERO; last + 1];
        for item in ledger.budget.iter().filter(|i| i.bucket_id == bucket_id) {
            monthly += item.monthly_amount;
            for draw in &item.expenses {
                for day in draw_days(draw, today, end) {
                    out[today.days_until(day) as usize] += draw.amount;
                }
            }
        }
        let mut drawn = Money::ZERO;
        let days = out
            .into_iter()
            .enumerate()
            .map(|(i, taken)| {
                drawn += taken;
                // Planning's 30.4375-day month, multiplied before dividing.
                let gone_in = monthly.inner() * Decimal::from(i) / Decimal::new(304_375, 4);
                cash + Money::new(gone_in) - drawn
            })
            .collect();
        Some(Forecast {
            cash,
            fed: monthly > Money::ZERO,
            days,
            from: today,
        })
    }

    fn when(&self, need: Money) -> When {
        let mut start = 0;
        for (i, held) in self.days.iter().enumerate() {
            if *held < need {
                start = i + 1;
            } else if i - start >= WINDOW {
                break;
            }
        }
        if start == 0 {
            When::Now
        } else if start <= HORIZON {
            When::On(self.from.plus_days(start as i64))
        } else if self.fed {
            When::OutOfReach
        } else {
            When::NotFed
        }
    }
}

fn priced(wish: &Wish) -> Option<Money> {
    wish.price.filter(|p| *p > Money::ZERO)
}

/// The wishes still on the list, most wanted first; between two wanted as
/// much, the higher price, with those not priced yet last; at the same price,
/// the one waiting longest.
pub fn wishes_in_order(ledger: &Ledger) -> Vec<&Wish> {
    let rank = |w: &Wish| {
        WISH_PRIORITIES
            .iter()
            .position(|p| *p == w.priority)
            .unwrap_or(WISH_PRIORITIES.len())
    };
    let mut rows: Vec<&Wish> = ledger
        .wishes
        .iter()
        .filter(|w| w.status.is_empty())
        .collect();
    rows.sort_by(|a, b| {
        rank(a)
            .cmp(&rank(b))
            .then_with(|| priced(b).cmp(&priced(a)))
            .then_with(|| a.added_on.cmp(&b.added_on))
            .then_with(|| a.name.cmp(&b.name))
            .then_with(|| a.id.cmp(&b.id))
    });
    rows
}

/// Every wish on the list, in [`wishes_in_order`].
pub fn wish_outlooks(ledger: &Ledger, today: Day) -> Vec<WishOutlook> {
    struct Queue {
        bucket_id: String,
        forecast: Option<Forecast>,
        /// What the wishes so far come to, and which they are.
        need: Money,
        ahead: Vec<String>,
    }
    let mut queues: Vec<Queue> = Vec::new();
    wishes_in_order(ledger)
        .into_iter()
        .map(|wish| {
            let bare = |when| WishOutlook {
                id: wish.id.clone(),
                alone: when,
                spoken_for: false,
                ahead: Vec::new(),
                in_turn: when,
            };
            let Some(price) = priced(wish) else {
                return bare(When::NoPrice);
            };
            let at = queues
                .iter()
                .position(|q| q.bucket_id == wish.bucket_id)
                .unwrap_or_else(|| {
                    queues.push(Queue {
                        bucket_id: wish.bucket_id.clone(),
                        forecast: Forecast::of(ledger, &wish.bucket_id, today),
                        need: Money::ZERO,
                        ahead: Vec::new(),
                    });
                    queues.len() - 1
                });
            let queue = &mut queues[at];
            let Some(forecast) = &queue.forecast else {
                return bare(When::NoBucket);
            };
            queue.need += price;
            let alone = forecast.when(price);
            let row = WishOutlook {
                id: wish.id.clone(),
                alone,
                spoken_for: alone != When::Now && forecast.cash >= price,
                ahead: queue.ahead.clone(),
                in_turn: forecast.when(queue.need),
            };
            queue.ahead.push(wish.name.clone());
            row
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::planning::project;
    use ledger_domain::records::{Bucket, BudgetItem, PlannedExpense};

    fn day(text: &str) -> Day {
        Day::parse(text).expect("a real date")
    }

    const TODAY: &str = "2027-01-01";

    fn wish(name: &str, price: i64, priority: &str, added: &str) -> Wish {
        Wish {
            id: name.into(),
            name: name.into(),
            price: Some(Money::from(price)),
            priority: priority.into(),
            bucket_id: "fun".into(),
            added_on: added.into(),
            ..Default::default()
        }
    }

    /// A bucket holding `cash`, fed `monthly`, with these draws planned.
    fn ledger(cash: i64, monthly: Option<i64>, draws: Vec<PlannedExpense>) -> Ledger {
        let mut l = Ledger::default();
        l.buckets.push(Bucket {
            id: "fun".into(),
            name: "Fun".into(),
            current_total: Money::from(cash),
            ..Default::default()
        });
        if let Some(monthly) = monthly {
            l.budget.push(BudgetItem {
                id: "line".into(),
                bucket_id: "fun".into(),
                monthly_amount: Money::from(monthly),
                expenses: draws,
                ..Default::default()
            });
        }
        l
    }

    fn once(amount: i64, date: &str) -> PlannedExpense {
        PlannedExpense {
            name: "Bill".into(),
            amount: Money::from(amount),
            draw_date: date.into(),
            ..Default::default()
        }
    }

    fn outlook(mut l: Ledger, wishes: Vec<Wish>) -> Vec<WishOutlook> {
        l.wishes = wishes;
        wish_outlooks(&l, day(TODAY))
    }

    #[test]
    fn a_price_the_bucket_holds_can_be_met_now() {
        let got = outlook(
            ledger(200, None, vec![]),
            vec![wish("a", 200, "high", TODAY)],
        );
        assert_eq!(got[0].alone, When::Now);
        assert!(!got[0].spoken_for);
    }

    #[test]
    fn the_day_given_is_the_first_on_which_planning_shows_the_price() {
        // Planning is the check here: the same bucket, projected by its own
        // code, holds the price that day and not the day before.
        let l = ledger(100, Some(90), vec![once(60, "2027-02-10")]);
        let got = outlook(l.clone(), vec![wish("a", 325, "high", TODAY)]);
        let When::On(when) = got[0].alone else {
            panic!("{:?}", got[0]);
        };
        let held = |d: Day| project(&l, day(TODAY), d).buckets[0].projected;
        assert!(held(when) >= Money::from(325), "{}", held(when));
        assert!(held(when.plus_days(-1)) < Money::from(325));
    }

    #[test]
    fn money_a_planned_draw_needs_is_not_free_to_spend() {
        // 500 held and 100 a month in, but 600 is due in March: buying for
        // 200 now would leave that bill short. By hand, the bucket is back at
        // 200 after (600 - 500 + 200) / 100 = 3 months of 30.4375 days: day
        // 92, 3 April.
        let l = ledger(500, Some(100), vec![once(600, "2027-03-15")]);
        let got = outlook(l, vec![wish("a", 200, "high", TODAY)]);
        assert_eq!(got[0].alone, When::On(day("2027-04-03")));
        assert!(got[0].spoken_for);
    }

    #[test]
    fn a_draw_the_bucket_can_meet_as_well_holds_nothing_up() {
        let l = ledger(500, Some(100), vec![once(300, "2027-03-15")]);
        let got = outlook(l, vec![wish("a", 200, "high", TODAY)]);
        assert_eq!(got[0].alone, When::Now);
    }

    #[test]
    fn buying_the_first_pushes_the_second_back() {
        // 300 held, 100 a month: either alone is covered now, both together
        // want 500, two months on: 60.875 days, so day 61.
        let l = ledger(300, Some(100), vec![]);
        let got = outlook(
            l,
            vec![
                wish("second", 200, "low", TODAY),
                wish("first", 300, "high", TODAY),
            ],
        );
        assert_eq!(got[0].id, "first");
        assert!(got[0].ahead.is_empty());
        assert_eq!(got[0].in_turn, When::Now);
        assert_eq!(got[1].alone, When::Now);
        assert_eq!(got[1].ahead, ["first"]);
        assert_eq!(got[1].in_turn, When::On(day(TODAY).plus_days(61)));
    }

    #[test]
    fn wishes_on_other_buckets_and_off_the_list_hold_nothing_back() {
        let mut l = ledger(300, None, vec![]);
        l.buckets.push(Bucket {
            id: "home".into(),
            current_total: Money::from(300),
            ..Default::default()
        });
        let mut elsewhere = wish("elsewhere", 300, "high", TODAY);
        elsewhere.bucket_id = "home".into();
        let mut dropped = wish("dropped", 300, "high", TODAY);
        dropped.status = "dropped".into();
        let mut unpriced = wish("unpriced", 0, "high", TODAY);
        unpriced.price = None;
        let got = outlook(
            l,
            vec![
                elsewhere,
                dropped,
                unpriced,
                wish("mine", 300, "low", TODAY),
            ],
        );
        assert_eq!(got.len(), 3, "a dropped wish is not on the list");
        let mine = got.iter().find(|w| w.id == "mine").unwrap();
        assert!(mine.ahead.is_empty());
        assert_eq!(mine.in_turn, When::Now);
        let unpriced = got.iter().find(|w| w.id == "unpriced").unwrap();
        assert_eq!(unpriced.alone, When::NoPrice);
    }

    #[test]
    fn what_can_never_be_met_says_why() {
        let one = || vec![wish("a", 5_000, "high", TODAY)];
        assert_eq!(
            outlook(ledger(10, None, vec![]), one())[0].alone,
            When::NotFed
        );
        assert_eq!(
            outlook(ledger(10, Some(1), vec![]), one())[0].alone,
            When::OutOfReach
        );
        let mut lost = one();
        lost[0].bucket_id = "gone".into();
        assert_eq!(
            outlook(ledger(10, None, vec![]), lost)[0].alone,
            When::NoBucket
        );
    }

    #[test]
    fn equal_priorities_go_to_the_higher_price_and_the_unpriced_come_last() {
        let mut unpriced = wish("unpriced", 0, "medium", "2020-01-01");
        unpriced.price = None;
        let got = outlook(
            ledger(0, None, vec![]),
            vec![
                unpriced,
                wish("cheap", 9, "medium", "2020-01-01"),
                wish("dear", 100, "medium", "2026-12-01"),
                wish("low", 5_000, "low", "2020-01-01"),
                wish("high", 1, "high", "2026-12-30"),
            ],
        );
        let ids: Vec<_> = got.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["high", "dear", "cheap", "unpriced", "low"]);
        // The queue for the bucket follows the same order.
        assert_eq!(got[2].ahead, ["high", "dear"]);
    }

    #[test]
    fn equal_priorities_and_prices_go_to_the_one_waiting_longest() {
        let l = ledger(0, None, vec![]);
        let got = outlook(
            l,
            vec![
                wish("new", 1, "medium", "2026-12-01"),
                wish("old", 1, "medium", "2026-06-01"),
                wish("low", 1, "low", "2020-01-01"),
                wish("high", 1, "high", "2026-12-30"),
            ],
        );
        let ids: Vec<_> = got.iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["high", "old", "new", "low"]);
    }
}
