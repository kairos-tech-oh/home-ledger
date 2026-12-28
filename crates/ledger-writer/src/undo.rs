//! Taking a change back.
//!
//! The audit entry for a change is a short summary, not the record, so it
//! cannot undo anything by itself. A change that can be reversed exactly also
//! carries the edit that reverses it, worked out while the record it was
//! made to is still in hand, and a fingerprint of what the change left. The
//! reversing edit is applied like any other, so it is checked, synced and
//! recorded in the history the same way.
//!
//! Which changes carry one: creating, updating and deleting a record, and
//! money put into, taken out of or moved between buckets. Settling a
//! statement has an undo of its own; the rest (prices, trades, templates put
//! back, layout) do not carry one.

use crate::{Adjustment, Kind, Op, WriteError, find_json};
use ledger_domain::Ledger;
use ledger_domain::records::Undo;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// An undo bigger than this is not kept: the history is meant to stay small,
/// and a budget line with a hundred planned draws is not worth a copy.
const MAX_BYTES: usize = 16 * 1024;

/// Short and stable: the same record always gives the same text.
pub fn fingerprint(record: &Value) -> String {
    let bytes = serde_json::to_vec(record).unwrap_or_default();
    let digest = Sha256::digest(&bytes);
    digest[..12].iter().map(|b| format!("{b:02x}")).collect()
}

