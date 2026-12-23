//! Goals. A goal holds no money of its own: it names a target and the bucket
//! the money is actually going into, and reads its progress from that bucket.
//!
//! Port of `goalSaved` and `goalProgress` in `core/Model.js`.

use crate::bucket_worth;
use crate::planning::{Day, months_between, project};
use ledger_domain::records::Goal;
use ledger_domain::{Ledger, Money};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;

/// What the bucket behind a goal is worth. Nothing when it names no bucket,
/// or one that has since been deleted.
pub fn goal_saved(ledger: &Ledger, goal: &Goal) -> Money {
    if goal.bucket_id.is_empty() || ledger.bucket(&goal.bucket_id).is_none() {
        return Money::ZERO;
    }
    bucket_worth(ledger, &goal.bucket_id).total
}

/// How far along, 0..=100, or None when there is no target to measure against.
pub fn goal_progress(ledger: &Ledger, goal: &Goal) -> Option<f64> {
    let target = goal.target_amount.filter(|t| t.inner() > Decimal::ZERO)?;
    Some(percent_of(goal_saved(ledger, goal), target))
}

fn percent_of(saved: Money, target: Money) -> f64 {
    let pct = saved.inner() / target.inner() * Decimal::from(100);
    // An overdrawn bucket is no progress, not negative progress.
    pct.clamp(Decimal::ZERO, Decimal::from(100))
        .to_f64()
        .unwrap_or(0.0)
}

/// The three figures across every goal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalTotals {
    /// What the goals' buckets hold between them.
    pub saved: Money,
    /// What the goals with a target want between them.
    pub target: Money,
    pub with_target: usize,
    /// Saved against wanted, capped at 100. None when no goal has a target.
    pub percent: Option<f64>,
}

/// Summed goal by goal, as the prototype does. Two goals on one bucket count
/// that bucket twice, which is what "saved towards them" means for each.
pub fn goal_totals(ledger: &Ledger) -> GoalTotals {
    let mut totals = GoalTotals::default();
    for goal in &ledger.goals {
        totals.saved += goal_saved(ledger, goal);
        if let Some(target) = goal.target_amount.filter(|t| t.inner() > Decimal::ZERO) {
            totals.target += target;
            totals.with_target += 1;
        }
    }
    if !totals.target.is_zero() {
        totals.percent = Some(percent_of(totals.saved, totals.target));
    }
    totals
}

/// Where a goal with a date stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaceStatus {
    /// The bucket already holds the target.
    Reached,
    /// At what the budget puts in, less the draws planned before the date,
    /// the bucket reaches the target by then.
    OnTrack,
    /// It does not: see the shortfall.
    Behind,
    /// The date has come and the target has not been reached.
    Overdue,
    /// No bucket is behind the goal, so there is nothing to project.
    NotLinked,
}

/// What a goal with both a target and a date needs, against what it gets.
#[derive(Clone, Debug, PartialEq)]
pub struct GoalPace {
    pub status: PaceStatus,
    /// Months from today to the date, on Planning's 30.4375-day month. Zero
    /// once the date has come.
    pub months_left: Decimal,
    /// What the bucket must take in each month from now to the date to reach
    /// the target, after the draws planned before then. None once the date
    /// has come or the target is reached.
    pub needed_monthly: Option<Money>,
    /// What the budget lines feeding the bucket put in a month. None when no
    /// line feeds it.
    pub going_in: Option<Money>,
    /// What the bucket will hold on the date at that rate.
    pub projected: Money,
    /// The target less what it will hold, when that falls short.
    pub shortfall: Option<Money>,
}

