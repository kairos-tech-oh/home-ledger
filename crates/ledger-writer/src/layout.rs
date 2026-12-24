//! Arranging the screens, where the arrangement is kept in the ledger.

use crate::{WriteError, Writer};
use ledger_domain::layout::{
    ACCOUNT_ORDER_KEY, INCOME_SPLIT_KEY, IncomeShare, clean_account_order,
};
use ledger_domain::records::{AuditChange, AuditEntry, caps};
use ledger_domain::text::{NAME_MAX, plain};
use ledger_domain::{Ledger, Money};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

/// One earner's share as sent.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct IncomeShareIn {
    pub owner: String,
    pub percent: Money,
}

fn describe_split(shares: &[IncomeShare]) -> String {
    if shares.is_empty() {
        return "by income".into();
    }
    shares
        .iter()
        .map(|s| format!("{} {}%", s.owner, s.percent.inner().normalize()))
        .collect::<Vec<_>>()
        .join(", ")
}

impl Writer {
    /// Sets the order of the Accounts page's sections. An empty list goes back
    /// to the default, most accounts first, and leaves no key behind.
    pub(crate) fn account_order_set(
        &self,
        ledger: &mut Ledger,
        order: &[String],
    ) -> Result<AuditEntry, WriteError> {
        let before = ledger.account_order();
        let after = clean_account_order(order.iter().map(String::as_str));
        if after == before {
            return Err(WriteError::Unchanged("that is already the order".into()));
        }
        if after.is_empty() {
            ledger.unknown.remove(ACCOUNT_ORDER_KEY);
        } else {
            ledger.unknown.insert(
                ACCOUNT_ORDER_KEY.into(),
                Value::Array(after.iter().cloned().map(Value::String).collect()),
            );
        }
        let describe = |kinds: &[String]| {
            if kinds.is_empty() {
                "most accounts first".to_string()
            } else {
                kinds.join(", ")
            }
        };
        Ok(self.finish(
            AuditEntry {
                action: "Update".into(),
                subject: "accounts".into(),
                name: "section order".into(),
                changes: vec![AuditChange {
                    field: "order".into(),
                    from: describe(&before),
                    to: describe(&after),
                }],
                ..Default::default()
            },
            "account-order-set",
        ))
    }
}

