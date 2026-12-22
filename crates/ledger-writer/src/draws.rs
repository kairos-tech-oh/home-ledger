use crate::{WriteError, Writer, audit, clean, from_json, merge};
use ledger_domain::Ledger;
use ledger_domain::records::{AuditEntry, PlannedExpense, caps};
use ledger_domain::text::valid_id;
use serde_json::Value;

fn corrupt(e: serde_json::Error) -> WriteError {
    WriteError::Corrupt(e.to_string())
}

impl Writer {
    pub(crate) fn draw_set(
        &self,
        ledger: &mut Ledger,
        budget_id: &str,
        id: &str,
        supplied: &Value,
    ) -> Result<AuditEntry, WriteError> {
        if !supplied.is_object() {
            return Err(WriteError::Refused("planned draw is not an object".into()));
        }
        let names = audit::name_index(ledger);
        let line_id = valid_id(budget_id);
        let Some(item) = ledger.budget.iter_mut().find(|b| b.id == line_id) else {
            return Err(WriteError::Missing("no such budget line".into()));
        };

        let wanted = valid_id(id);
        let at = item.expenses.iter().position(|e| e.id == wanted);
        if !wanted.is_empty() && at.is_none() {
            return Err(WriteError::Missing("no such planned draw".into()));
        }
        if at.is_none() && item.expenses.len() >= caps::EXPENSES {
            return Err(WriteError::Refused(format!(
                "no room for another planned draw under {}",
                item.name
            )));
        }

        let before = at
            .map(|i| serde_json::to_value(&item.expenses[i]))
            .transpose()
            .map_err(corrupt)?;
        let merged = match &before {
            Some(stored) => merge(stored, supplied),
            None => supplied.clone(),
        };
        let mut draw: PlannedExpense = from_json(&merged)?;
        draw.id = if at.is_some() { wanted } else { String::new() };
        let Some(draw) = clean::expense(draw) else {
            return Err(WriteError::Refused("planned draw needs a name".into()));
        };

        let after = serde_json::to_value(&draw).map_err(corrupt)?;
        let changes = audit::diff_fields(before.as_ref(), &after, &names);
        let name = format!("{} · {}", draw.name, item.name);
        match at {
            Some(i) => item.expenses[i] = draw,
            None => item.expenses.push(draw),
        }
        Ok(self.finish(
            AuditEntry {
                action: if at.is_some() { "Update" } else { "Create" }.into(),
                subject: "planned draw".into(),
                name,
                changes,
                ..Default::default()
            },
            "draw-set",
        ))
    }