/// None unless the goal has a target above zero and a real date. Projects the
/// bucket the way Planning does, so the two screens never disagree.
pub fn goal_pace(ledger: &Ledger, goal: &Goal, today: Day) -> Option<GoalPace> {
    let target = goal.target_amount.filter(|t| t.inner() > Decimal::ZERO)?;
    let date = Day::parse(&goal.target_date)?;
    let saved = goal_saved(ledger, goal);
    let linked = !goal.bucket_id.is_empty() && ledger.bucket(&goal.bucket_id).is_some();
    let months_left = if date > today {
        months_between(today, date)
    } else {
        Decimal::ZERO
    };

    let bare = |status| GoalPace {
        status,
        months_left,
        needed_monthly: None,
        going_in: None,
        projected: saved,
        shortfall: None,
    };
    if !linked {
        return Some(bare(PaceStatus::NotLinked));
    }
    if saved >= target {
        return Some(bare(PaceStatus::Reached));
    }
    if date <= today {
        return Some(GoalPace {
            shortfall: Some(target - saved),
            ..bare(PaceStatus::Overdue)
        });
    }

    let plan = project(ledger, today, date);
    let bucket = plan.buckets.into_iter().find(|b| b.id == goal.bucket_id)?;
    // What must go in to land on the target, with the planned draws paid.
    let still_needed = (target - bucket.current + bucket.deductions).floor_at_zero();
    let needed_monthly = Money::new(still_needed.inner() / months_left);
    let short = target - bucket.projected;
    let behind = short.inner() > Decimal::ZERO;
    Some(GoalPace {
        status: if behind {
            PaceStatus::Behind
        } else {
            PaceStatus::OnTrack
        },
        months_left,
        needed_monthly: Some(needed_monthly),
        going_in: bucket.velocity,
        projected: bucket.projected,
        shortfall: behind.then_some(short),
    })
}