fn kind_name(kind: Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn kind_of(name: &str) -> Option<Kind> {
    serde_json::from_value(Value::String(name.to_string())).ok()
}

/// The record as JSON, the same way the writer reads one.
pub(crate) fn record(ledger: &Ledger, kind: Kind, id: &str) -> Option<Value> {
    match kind {
        Kind::Account => find_json(&ledger.accounts, id, |a| &a.id),
        Kind::Income => find_json(&ledger.income, id, |a| &a.id),
        Kind::Budget => find_json(&ledger.budget, id, |a| &a.id),
        Kind::Bucket => find_json(&ledger.buckets, id, |a| &a.id),
        Kind::Holding => find_json(&ledger.investments, id, |a| &a.id),
        Kind::Goal => find_json(&ledger.goals, id, |a| &a.id),
        Kind::Wish => find_json(&ledger.wishes, id, |a| &a.id),
        Kind::Template => find_json(&ledger.templates, id, |a| &a.id),
    }
}

fn op_value(op: &Op) -> Value {
    serde_json::to_value(op).unwrap_or(Value::Null)
}

/// Undoing a create deletes what it made.
pub(crate) fn of_create(kind: Kind, id: &str) -> Undo {
    Undo {
        op: op_value(&Op::Delete {
            kind,
            id: id.to_string(),
        }),
        kind: kind_name(kind),
        id: id.to_string(),
        after: String::new(),
    }
}

/// Undoing an update puts every field back as it was. A set merges, so a
/// field the update added is sent empty, or it would survive the undo.
pub(crate) fn of_update(kind: Kind, id: &str, before: &Value, after: &Value) -> Undo {
    let mut record = before.as_object().cloned().unwrap_or_default();
    if let Some(added) = after.as_object() {
        for (key, value) in added {
            if !record.contains_key(key) {
                record.insert(key.clone(), empty_like(value));
            }
        }
    }
    Undo {
        op: op_value(&Op::Set {
            kind,
            id: id.to_string(),
            record: Value::Object(record),
        }),
        kind: kind_name(kind),
        id: id.to_string(),
        after: String::new(),
    }
}

/// Undoing a delete makes the record again, under its own id.
pub(crate) fn of_delete(kind: Kind, id: &str, before: Value) -> Undo {
    Undo {
        op: op_value(&Op::Set {
            kind,
            id: id.to_string(),
            record: before,
        }),
        kind: kind_name(kind),
        id: id.to_string(),
        after: String::new(),
    }
}

/// Money moves are undone by moving it back. They add up whatever else
/// happened since, so they name no record and carry no fingerprint.
pub(crate) fn of_money(op: &Op) -> Option<Undo> {
    let back = |rows: &[Adjustment]| -> Vec<Adjustment> {
        rows.iter()
            .map(|row| Adjustment {
                id: row.id.clone(),
                delta: -row.delta,
            })
            .collect()
    };
    let reverse = match op {
        Op::BucketAdjust { adjustments, label } => Op::BucketAdjust {
            adjustments: back(adjustments),
            label: undo_label(label),
        },
        Op::BucketDeposit { adjustments, label } => Op::BucketDeposit {
            adjustments: back(adjustments),
            label: undo_label(label),
        },
        Op::BucketMove {
            from_id,
            to_id,
            amount,
        } => Op::BucketMove {
            from_id: to_id.clone(),
            to_id: from_id.clone(),
            amount: *amount,
        },
        _ => return None,
    };
    Some(Undo {
        op: op_value(&reverse),
        ..Default::default()
    })
}

fn undo_label(label: &str) -> String {
    if label.is_empty() {
        "Undo".into()
    } else {
        format!("Undo: {label}")
    }
}

fn empty_like(value: &Value) -> Value {
    match value {
        Value::String(_) => Value::String(String::new()),
        Value::Array(_) => Value::Array(Vec::new()),
        Value::Bool(_) => Value::Bool(false),
        _ => Value::Null,
    }
}

/// Finish an undo once the change and everything it set off are applied:
/// fingerprint the record as it now stands, and drop an undo too big to keep.
pub(crate) fn seal(ledger: &Ledger, op_name: &str, mut undo: Undo) -> Option<Undo> {
    if matches!(op_name, "create" | "update")
        && let Some(kind) = kind_of(&undo.kind)
    {
        undo.after = fingerprint(&record(ledger, kind, &undo.id)?);
    }
    let size = serde_json::to_vec(&undo)
        .map(|b| b.len())
        .unwrap_or(usize::MAX);
    (size <= MAX_BYTES).then_some(undo)
}

/// Whether the undo still applies cleanly to the ledger as it is now. A
/// record changed again since would lose that later change, so it is
/// refused rather than overwritten.
pub fn check(ledger: &Ledger, undo: &Undo) -> Result<(), WriteError> {
    if undo.kind.is_empty() {
        return Ok(());
    }
    let Some(kind) = kind_of(&undo.kind) else {
        return Err(WriteError::Refused(
            "this change was made to something this version does not know".into(),
        ));
    };
    let now = record(ledger, kind, &undo.id);
    match (undo.after.is_empty(), now) {
        // Deleted, and still gone: it can come back.
        (true, None) => Ok(()),
        (true, Some(_)) => Err(WriteError::Refused(format!(
            "that {} is back already",
            kind.label()
        ))),
        (false, None) => Err(WriteError::Refused(format!(
            "that {} has been deleted since",
            kind.label()
        ))),
        (false, Some(record)) if fingerprint(&record) == undo.after => Ok(()),
        (false, Some(_)) => Err(WriteError::Refused(format!(
            "that {} has changed since; undo the later change first",
            kind.label()
        ))),
    }
}

/// Every entry some undo names. Each is closed for good: only the newest
/// step of a chain can be undone. Once an undo has itself been undone, the
/// change it took back is in force again, but through that newest step; a
/// money move undone from the original as well would come out twice.
pub fn taken_back(entries: &[&ledger_domain::records::AuditEntry]) -> Vec<String> {
    let mut out: Vec<String> = entries
        .iter()
        .filter(|e| !e.undoes.is_empty())
        .map(|e| e.undoes.clone())
        .collect();
    out.sort();
    out.dedup();
    out
}

/// The entries that have been taken back: each named by an undo that has not
/// itself been undone, so an undo of an undo puts the original back.
///
/// Worked out from what names what, not from the order: entries made within
/// the same second share a timestamp, so their order is not to be trusted.
pub fn undone(entries: &[&ledger_domain::records::AuditEntry]) -> Vec<String> {
    use std::collections::HashMap;
    // Which entries undo each one.
    let mut undoers: HashMap<&str, Vec<&str>> = HashMap::new();
    for entry in entries {
        if !entry.undoes.is_empty() {
            undoers
                .entry(entry.undoes.as_str())
                .or_default()
                .push(entry.id.as_str());
        }
    }
    fn is_undone<'a>(
        id: &'a str,
        undoers: &HashMap<&'a str, Vec<&'a str>>,
        memo: &mut HashMap<&'a str, bool>,
        depth: usize,
    ) -> bool {
        if let Some(known) = memo.get(id) {
            return *known;
        }
        // Each undo is made after what it undoes, so a chain cannot loop; the
        // depth bounds a damaged history that claims otherwise.
        let answer = depth < 64
            && undoers.get(id).is_some_and(|by| {
                by.iter()
                    .any(|undo| !is_undone(undo, undoers, memo, depth + 1))
            });
        memo.insert(id, answer);
        answer
    }
    let mut memo = HashMap::new();
    entries
        .iter()
        .filter(|e| is_undone(&e.id, &undoers, &mut memo, 0))
        .map(|e| e.id.clone())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Writer;
    use ledger_domain::Money;
    use ledger_domain::records::AuditEntry;
    use serde_json::json;

    fn writer() -> Writer {
        Writer::new("test")
    }

    fn apply(ledger: &mut Ledger, op: Value) -> AuditEntry {
        let op: Op = serde_json::from_value(op).expect("an edit");
        writer().apply(ledger, &op).expect("applied")
    }

    /// Applies an entry's undo the way the app does: checked first.
    fn take_back(ledger: &mut Ledger, entry: &AuditEntry) -> Result<AuditEntry, WriteError> {
        let undo = entry.undo.clone().expect("the change can be undone");
        check(ledger, &undo)?;
        let op: Op = serde_json::from_value(undo.op).expect("an edit");
        writer().apply(ledger, &op)
    }

    fn goal_json(ledger: &Ledger) -> Value {
        serde_json::to_value(&ledger.goals[0]).unwrap()
    }

    #[test]
    fn undoing_a_create_deletes_what_it_made() {
        let mut ledger = Ledger::default();
        let made = apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "record": { "name": "Roof" } }),
        );
        let undo = made.undo.as_ref().unwrap();
        assert_eq!(undo.kind, "goal");
        assert_eq!(undo.id, ledger.goals[0].id);
        assert!(!undo.after.is_empty());

        take_back(&mut ledger, &made).expect("undone");
        assert!(ledger.goals.is_empty());
    }

    #[test]
    fn undoing_an_update_puts_every_field_back_including_one_it_added() {
        let mut ledger = Ledger::default();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "record": { "name": "Roof", "notes": "slate" } }),
        );
        let id = ledger.goals[0].id.clone();
        let before = goal_json(&ledger);
        let changed = apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "id": id,
                    "record": { "name": "New roof", "notes": "", "targetAmount": 9000 } }),
        );
        take_back(&mut ledger, &changed).expect("undone");
        assert_eq!(goal_json(&ledger), before);
    }

    #[test]
    fn undoing_a_delete_makes_the_record_again_under_its_own_id() {
        let mut ledger = Ledger::default();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "record": { "name": "Roof", "targetAmount": 9000 } }),
        );
        let before = goal_json(&ledger);
        let id = ledger.goals[0].id.clone();
        let gone = apply(
            &mut ledger,
            json!({ "op": "delete", "kind": "goal", "id": id }),
        );
        assert!(ledger.goals.is_empty());

        take_back(&mut ledger, &gone).expect("undone");
        assert_eq!(goal_json(&ledger), before);
        // Once it is back, the delete cannot be undone a second time.
        assert!(take_back(&mut ledger, &gone).is_err());
    }

    #[test]
    fn a_record_changed_again_since_refuses_the_undo_rather_than_losing_the_later_edit() {
        let mut ledger = Ledger::default();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "record": { "name": "Roof" } }),
        );
        let id = ledger.goals[0].id.clone();
        let first = apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "id": id, "record": { "notes": "first" } }),
        );
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "goal", "id": id, "record": { "notes": "second" } }),
        );
        let refused = take_back(&mut ledger, &first).unwrap_err().to_string();
        assert!(refused.contains("changed since"), "{refused}");
        assert_eq!(ledger.goals[0].notes, "second");

        let removed = apply(
            &mut ledger,
            json!({ "op": "delete", "kind": "goal", "id": id }),
        );
        let refused = take_back(&mut ledger, &first).unwrap_err().to_string();
        assert!(refused.contains("deleted since"), "{refused}");
        assert!(removed.undo.is_some());
    }

    #[test]
    fn money_put_into_buckets_comes_back_out_of_them_and_their_account() {
        let mut ledger = Ledger::default();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "account", "record": { "name": "Savings", "type": "savings" } }),
        );
        let account = ledger.accounts[0].id.clone();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "bucket",
                    "record": { "name": "Travel", "linkedAccountId": account } }),
        );
        let bucket = ledger.buckets[0].id.clone();
        let paid = apply(
            &mut ledger,
            json!({ "op": "bucket-deposit", "label": "Payday",
                    "adjustments": [{ "id": bucket, "delta": 250 }] }),
        );
        assert_eq!(ledger.buckets[0].current_total, Money::from(250));
        assert_eq!(ledger.accounts[0].total, Some(Money::from(250)));
        assert_eq!(
            paid.undo.as_ref().unwrap().kind,
            "",
            "a money move names no record"
        );

        take_back(&mut ledger, &paid).expect("undone");
        assert_eq!(ledger.buckets[0].current_total, Money::ZERO);
        assert_eq!(ledger.accounts[0].total, Some(Money::ZERO));
    }

    #[test]
    fn a_move_between_buckets_is_undone_by_moving_it_back() {
        let mut ledger = Ledger::default();
        for name in ["A", "B"] {
            apply(
                &mut ledger,
                json!({ "op": "set", "kind": "bucket", "record": { "name": name, "currentTotal": 100 } }),
            );
        }
        let (a, b) = (ledger.buckets[0].id.clone(), ledger.buckets[1].id.clone());
        let moved = apply(
            &mut ledger,
            json!({ "op": "bucket-move", "fromId": a, "toId": b, "amount": 40 }),
        );
        take_back(&mut ledger, &moved).expect("undone");
        assert_eq!(ledger.buckets[0].current_total, Money::from(100));
        assert_eq!(ledger.buckets[1].current_total, Money::from(100));
    }

    #[test]
    fn a_create_replayed_with_the_id_it_was_given_makes_the_same_record() {
        // The outbox replays a queued edit onto the source of truth. Given
        // the id it first made, the replay makes that record, not a new one.
        let mut here = Ledger::default();
        let made = apply(
            &mut here,
            json!({ "op": "set", "kind": "goal", "record": { "name": "Roof" } }),
        );
        let id = made.undo.unwrap().id;
        let mut there = Ledger::default();
        apply(
            &mut there,
            json!({ "op": "set", "kind": "goal", "id": id, "record": { "name": "Roof" } }),
        );
        assert_eq!(there.goals[0].id, here.goals[0].id);
    }

    #[test]
    fn changes_with_no_exact_reverse_carry_no_undo() {
        let mut ledger = Ledger::default();
        let added = apply(
            &mut ledger,
            json!({ "op": "type-add", "list": "budget", "name": "Pets" }),
        );
        assert!(added.undo.is_none());
    }

    #[test]
    fn an_undo_of_an_undo_puts_the_original_back() {
        let entry = |id: &str, undoes: &str| AuditEntry {
            id: id.into(),
            undoes: undoes.into(),
            ..Default::default()
        };
        let (x, y, z) = (entry("x", ""), entry("y", "x"), entry("z", "y"));
        assert_eq!(undone(&[&y, &x]), ["x"]);
        // z took y back, so x stands again; y is the one undone. The same in
        // any order, as entries in one second can come in any order.
        assert_eq!(undone(&[&z, &y, &x]), ["y"]);
        assert_eq!(undone(&[&x, &z, &y]), ["y"]);
        // Yet x is closed: z, the newest step, is the one to undo now.
        assert_eq!(taken_back(&[&z, &y, &x]), ["x", "y"]);
    }
}
