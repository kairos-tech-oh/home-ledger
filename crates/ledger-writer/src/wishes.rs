//! The ways a wish leaves the list by becoming something else: a goal, a
//! planned draw, or a purchase. Dropping one, and putting one back, are
//! ordinary edits of its status.
//!
//! Each is one edit, so a wish never leaves the list without what it became,
//! nor the other way round. What it becomes takes the wish's own id: a queued
//! edit replayed onto the source of truth makes the same record there, and a
//! wish put back on the list cannot make a second one.

use crate::{WriteError, Writer, clean, reconcile, store, today};
use ledger_domain::records::{AuditChange, AuditEntry, Goal, PlannedExpense, Wish, caps};
use ledger_domain::text::valid_id;
use ledger_domain::{Ledger, Money};

fn refuse<T>(message: impl Into<String>) -> Result<T, WriteError> {
    Err(WriteError::Refused(message.into()))
}

/// Cleaned for storing by hand. A link that is not a web page is refused
/// rather than dropped, since the person typed it to keep it.
pub(crate) fn prepare(record: Wish, keep: &str) -> Result<Wish, WriteError> {
    let linked = !record.link.trim().is_empty();
    let mut record = clean::wish(record, keep)?;
    if linked && record.link.is_empty() {
        return refuse("that link is not a web address; paste the page's https address");
    }
    if record.added_on.is_empty() {
        record.added_on = today();
    }
    if !record.status.is_empty() && record.closed_on.is_empty() {
        record.closed_on = today();
    }
    Ok(record)
}

/// The wish, if it is still on the list.
fn open_wish(ledger: &Ledger, id: &str) -> Result<(usize, Wish), WriteError> {
    let wanted = valid_id(id);
    let Some(at) = ledger.wishes.iter().position(|w| w.id == wanted) else {
        return Err(WriteError::Missing("no such wish".into()));
    };
    let wish = ledger.wishes[at].clone();
    if !wish.status.is_empty() {
        return refuse(format!(
            "{} is no longer on the list; put it back first",
            wish.name
        ));
    }
    Ok((at, wish))
}

fn close(wish: &mut Wish, status: &str, on: &str) {
    wish.status = status.into();
    let on = clean::real_day(on);
    wish.closed_on = if on.is_empty() { today() } else { on };
}

fn left_as(status: &str) -> AuditChange {
    AuditChange {
        field: "status".into(),
        from: String::new(),
        to: status.into(),
    }
}

impl Writer {
    pub(crate) fn wish_goal(
        &self,
        ledger: &mut Ledger,
        id: &str,
        on: &str,
    ) -> Result<AuditEntry, WriteError> {
        let (at, wish) = open_wish(ledger, id)?;
        if ledger.goals.iter().any(|g| g.id == wish.id) {
            return refuse(format!("{} already has a goal", wish.name));
        }
        if ledger.goals.len() >= caps::GOALS {
            return refuse("no room for another goal");
        }
        let goal = clean::goal(
            Goal {
                name: wish.name.clone(),
                bucket_id: wish.bucket_id.clone(),
                target_amount: wish.price,
                notes: wish.notes.clone(),
                ..Default::default()
            },
            &wish.id,
        )?;
        store(&mut ledger.goals, goal, |g| &g.id)?;
        close(&mut ledger.wishes[at], "goal", on);
        Ok(self.finish(
            AuditEntry {
                action: "Create".into(),
                subject: "goal from a wish".into(),
                name: wish.name,
                changes: vec![left_as("goal")],
                ..Default::default()
            },
            "wish-goal",
        ))
    }