/// The order the goals screen lists them in: the nearest to done first, goals
/// with no target last and by name, so the order never shuffles.
pub fn goals_in_order(ledger: &Ledger) -> Vec<&Goal> {
    let mut rows: Vec<(&Goal, Option<f64>)> = ledger
        .goals
        .iter()
        .map(|g| (g, goal_progress(ledger, g)))
        .collect();
    rows.sort_by(|(a, ap), (b, bp)| match (ap, bp) {
        (None, None) => a.name.cmp(&b.name),
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (Some(_), None) => std::cmp::Ordering::Less,
        (Some(x), Some(y)) => y.total_cmp(x).then_with(|| a.name.cmp(&b.name)),
    });
    rows.into_iter().map(|(g, _)| g).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_domain::records::{Account, Allocation, Bucket, Holding};

    /// `rothBuckets`, `holds` and `rothAccts` from `tools/check-math.mjs`.
    fn oracle() -> Ledger {
        let mut ledger = Ledger::default();
        ledger.buckets.push(Bucket {
            id: "k1".into(),
            name: "Emergency".into(),
            current_total: Money::from(5_000),
            target_amount: Some(Money::from(20_000)),
            ..Default::default()
        });
        ledger.buckets.push(Bucket {
            id: "kR".into(),
            name: "Retirement".into(),
            current_total: Money::from(40_000),
            locked: true,
            ..Default::default()
        });
        ledger.investments.push(Holding {
            id: "h1".into(),
            account_id: "a1".into(),
            quantity: Money::from(100),
            avg_cost: Money::from(250),
            price: Some(Money::from(300)),
            ..Default::default()
        });
        ledger.investments.push(Holding {
            id: "h2".into(),
            account_id: "a1".into(),
            bucket_id: "k1".into(),
            quantity: Money::from(200),
            avg_cost: Money::from(70),
            price: Some(Money::from(72)),
            ..Default::default()
        });
        ledger.investments.push(Holding {
            id: "h3".into(),
            bucket_id: "k1".into(),
            quantity: Money::from(1),
            avg_cost: Money::from(4_000),
            price: None,
            ..Default::default()
        });
        ledger.accounts.push(Account {
            id: "aR".into(),
            kind: "retirement-roth".into(),
            contributions_amount: Some(Money::from(18_000)),
            contribution_allocations: vec![Allocation {
                bucket_id: "k1".into(),
                amount: Money::from(5_000),
            }],
            ..Default::default()
        });
        ledger.accounts.push(Account {
            id: "aX".into(),
            kind: "checking".into(),
            contribution_allocations: vec![Allocation {
                bucket_id: "k1".into(),
                amount: Money::from(999),
            }],
            ..Default::default()
        });
        ledger
    }

    fn goal(bucket: &str, target: Option<i64>) -> Goal {
        Goal {
            id: ledger_domain::new_id(),
            name: "House".into(),
            bucket_id: bucket.into(),
            target_amount: target.map(Money::from),
            ..Default::default()
        }
    }

    #[test]
    fn a_goal_reads_the_bucket_it_is_linked_to() {
        // 5000 cash + 14400 bond fund + 4000 gold + 5000 of Roth basis.
        let ledger = oracle();
        assert_eq!(
            goal_saved(&ledger, &goal("k1", Some(60_000))),
            Money::from(28_400)
        );
    }

    #[test]
    fn goal_progress_is_capped_at_a_hundred() {
        let ledger = oracle();
        let p = goal_progress(&ledger, &goal("k1", Some(60_000))).unwrap();
        assert_eq!((p * 10.0).round() / 10.0, 47.3);
        assert_eq!(goal_progress(&ledger, &goal("k1", None)), None);
        assert_eq!(goal_progress(&ledger, &goal("k1", Some(100))), Some(100.0));
    }

    #[test]
    fn a_goal_linked_to_nothing_has_saved_nothing() {
        let ledger = oracle();
        assert_eq!(goal_saved(&ledger, &goal("", Some(1))), Money::ZERO);
    }

    #[test]
    fn a_goal_on_a_deleted_bucket_has_saved_nothing() {
        // Holdings can still carry the id of a bucket that is gone; they must
        // not be credited to a goal pointing at the same id.
        let mut ledger = oracle();
        ledger.buckets.retain(|b| b.id != "k1");
        assert_eq!(goal_saved(&ledger, &goal("k1", Some(1))), Money::ZERO);
    }

    #[test]
    fn a_zero_target_is_no_target() {
        let ledger = oracle();
        assert_eq!(goal_progress(&ledger, &goal("k1", Some(0))), None);
    }

    #[test]
    fn totals_add_goal_by_goal() {
        let mut ledger = oracle();
        ledger.goals.push(goal("k1", Some(60_000)));
        ledger.goals.push(goal("kR", None));
        let totals = goal_totals(&ledger);
        assert_eq!(totals.saved, Money::from(28_400 + 40_000));
        assert_eq!(totals.target, Money::from(60_000));
        assert_eq!(totals.with_target, 1);
        // Capped: more is saved across the goals than the one target wants.
        assert_eq!(totals.percent, Some(100.0));
    }

    #[test]
    fn no_targets_means_no_overall_progress() {
        let mut ledger = oracle();
        ledger.goals.push(goal("kR", None));
        assert_eq!(goal_totals(&ledger).percent, None);
    }

    /// A bucket holding 2,000 with 500 a month going in, and a goal of
    /// 8,000 on it.
    fn dated(date: &str) -> (Ledger, Goal) {
        use ledger_domain::records::BudgetItem;
        let mut ledger = Ledger::default();
        ledger.buckets.push(Bucket {
            id: "kH".into(),
            name: "House".into(),
            current_total: Money::from(2_000),
            ..Default::default()
        });
        ledger.budget.push(BudgetItem {
            name: "House fund".into(),
            bucket_id: "kH".into(),
            monthly_amount: Money::from(500),
            ..Default::default()
        });
        let mut goal = goal("kH", Some(8_000));
        goal.target_date = date.into();
        (ledger, goal)
    }

    fn day(text: &str) -> Day {
        Day::parse(text).unwrap()
    }

    #[test]
    fn a_goal_needs_both_a_target_and_a_real_date_to_have_a_pace() {
        let (ledger, mut g) = dated("2027-01-01");
        g.target_amount = None;
        assert_eq!(goal_pace(&ledger, &g, day("2026-01-01")), None);
        let (ledger, g) = dated("2027-02-30");
        assert_eq!(goal_pace(&ledger, &g, day("2026-01-01")), None);
        let (ledger, g) = dated("");
        assert_eq!(goal_pace(&ledger, &g, day("2026-01-01")), None);
    }

    #[test]
    fn a_goal_the_budget_reaches_in_time_is_on_track() {
        // Two years at 500 a month is about 12,000 more: well past 8,000.
        let (ledger, g) = dated("2028-01-01");
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::OnTrack);
        assert_eq!(pace.going_in, Some(Money::from(500)));
        assert_eq!(pace.shortfall, None);
        // 6,000 still to find over 23.99 months.
        let needed = pace.needed_monthly.unwrap().inner();
        assert_eq!(needed.round(), Decimal::from(250));
    }

    #[test]
    fn a_goal_the_budget_cannot_reach_in_time_is_behind_by_the_shortfall() {
        // Six months at 500 is about 3,000, leaving about 3,000 short.
        let (ledger, g) = dated("2026-07-01");
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::Behind);
        let short = pace.shortfall.unwrap();
        assert_eq!(short, Money::from(8_000) - pace.projected);
        assert!(short.inner() > Decimal::from(3_000) && short.inner() < Decimal::from(3_100));
        // 6,000 over 181 days, 5.947 months, is just over 1,000 a month.
        let needed = pace.needed_monthly.unwrap().inner();
        assert_eq!(needed.round(), Decimal::from(1_009));
    }

    #[test]
    fn draws_planned_before_the_date_raise_what_is_needed() {
        use ledger_domain::records::PlannedExpense;
        let (mut ledger, g) = dated("2028-01-01");
        let before = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        ledger.budget[0].expenses.push(PlannedExpense {
            name: "Inspection".into(),
            amount: Money::from(1_200),
            draw_date: "2026-06-01".into(),
            ..Default::default()
        });
        let after = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(after.projected, before.projected - Money::from(1_200));
        assert!(after.needed_monthly.unwrap() > before.needed_monthly.unwrap());
    }

    #[test]
    fn a_date_that_has_come_without_the_target_is_overdue() {
        let (ledger, g) = dated("2026-01-01");
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::Overdue);
        assert_eq!(pace.months_left, Decimal::ZERO);
        assert_eq!(pace.shortfall, Some(Money::from(6_000)));
        assert_eq!(pace.needed_monthly, None);
    }

    #[test]
    fn a_target_already_held_is_reached_whatever_the_date() {
        let (mut ledger, g) = dated("2020-01-01");
        ledger.buckets[0].current_total = Money::from(9_000);
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::Reached);
        assert_eq!(pace.shortfall, None);
    }

    #[test]
    fn a_dated_goal_with_no_bucket_says_so_rather_than_projecting_nothing() {
        let (ledger, mut g) = dated("2027-01-01");
        g.bucket_id.clear();
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::NotLinked);
    }

    #[test]
    fn a_bucket_nothing_feeds_is_behind_with_nothing_going_in() {
        let (mut ledger, g) = dated("2027-01-01");
        ledger.budget.clear();
        let pace = goal_pace(&ledger, &g, day("2026-01-01")).unwrap();
        assert_eq!(pace.status, PaceStatus::Behind);
        assert_eq!(pace.going_in, None);
        assert_eq!(pace.shortfall, Some(Money::from(6_000)));
    }

    #[test]
    fn the_nearest_to_done_comes_first_and_untargeted_goals_last() {
        let mut ledger = oracle();
        let mut far = goal("k1", Some(1_000_000));
        far.name = "Far".into();
        let mut done = goal("kR", Some(10));
        done.name = "Done".into();
        let mut loose_b = goal("k1", None);
        loose_b.name = "B loose".into();
        let mut loose_a = goal("", None);
        loose_a.name = "A loose".into();
        ledger.goals = vec![loose_b, far, loose_a, done];
        let names: Vec<_> = goals_in_order(&ledger)
            .iter()
            .map(|g| g.name.as_str())
            .collect();
        assert_eq!(names, ["Done", "Far", "A loose", "B loose"]);
    }
}