    pub(crate) fn draw_delete(
        &self,
        ledger: &mut Ledger,
        budget_id: &str,
        id: &str,
    ) -> Result<AuditEntry, WriteError> {
        let line_id = valid_id(budget_id);
        let Some(item) = ledger.budget.iter_mut().find(|b| b.id == line_id) else {
            return Err(WriteError::Missing("no such budget line".into()));
        };
        let wanted = valid_id(id);
        let Some(at) = item.expenses.iter().position(|e| e.id == wanted) else {
            return Err(WriteError::Missing("no such planned draw".into()));
        };
        let gone = item.expenses.remove(at);
        Ok(self.finish(
            AuditEntry {
                action: "Delete".into(),
                subject: "planned draw".into(),
                name: format!("{} · {}", gone.name, item.name),
                ..Default::default()
            },
            "draw-delete",
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Op, WriteError, Writer};
    use ledger_domain::Ledger;
    use ledger_domain::records::{AuditEntry, caps};
    use serde_json::{Value, json};

    fn apply(ledger: &mut Ledger, op: Value) -> Result<AuditEntry, WriteError> {
        let op: Op = serde_json::from_value(op).unwrap();
        Writer::new("test").apply(ledger, &op)
    }

    fn line(ledger: &mut Ledger) -> String {
        apply(
            ledger,
            json!({ "op": "set", "kind": "budget", "id": "", "record": { "name": "Bills", "monthlyAmount": 200 } }),
        )
        .unwrap();
        ledger.budget[0].id.clone()
    }

    fn add(ledger: &mut Ledger, budget: &str, record: Value) -> Result<AuditEntry, WriteError> {
        apply(
            ledger,
            json!({ "op": "draw-set", "budgetId": budget, "record": record }),
        )
    }

    #[test]
    fn a_draw_is_added_edited_and_removed() {
        let mut ledger = Ledger::default();
        let budget = line(&mut ledger);
        let made = add(
            &mut ledger,
            &budget,
            json!({ "name": "Car insurance", "amount": 600, "recurring": true,
                    "interval": "every6months", "drawDate": "2027-01-15" }),
        )
        .unwrap();
        assert_eq!(made.action, "Create");
        assert_eq!(made.subject, "planned draw");
        assert_eq!(made.name, "Car insurance · Bills");
        let draw = ledger.budget[0].expenses[0].clone();
        assert_eq!(draw.id.len(), 32);
        assert_eq!(draw.interval, "every6months");

        let edited = apply(
            &mut ledger,
            json!({ "op": "draw-set", "budgetId": budget, "id": draw.id, "record": { "amount": 640 } }),
        )
        .unwrap();
        assert_eq!(edited.action, "Update");
        assert_eq!(edited.changes.len(), 1);
        let kept = &ledger.budget[0].expenses[0];
        assert_eq!(kept.amount, ledger_domain::Money::from(640));
        assert_eq!(kept.interval, "every6months");
        assert_eq!(kept.draw_date, "2027-01-15");

        apply(
            &mut ledger,
            json!({ "op": "draw-delete", "budgetId": budget, "id": draw.id }),
        )
        .unwrap();
        assert!(ledger.budget[0].expenses.is_empty());
    }

    #[test]
    fn a_draw_is_cleaned_like_the_line_it_sits_under() {
        let mut ledger = Ledger::default();
        let budget = line(&mut ledger);
        add(
            &mut ledger,
            &budget,
            json!({ "name": "Gym", "amount": -40.555, "recurring": true, "interval": "fortnightly",
                    "drawDate": "2027-02-01", "endDate": "2027-01-01" }),
        )
        .unwrap();
        let draw = &ledger.budget[0].expenses[0];
        assert_eq!(
            draw.amount,
            ledger_domain::Money::new("40.56".parse().unwrap())
        );
        assert_eq!(draw.interval, "monthly");
        assert_eq!(draw.end_date, "");

        add(
            &mut ledger,
            &budget,
            json!({ "name": "Deposit", "amount": 50, "interval": "weekly", "endDate": "2028-01-01" }),
        )
        .unwrap();
        let once = &ledger.budget[0].expenses[1];
        assert_eq!(once.interval, "");
        assert_eq!(once.end_date, "");
    }

    #[test]
    fn a_draw_needs_a_name_a_line_and_room() {
        let mut ledger = Ledger::default();
        let budget = line(&mut ledger);
        assert!(matches!(
            add(&mut ledger, &budget, json!({ "name": "  ", "amount": 5 })),
            Err(WriteError::Refused(_))
        ));
        assert!(matches!(
            add(&mut ledger, &"f".repeat(32), json!({ "name": "Rent" })),
            Err(WriteError::Missing(_))
        ));
        assert!(matches!(
            apply(
                &mut ledger,
                json!({ "op": "draw-set", "budgetId": budget, "id": "e".repeat(32), "record": { "name": "Rent" } }),
            ),
            Err(WriteError::Missing(_))
        ));
        for n in 0..caps::EXPENSES {
            add(&mut ledger, &budget, json!({ "name": format!("Bill {n}") })).unwrap();
        }
        assert!(matches!(
            add(&mut ledger, &budget, json!({ "name": "One more" })),
            Err(WriteError::Refused(_))
        ));
    }

    #[test]
    fn saving_the_line_keeps_its_draws() {
        let mut ledger = Ledger::default();
        let budget = line(&mut ledger);
        add(
            &mut ledger,
            &budget,
            json!({ "name": "Water", "amount": 45 }),
        )
        .unwrap();
        apply(
            &mut ledger,
            json!({ "op": "set", "kind": "budget", "id": budget, "record": { "monthlyAmount": 250 } }),
        )
        .unwrap();
        assert_eq!(ledger.budget[0].expenses.len(), 1);
    }
}