    pub(crate) fn wish_draw(
        &self,
        ledger: &mut Ledger,
        id: &str,
        budget_id: &str,
        date: &str,
        on: &str,
    ) -> Result<AuditEntry, WriteError> {
        let (at, wish) = open_wish(ledger, id)?;
        let Some(price) = wish.price else {
            return refuse(format!("give {} a price before planning it", wish.name));
        };
        let date = clean::real_day(date);
        if date.is_empty() {
            return refuse("choose the day the money leaves");
        }
        if ledger
            .budget
            .iter()
            .flat_map(|item| &item.expenses)
            .any(|e| e.id == wish.id)
        {
            return refuse(format!("{} already has a planned draw", wish.name));
        }
        let line = valid_id(budget_id);
        let Some(item) = ledger.budget.iter_mut().find(|b| b.id == line) else {
            return Err(WriteError::Missing("no such budget line".into()));
        };
        if item.expenses.len() >= caps::EXPENSES {
            return refuse(format!(
                "no room for another planned draw under {}",
                item.name
            ));
        }
        let Some(draw) = clean::expense(PlannedExpense {
            id: wish.id.clone(),
            name: wish.name.clone(),
            amount: price,
            account_id: item.account_id.clone(),
            draw_date: date.clone(),
            notes: wish.notes.clone(),
            ..Default::default()
        }) else {
            return refuse("planned draw needs a name");
        };
        item.expenses.push(draw);
        let name = format!("{} · {}", wish.name, item.name);
        close(&mut ledger.wishes[at], "planned", on);
        Ok(self.finish(
            AuditEntry {
                action: "Create".into(),
                subject: "planned draw from a wish".into(),
                name,
                amount: Some(price),
                changes: vec![
                    left_as("planned"),
                    AuditChange {
                        field: "drawDate".into(),
                        from: String::new(),
                        to: date,
                    },
                ],
                ..Default::default()
            },
            "wish-draw",
        ))
    }

    pub(crate) fn wish_buy(
        &self,
        ledger: &mut Ledger,
        id: &str,
        paid: Option<Money>,
        bucket_id: &str,
        cover: Option<&reconcile::Cover>,
        on: &str,
    ) -> Result<AuditEntry, WriteError> {
        let (at, wish) = open_wish(ledger, id)?;
        let paid = paid.map(|p| Money::new(p.inner().abs()));
        let entry = if bucket_id.is_empty() {
            self.finish(
                AuditEntry {
                    action: "Buy".into(),
                    subject: "wish".into(),
                    name: wish.name,
                    amount: paid.map(|p| -p),
                    changes: vec![left_as("bought")],
                    ..Default::default()
                },
                "wish-buy",
            )
        } else {
            let Some(paid) = paid.filter(|p| !p.is_zero()) else {
                return refuse("say what it cost to take it out of a bucket");
            };
            // Kept as the spend it is, so the bucket's own activity shows it.
            let mut entry = self.spend(ledger, bucket_id, paid, &wish.name, cover)?;
            entry.changes.push(left_as("bought"));
            entry
        };
        let stored = &mut ledger.wishes[at];
        stored.paid = paid;
        close(stored, "bought", on);
        Ok(entry)
    }
}

#[cfg(test)]
mod tests {
    use crate::{Op, WriteError, Writer, undo};
    use ledger_domain::records::{AuditEntry, caps};
    use ledger_domain::{Ledger, Money};
    use serde_json::{Value, json};

    fn apply(ledger: &mut Ledger, op: Value) -> Result<AuditEntry, WriteError> {
        let op: Op = serde_json::from_value(op).expect("an edit");
        Writer::new("test").apply(ledger, &op)
    }

    fn set(ledger: &mut Ledger, kind: &str, record: Value) -> Result<AuditEntry, WriteError> {
        apply(
            ledger,
            json!({ "op": "set", "kind": kind, "record": record }),
        )
    }

    /// A savings account keeping one bucket with 500, a line feeding it, and
    /// a 200 wish on it. Returns the ledger and the wish's, bucket's and
    /// line's ids.
    fn household() -> (Ledger, String, String, String) {
        let mut l = Ledger::default();
        set(
            &mut l,
            "account",
            json!({ "name": "Savings", "type": "savings" }),
        )
        .unwrap();
        let account = l.accounts[0].id.clone();
        set(
            &mut l,
            "bucket",
            json!({ "name": "Fun", "currentTotal": 500, "linkedAccountId": account }),
        )
        .unwrap();
        let bucket = l.buckets[0].id.clone();
        set(
            &mut l,
            "budget",
            json!({ "name": "Fun money", "monthlyAmount": 100, "bucketId": bucket, "accountId": account }),
        )
        .unwrap();
        let line = l.budget[0].id.clone();
        set(
            &mut l,
            "wish",
            json!({ "name": "Headphones", "price": 200, "bucketId": bucket, "notes": "the blue ones",
                    "link": "shop.example/h", "priority": "high", "addedOn": "2026-10-01" }),
        )
        .unwrap();
        let wish = l.wishes[0].id.clone();
        (l, wish, bucket, line)
    }