impl Writer {
    /// Sets each earner's share of the household's costs. The shares must
    /// add up to 100; an empty list goes back to splitting by income and
    /// leaves no key behind.
    pub(crate) fn income_split_set(
        &self,
        ledger: &mut Ledger,
        shares: &[IncomeShareIn],
    ) -> Result<AuditEntry, WriteError> {
        if shares.len() > caps::INCOME {
            return Err(WriteError::Refused("too many earners in the split".into()));
        }
        let mut after: Vec<IncomeShare> = Vec::with_capacity(shares.len());
        for share in shares {
            let owner = plain(&share.owner, NAME_MAX);
            let percent = Money::new(share.percent.inner());
            if owner.is_empty() {
                return Err(WriteError::Refused("each share needs an earner".into()));
            }
            if percent.is_negative() || percent > Money::from(100) {
                return Err(WriteError::Refused(format!(
                    "{owner}'s share must be between 0 and 100%"
                )));
            }
            if after.iter().any(|s| s.owner == owner) {
                return Err(WriteError::Refused(format!(
                    "{owner} is in the split twice"
                )));
            }
            after.push(IncomeShare { owner, percent });
        }
        let sum: Money = after.iter().map(|s| s.percent).sum();
        if !after.is_empty() && sum != Money::from(100) {
            return Err(WriteError::Refused(format!(
                "the shares come to {sum}%; they must add up to 100%"
            )));
        }

        let before = ledger.income_split();
        if before == after {
            return Err(WriteError::Unchanged("that is already the split".into()));
        }
        if after.is_empty() {
            ledger.unknown.remove(INCOME_SPLIT_KEY);
        } else {
            ledger.unknown.insert(
                INCOME_SPLIT_KEY.into(),
                Value::Array(
                    after
                        .iter()
                        .map(|s| json!({ "owner": s.owner, "percent": s.percent }))
                        .collect(),
                ),
            );
        }
        Ok(self.finish(
            AuditEntry {
                action: "Update".into(),
                subject: "income".into(),
                name: "split between earners".into(),
                changes: vec![AuditChange {
                    field: "split".into(),
                    from: describe_split(&before),
                    to: describe_split(&after),
                }],
                ..Default::default()
            },
            "income-split-set",
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Op, WriteError, Writer};
    use ledger_domain::Ledger;
    use serde_json::json;

    fn set(ledger: &mut Ledger, order: serde_json::Value) -> Result<(), WriteError> {
        let op: Op =
            serde_json::from_value(json!({ "op": "account-order-set", "order": order })).unwrap();
        Writer::new("test").apply(ledger, &op).map(|_| ())
    }

    #[test]
    fn an_order_is_kept_and_a_reset_leaves_nothing_behind() {
        let mut ledger = Ledger::default();
        set(&mut ledger, json!(["credit", "bogus", "checking"])).unwrap();
        assert_eq!(ledger.account_order(), ["credit", "checking"]);
        // Kept through a write and a read, which is what survives a restart.
        let again = Ledger::from_bytes(&ledger.to_bytes().unwrap()).unwrap();
        assert_eq!(again.account_order(), ["credit", "checking"]);

        set(&mut ledger, json!([])).unwrap();
        assert!(!ledger.unknown.contains_key("accountSectionOrder"));
    }

    #[test]
    fn the_same_order_again_changes_nothing() {
        let mut ledger = Ledger::default();
        set(&mut ledger, json!(["loan"])).unwrap();
        assert!(matches!(
            set(&mut ledger, json!(["loan", "loan"])),
            Err(WriteError::Unchanged(_))
        ));
    }

    fn split(ledger: &mut Ledger, shares: serde_json::Value) -> Result<(), WriteError> {
        let op: Op =
            serde_json::from_value(json!({ "op": "income-split-set", "shares": shares })).unwrap();
        Writer::new("test").apply(ledger, &op).map(|_| ())
    }

    #[test]
    fn a_split_is_kept_and_clearing_it_leaves_nothing_behind() {
        let mut ledger = Ledger::default();
        split(
            &mut ledger,
            json!([{ "owner": "Sam", "percent": "60.5" }, { "owner": "Alex", "percent": 39.5 }]),
        )
        .unwrap();
        let again = Ledger::from_bytes(&ledger.to_bytes().unwrap()).unwrap();
        let kept: Vec<(String, String)> = again
            .income_split()
            .into_iter()
            .map(|s| (s.owner, s.percent.to_string()))
            .collect();
        assert_eq!(
            kept,
            [
                ("Sam".into(), "60.50".into()),
                ("Alex".into(), "39.50".into())
            ]
        );

        split(&mut ledger, json!([])).unwrap();
        assert!(!ledger.unknown.contains_key("incomeSplit"));
        assert!(matches!(
            split(&mut ledger, json!([])),
            Err(WriteError::Unchanged(_))
        ));
    }

    #[test]
    fn a_split_must_add_up_to_100_with_each_earner_once() {
        let mut ledger = Ledger::default();
        for shares in [
            json!([{ "owner": "Sam", "percent": 60 }, { "owner": "Alex", "percent": 30 }]),
            json!([{ "owner": "Sam", "percent": 120 }, { "owner": "Alex", "percent": -20 }]),
            json!([{ "owner": "Sam", "percent": 50 }, { "owner": "Sam", "percent": 50 }]),
            json!([{ "owner": " ", "percent": 100 }]),
        ] {
            assert!(
                matches!(
                    split(&mut ledger, shares.clone()),
                    Err(WriteError::Refused(_))
                ),
                "{shares}"
            );
        }
        assert!(ledger.income_split().is_empty());
    }
}
