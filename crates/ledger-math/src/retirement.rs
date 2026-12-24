//! What goes into a retirement account year by year: your own contribution,
//! growing with each raise, a share of a yearly bonus, and what the employer
//! adds as a match on yours and as a base share of pay.
//!
//! Every figure is held at full precision; only what is shown or stored is
//! rounded to cents.

use ledger_domain::Money;
use ledger_domain::records::Retirement;
use rust_decimal::Decimal;

/// Money paid in once, split by who paid it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Paid {
    pub you: Decimal,
    pub employer: Decimal,
}

impl Paid {
    pub fn total(self) -> Decimal {
        self.you + self.employer
    }
}

impl std::ops::Add for Paid {
    type Output = Paid;
    fn add(self, other: Paid) -> Paid {
        Paid {
            you: self.you + other.you,
            employer: self.employer + other.employer,
        }
    }
}

impl std::ops::AddAssign for Paid {
    fn add_assign(&mut self, other: Paid) {
        *self = *self + other;
    }
}

/// One account's terms, read from its schedule, with every percent turned
/// into a fraction.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Terms {
    /// What you put in a month now: typed on the account plus what the budget
    /// sends it.
    pub you_monthly: Decimal,
    pub salary: Option<Decimal>,
    raise: Decimal,
    bonus: Decimal,
    match_rate: Decimal,
    match_limit: Option<Decimal>,
    base_rate: Decimal,
    base_cap: Option<Decimal>,
    base_yearly: Decimal,
}

fn fraction(percent: Option<Money>) -> Decimal {
    percent
        .map(|p| p.inner() / Decimal::ONE_HUNDRED)
        .unwrap_or_default()
}

impl Terms {
    /// `you_monthly` is what you put in a month now, however it gets there.
    pub fn of(plan: Option<&Retirement>, you_monthly: Money) -> Terms {
        let Some(plan) = plan else {
            return Terms {
                you_monthly: you_monthly.inner(),
                ..Terms::default()
            };
        };
        Terms {
            you_monthly: you_monthly.inner(),
            salary: plan.salary.map(Money::inner),
            raise: fraction(plan.raise_percent),
            bonus: fraction(plan.bonus_percent),
            match_rate: fraction(plan.match_percent),
            match_limit: plan
                .match_limit_percent
                .map(|p| p.inner() / Decimal::ONE_HUNDRED),
            base_rate: fraction(plan.base_percent),
            base_cap: plan.base_salary_cap.map(Money::inner),
            base_yearly: plan.base_yearly.map(Money::inner).unwrap_or_default(),
        }
    }

    /// How much pay and contributions have grown by `year` (0 is this year).
    fn growth(&self, year: u32) -> Decimal {
        let step = Decimal::ONE + self.raise;
        (0..year).fold(Decimal::ONE, |g, _| g * step)
    }

    /// The match on `you` out of `pay`: the employer's rate on what you put
    /// in, counting only up to the limit's share of that pay.
    fn matched(&self, you: Decimal, pay: Option<Decimal>) -> Decimal {
        let counted = match (self.match_limit, pay) {
            (Some(limit), Some(pay)) => you.min(limit * pay),
            _ => you,
        };
        counted * self.match_rate
    }

    /// An ordinary month in `year`, with no bonus in it.
    pub fn month(&self, year: u32) -> Paid {
        let g = self.growth(year);
        let you = self.you_monthly * g;
        let pay = self.salary.map(|s| s * g / Decimal::from(12));
        let base = self
            .salary
            .map(|s| {
                let counted = self.base_cap.map_or(s * g, |cap| (s * g).min(cap));
                counted * self.base_rate / Decimal::from(12)
            })
            .unwrap_or_default();
        Paid {
            you,
            employer: self.matched(you, pay) + base + self.base_yearly / Decimal::from(12),
        }
    }

    /// The bonus paid once in `year`: you put in the same share of it as of
    /// your pay, the employer matches that, and its base share counts the
    /// bonus only as far as the pay cap leaves room.
    pub fn bonus(&self, year: u32) -> Paid {
        let Some(salary) = self.salary.filter(|s| !s.is_zero()) else {
            return Paid::default();
        };
        if self.bonus.is_zero() {
            return Paid::default();
        }
        let pay = salary * self.growth(year);
        let bonus = pay * self.bonus;
        // Both grow by the same raise, so this share holds every year.
        let share = self.you_monthly * Decimal::from(12) / salary;
        let you = bonus * share;
        let room = self
            .base_cap
            .map_or(bonus, |cap| (cap - pay).max(Decimal::ZERO).min(bonus));
        Paid {
            you,
            employer: self.matched(you, Some(bonus)) + room * self.base_rate,
        }
    }