    fn json_of(ledger: &Ledger) -> Value {
        serde_json::to_value(ledger).unwrap()
    }

    #[test]
    fn a_wish_is_cleaned_like_any_other_record() {
        let mut l = Ledger::default();
        set(
            &mut l,
            "wish",
            json!({ "name": "  Desk ", "price": -99.999, "priority": "urgent", "status": "lost",
                    "closedOn": "2026-01-01", "paid": 5, "addedOn": "2026-02-30" }),
        )
        .unwrap();
        let w = &l.wishes[0];
        assert_eq!(w.name, "Desk");
        assert_eq!(w.price, Some(Money::from(100)));
        assert_eq!(w.priority, "medium");
        assert_eq!((w.status.as_str(), w.closed_on.as_str()), ("", ""));
        assert_eq!(w.paid, None);
        assert_eq!(w.added_on, crate::today(), "a wish always has a first day");
        assert!(set(&mut l, "wish", json!({ "name": " " })).is_err());
    }

    #[test]
    fn a_link_that_is_not_a_web_page_is_refused_and_nothing_changes() {
        let (mut l, wish, ..) = household();
        assert_eq!(l.wishes[0].link, "https://shop.example/h");
        let before = json_of(&l);
        let refused = apply(
            &mut l,
            json!({ "op": "set", "kind": "wish", "id": wish, "record": { "link": "file:///etc/passwd" } }),
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
        assert_eq!(json_of(&l), before);
    }

    #[test]
    fn a_wish_made_a_goal_leaves_the_list_and_keeps_what_it_said() {
        let (mut l, wish, bucket, _) = household();
        let op = json!({ "op": "wish-goal", "id": wish, "on": "2026-12-01" });
        let mut elsewhere = l.clone();
        apply(&mut l, op.clone()).unwrap();
        let goal = &l.goals[0];
        assert_eq!(goal.name, "Headphones");
        assert_eq!(goal.target_amount, Some(Money::from(200)));
        assert_eq!(goal.bucket_id, bucket);
        assert_eq!(goal.notes, "the blue ones");
        assert_eq!(l.wishes[0].status, "goal");
        assert_eq!(l.wishes[0].closed_on, "2026-12-01");

        // Replayed on another copy, it is the same edit to the byte.
        apply(&mut elsewhere, op.clone()).unwrap();
        assert_eq!(json_of(&elsewhere), json_of(&l));

        // Put back, it cannot make a second goal while the first stands.
        assert!(apply(&mut l, op.clone()).is_err());
        apply(
            &mut l,
            json!({ "op": "set", "kind": "wish", "id": wish, "record": { "status": "" } }),
        )
        .unwrap();
        assert_eq!(l.wishes[0].closed_on, "");
        assert!(apply(&mut l, op).is_err());
        assert_eq!(l.goals.len(), 1);
    }

    #[test]
    fn a_wish_planned_becomes_a_one_time_draw_under_the_line() {
        let (mut l, wish, _, line) = household();
        let plan =
            |date: &str| json!({ "op": "wish-draw", "id": wish, "budgetId": line, "date": date });
        let before = json_of(&l);
        assert!(apply(&mut l, plan("2027-02-30")).is_err());
        assert_eq!(json_of(&l), before);

        apply(&mut l, plan("2027-03-01")).unwrap();
        let draw = &l.budget[0].expenses[0];
        assert_eq!(draw.name, "Headphones");
        assert_eq!(draw.amount, Money::from(200));
        assert_eq!(draw.draw_date, "2027-03-01");
        assert!(!draw.recurring);
        assert_eq!(draw.id, wish);
        assert_eq!(l.wishes[0].status, "planned");
    }

    #[test]
    fn a_wish_with_no_price_cannot_be_planned() {
        let (mut l, wish, _, line) = household();
        apply(
            &mut l,
            json!({ "op": "set", "kind": "wish", "id": wish, "record": { "price": null } }),
        )
        .unwrap();
        assert!(
            apply(
                &mut l,
                json!({ "op": "wish-draw", "id": wish, "budgetId": line, "date": "2027-03-01" }),
            )
            .is_err()
        );
        assert!(l.budget[0].expenses.is_empty());
    }

    #[test]
    fn a_wish_bought_from_a_bucket_is_a_spend_from_it_and_its_account() {
        let (mut l, wish, bucket, _) = household();
        let entry = apply(
            &mut l,
            json!({ "op": "wish-buy", "id": wish, "paid": 180, "bucketId": bucket }),
        )
        .unwrap();
        assert_eq!(entry.op, "bucket-spend");
        assert_eq!(entry.name, "Headphones");
        assert_eq!(l.buckets[0].current_total, Money::from(320));
        assert_eq!(l.accounts[0].total, Some(Money::from(320)));
        assert_eq!(l.wishes[0].status, "bought");
        assert_eq!(l.wishes[0].paid, Some(Money::from(180)));
    }

    #[test]
    fn a_wish_bought_from_no_bucket_moves_no_money() {
        let (mut l, wish, ..) = household();
        apply(&mut l, json!({ "op": "wish-buy", "id": wish, "paid": 180 })).unwrap();
        assert_eq!(l.buckets[0].current_total, Money::from(500));
        assert_eq!(l.accounts[0].total, Some(Money::from(500)));
        assert_eq!(l.wishes[0].status, "bought");
    }

    #[test]
    fn a_purchase_its_bucket_cannot_pay_changes_nothing_until_it_is_covered() {
        let (mut l, wish, bucket, _) = household();
        let before = json_of(&l);
        for op in [
            json!({ "op": "wish-buy", "id": wish, "paid": 900, "bucketId": bucket }),
            json!({ "op": "wish-buy", "id": wish, "bucketId": bucket }),
        ] {
            assert!(matches!(apply(&mut l, op), Err(WriteError::Refused(_))));
            assert_eq!(json_of(&l), before);
        }
        apply(
            &mut l,
            json!({ "op": "wish-buy", "id": wish, "paid": 900, "bucketId": bucket,
                    "cover": { "how": "everyday" } }),
        )
        .unwrap();
        assert_eq!(l.buckets[0].current_total, Money::ZERO);
        assert_eq!(l.wishes[0].paid, Some(Money::from(900)));
    }

    #[test]
    fn dropping_a_wish_is_undone_from_the_history() {
        let (mut l, wish, ..) = household();
        let before = json_of(&l);
        let dropped = apply(
            &mut l,
            json!({ "op": "set", "kind": "wish", "id": wish,
                    "record": { "status": "dropped", "closedOn": "2026-12-01" } }),
        )
        .unwrap();
        assert_eq!(l.wishes[0].status, "dropped");
        let back = dropped.undo.expect("can be undone");
        undo::check(&l, &back).unwrap();
        apply(&mut l, back.op).unwrap();
        assert_eq!(json_of(&l), before);
    }

    #[test]
    fn deleting_a_bucket_leaves_its_wishes_pointing_at_nothing() {
        let (mut l, _, bucket, _) = household();
        apply(
            &mut l,
            json!({ "op": "bucket-total", "id": bucket, "amount": 0 }),
        )
        .unwrap();
        apply(
            &mut l,
            json!({ "op": "delete", "kind": "bucket", "id": bucket }),
        )
        .unwrap();
        assert_eq!(l.wishes[0].bucket_id, "");
    }

    #[test]
    fn the_list_and_the_goals_each_stop_at_their_cap() {
        let (mut l, wish, ..) = household();
        for n in 0..caps::GOALS {
            set(&mut l, "goal", json!({ "name": format!("Goal {n}") })).unwrap();
        }
        assert!(apply(&mut l, json!({ "op": "wish-goal", "id": wish })).is_err());
        assert_eq!(l.wishes[0].status, "");
        for n in 1..caps::WISHES {
            set(&mut l, "wish", json!({ "name": format!("Wish {n}") })).unwrap();
        }
        assert!(set(&mut l, "wish", json!({ "name": "One more" })).is_err());
    }

    #[test]
    fn an_import_brings_the_wishes_in_cleaned() {
        let (l, ..) = household();
        let mut raw = json_of(&l);
        raw["wishes"][0]["link"] = json!("javascript:alert(1)");
        raw["wishes"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "name": "" }));
        let got = crate::import::read(raw.to_string().as_bytes()).unwrap();
        assert_eq!(got.report.wishes, 1);
        assert_eq!(got.ledger.wishes[0].link, "");
        assert_eq!(got.ledger.wishes[0].name, "Headphones");
        assert_eq!(got.report.skipped.len(), 1);
    }
}
