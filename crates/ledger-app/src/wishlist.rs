//! The wishlist: what is wanted but not committed to, when each could be
//! bought, and what became of the ones that left.

use crate::commands::{Answer, CommandError, shown};
use crate::state::AppState;
use crate::views::amount;
use ledger_domain::records::Wish;
use ledger_domain::text::{valid_id, web_link};
use ledger_domain::{Ledger, Money};
use ledger_math::planning::{Day, months_between};
use ledger_math::wishes::{When, wish_outlooks, wishes_in_order};
use rust_decimal::prelude::ToPrimitive;
use serde::Serialize;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WhenView {
    /// "no-price", "no-bucket", "now", "on", "not-fed" or "out-of-reach".
    pub status: &'static str,
    /// `yyyy-mm-dd` with "on", else empty.
    pub date: String,
    /// Months to that date, to one decimal place; zero otherwise.
    pub months: f64,
}

/// A wish still on the list, most wanted first.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WishView {
    pub id: String,
    pub name: String,
    pub price: Option<String>,
    pub link: String,
    pub priority: String,
    pub bucket_id: String,
    /// Empty when it is on no bucket, or on one since deleted.
    pub bucket_name: String,
    pub notes: String,
    pub added_on: String,
    /// Whole days on the list. None when it does not say since when.
    pub days_listed: Option<i64>,
    /// Bought before anything else on the list.
    pub alone: WhenView,
    /// The bucket holds the price today, but planned draws need it.
    pub spoken_for: bool,
    /// The wishes on the same bucket that come first, by name.
    pub ahead: Vec<String>,
    /// Bought after those.
    pub in_turn: WhenView,
}

/// A wish that left the list.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClosedWishView {
    pub id: String,
    pub name: String,
    pub price: Option<String>,
    /// "bought", "goal", "planned" or "dropped".
    pub status: String,
    pub closed_on: String,
    pub paid: Option<String>,
    /// Whole days it was on the list.
    pub days_listed: Option<i64>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WishlistView {
    pub wishes: Vec<WishView>,
    /// Newest first.
    pub closed: Vec<ClosedWishView>,
    /// What the priced wishes come to.
    pub total: String,
    pub priced: usize,
    /// How many could be bought today, one after another in their order.
    pub covered_now: usize,
}

fn when_view(when: When, today: Day) -> WhenView {
    let bare = |status| WhenView {
        status,
        date: String::new(),
        months: 0.0,
    };
    match when {
        When::NoPrice => bare("no-price"),
        When::NoBucket => bare("no-bucket"),
        When::Now => bare("now"),
        When::NotFed => bare("not-fed"),
        When::OutOfReach => bare("out-of-reach"),
        When::On(day) => WhenView {
            status: "on",
            date: day.iso(),
            months: months_between(today, day)
                .round_dp(1)
                .to_f64()
                .unwrap_or(0.0),
        },
    }
}

/// Whole days between two stored dates, never below zero: a clock behind
/// another machine's is not time not yet spent.
fn days(from: &str, to: Option<Day>) -> Option<i64> {
    Some(Day::parse(from)?.days_until(to?).max(0))
}

/// `today` is the person's own calendar day, as Planning takes it.
pub async fn wishlist(state: &AppState, today: String) -> Answer<WishlistView> {
    let Some(today) = Day::parse(&today) else {
        return Err(CommandError::Message("dates must be yyyy-mm-dd".into()));
    };
    Ok(wishlist_of(&shown(state).await?.ledger, today))
}