    /// What goes in during month `month` of a projection, counted from 1: an
    /// ordinary month, plus the bonus in the last month of each year.
    pub fn in_month(&self, month: u32) -> Paid {
        let year = month.saturating_sub(1) / 12;
        let mut paid = self.month(year);
        if month > 0 && month.is_multiple_of(12) {
            paid += self.bonus(year);
        }
        paid
    }

    /// What the employer adds in a year now, bonus included.
    pub fn employer_yearly(&self) -> Decimal {
        self.month(0).employer * Decimal::from(12) + self.bonus(0).employer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    fn plan(f: impl FnOnce(&mut Retirement)) -> Retirement {
        let mut p = Retirement::default();
        f(&mut p);
        p
    }

    fn cents(d: Decimal) -> Money {
        Money::new(d)
    }

    #[test]
    fn no_plan_is_your_contribution_alone_and_flat() {
        let terms = Terms::of(None, Money::from(500));
        assert_eq!(
            terms.in_month(1),
            Paid {
                you: dec!(500),
                employer: dec!(0)
            }
        );
        assert_eq!(
            terms.in_month(240),
            Paid {
                you: dec!(500),
                employer: dec!(0)
            }
        );
    }

    // The example this was built from: 5% matched, and 3% of pay on top
    // counting pay up to 100,000.
    #[test]
    fn a_full_match_and_a_capped_base_share() {
        let p = plan(|p| {
            p.salary = Some(Money::from(120_000));
            p.match_percent = Some(Money::from(100));
            p.match_limit_percent = Some(Money::from(5));
            p.base_percent = Some(Money::from(3));
            p.base_salary_cap = Some(Money::from(100_000));
        });
        // 6% of 120,000 is 600 a month; only 5% of pay (500) is matched.
        let month = Terms::of(Some(&p), Money::from(600)).month(0);
        assert_eq!(cents(month.you), Money::from(600));
        assert_eq!(cents(month.employer), Money::from(500 + 250));
        assert_eq!(
            cents(Terms::of(Some(&p), Money::from(600)).employer_yearly()),
            Money::from(9_000)
        );

        // Putting in less than the limit is matched in full.
        let low = Terms::of(Some(&p), Money::from(300)).month(0);
        assert_eq!(cents(low.employer), Money::from(300 + 250));
    }

    #[test]
    fn a_partial_match_with_no_salary_matches_everything_put_in() {
        let p = plan(|p| {
            p.match_percent = Some(Money::from(50));
            p.match_limit_percent = Some(Money::from(6));
        });
        let month = Terms::of(Some(&p), Money::from(400)).month(0);
        assert_eq!(cents(month.employer), Money::from(200));
    }

    #[test]
    fn a_raise_grows_pay_and_contribution_but_not_the_cap() {
        let p = plan(|p| {
            p.salary = Some(Money::from(96_000));
            p.raise_percent = Some(Money::from(5));
            p.base_percent = Some(Money::from(3));
            p.base_salary_cap = Some(Money::from(100_000));
            p.base_yearly = Some(Money::from(1_200));
        });
        let terms = Terms::of(Some(&p), Money::from(400));
        // Year 0: 96,000 counted, plus 100 a month flat.
        assert_eq!(cents(terms.month(0).employer), Money::from(240 + 100));
        // Year 1: pay is 100,800, counted only to 100,000.
        let next = terms.month(1);
        assert_eq!(cents(next.you), Money::from(420));
        assert_eq!(cents(next.employer), Money::from(250 + 100));
        // The raise lands at the start of each year after the first twelve months.
        assert_eq!(terms.in_month(12).you, dec!(400));
        assert_eq!(terms.in_month(13).you, dec!(420));
    }

    #[test]
    fn the_bonus_is_paid_once_a_year_and_contributed_to_at_the_same_rate() {
        let p = plan(|p| {
            p.salary = Some(Money::from(80_000));
            p.bonus_percent = Some(Money::from(10));
            p.match_percent = Some(Money::from(100));
            p.match_limit_percent = Some(Money::from(4));
            p.base_percent = Some(Money::from(3));
            p.base_salary_cap = Some(Money::from(84_000));
        });
        // 6% of pay: 400 a month of 80,000.
        let terms = Terms::of(Some(&p), Money::from(400));
        let bonus = terms.bonus(0);
        // A bonus of 8,000: 6% of it is 480, matched to 4% (320); the base
        // share counts only the 4,000 left under the cap.
        assert_eq!(cents(bonus.you), Money::from(480));
        assert_eq!(cents(bonus.employer), Money::from(320 + 120));
        assert_eq!(terms.in_month(11), terms.month(0));
        assert_eq!(terms.in_month(12), terms.month(0) + bonus);
    }

    #[test]
    fn a_bonus_without_a_salary_is_nothing() {
        let p = plan(|p| p.bonus_percent = Some(Money::from(10)));
        assert_eq!(
            Terms::of(Some(&p), Money::from(400)).bonus(0),
            Paid::default()
        );
    }
}