pub fn wishlist_of(doc: &Ledger, today: Day) -> WishlistView {
    let wishes: Vec<WishView> = wishes_in_order(doc)
        .into_iter()
        .zip(wish_outlooks(doc, today))
        .map(|(w, outlook)| WishView {
            id: w.id.clone(),
            name: w.name.clone(),
            price: w.price.map(amount),
            link: w.link.clone(),
            priority: w.priority.clone(),
            bucket_id: w.bucket_id.clone(),
            bucket_name: doc
                .bucket(&w.bucket_id)
                .map(|b| b.name.clone())
                .unwrap_or_default(),
            notes: w.notes.clone(),
            added_on: w.added_on.clone(),
            days_listed: days(&w.added_on, Some(today)),
            alone: when_view(outlook.alone, today),
            spoken_for: outlook.spoken_for,
            ahead: outlook.ahead,
            in_turn: when_view(outlook.in_turn, today),
        })
        .collect();

    let mut gone: Vec<&Wish> = doc.wishes.iter().filter(|w| !w.status.is_empty()).collect();
    gone.sort_by(|a, b| {
        b.closed_on
            .cmp(&a.closed_on)
            .then_with(|| a.name.cmp(&b.name))
    });

    let prices: Vec<Money> = doc
        .wishes
        .iter()
        .filter(|w| w.status.is_empty())
        .filter_map(|w| w.price)
        .collect();
    WishlistView {
        covered_now: wishes.iter().filter(|w| w.in_turn.status == "now").count(),
        total: amount(prices.iter().copied().sum()),
        priced: prices.len(),
        closed: gone
            .into_iter()
            .map(|w| ClosedWishView {
                id: w.id.clone(),
                name: w.name.clone(),
                price: w.price.map(amount),
                status: w.status.clone(),
                closed_on: w.closed_on.clone(),
                paid: w.paid.map(amount),
                days_listed: days(&w.added_on, Day::parse(&w.closed_on)),
            })
            .collect(),
        wishes,
    }
}

/// Opens a wish's page in the person's own browser. Takes the wish, not an
/// address, so the window can open only what the ledger holds; cleaned again
/// here, since a ledger can be written by something other than this app.
pub async fn wish_open(state: &AppState, id: String) -> Answer<bool> {
    let doc = shown(state).await?.ledger;
    let wanted = valid_id(&id);
    let link = doc
        .wishes
        .iter()
        .find(|w| w.id == wanted)
        .map(|w| web_link(&w.link))
        .filter(|link| !link.is_empty())
        .ok_or_else(|| CommandError::Message("that wish has no page to open".into()))?;
    if crate::bank::open_in_browser(&link) {
        Ok(true)
    } else {
        Err(CommandError::Message(format!(
            "could not open a browser; the page is {link}"
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_domain::records::Bucket;

    fn wish(name: &str, price: Option<i64>, status: &str) -> Wish {
        Wish {
            id: name.into(),
            name: name.into(),
            price: price.map(Money::from),
            priority: "medium".into(),
            bucket_id: "fun".into(),
            added_on: "2026-11-01".into(),
            status: status.into(),
            closed_on: if status.is_empty() { "" } else { "2026-11-11" }.into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_totals_count_only_what_is_on_the_list_and_can_be_bought_together() {
        let mut doc = Ledger::default();
        doc.buckets.push(Bucket {
            id: "fun".into(),
            name: "Fun".into(),
            current_total: Money::from(100),
            ..Default::default()
        });
        doc.wishes = vec![
            wish("a", Some(80), ""),
            wish("b", Some(80), ""),
            wish("c", None, ""),
            wish("d", Some(5), "dropped"),
        ];
        let v = wishlist_of(&doc, Day::parse("2026-12-01").unwrap());
        assert_eq!(v.total, "160.00");
        assert_eq!(v.priced, 2);
        // Either is covered alone; the 100 buys only one of them.
        assert_eq!(v.wishes[1].alone.status, "now");
        assert_eq!(v.covered_now, 1);
        assert_eq!(v.wishes[0].days_listed, Some(30));
        assert_eq!(v.closed.len(), 1);
        assert_eq!(v.closed[0].days_listed, Some(10));
    }

    #[test]
    fn wishes_leave_the_goals_and_their_totals_alone() {
        let doc = Ledger {
            wishes: vec![wish("a", Some(8_000), "")],
            ..Default::default()
        };
        let totals = ledger_math::goal_totals(&doc);
        assert_eq!(totals.with_target, 0);
        assert_eq!(totals.percent, None);
    }
}
