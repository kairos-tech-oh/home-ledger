//! Keeping and removing AI reviews. Only the newest are kept once the list is full.

use crate::{WriteError, Writer};
use ledger_domain::Ledger;
use ledger_domain::records::AuditEntry;
use ledger_domain::reviews::{MAX_REVIEWS, REVIEWS_KEY, Review, clean_review};
use ledger_domain::text::new_id;
use serde_json::Value;

fn store(ledger: &mut Ledger, reviews: &[Review]) -> Result<(), WriteError> {
    if reviews.is_empty() {
        ledger.unknown.remove(REVIEWS_KEY);
    } else {
        let value =
            serde_json::to_value(reviews).map_err(|e| WriteError::Refused(e.to_string()))?;
        ledger.unknown.insert(REVIEWS_KEY.into(), value);
    }
    Ok(())
}

impl Writer {
    pub(crate) fn review_add(
        &self,
        ledger: &mut Ledger,
        raw: &Value,
    ) -> Result<AuditEntry, WriteError> {
        let Some(review) = clean_review(raw, new_id) else {
            return Err(WriteError::Refused("the review said nothing".into()));
        };
        let mut reviews = ledger.reviews();
        if reviews.iter().any(|r| r.id == review.id) {
            return Err(WriteError::Unchanged("that review is already kept".into()));
        }
        reviews.push(review.clone());
        let over = reviews.len().saturating_sub(MAX_REVIEWS);
        reviews.drain(..over);
        store(ledger, &reviews)?;
        Ok(self.finish(
            AuditEntry {
                action: "Create".into(),
                subject: "AI review".into(),
                name: format!("Score {} · {}", review.score, review.model),
                ..Default::default()
            },
            "review-add",
        ))
    }

    pub(crate) fn review_delete(
        &self,
        ledger: &mut Ledger,
        id: &str,
    ) -> Result<AuditEntry, WriteError> {
        let mut reviews = ledger.reviews();
        let Some(at) = reviews.iter().position(|r| r.id == id) else {
            return Err(WriteError::Missing("that review is not there".into()));
        };
        let gone = reviews.remove(at);
        store(ledger, &reviews)?;
        Ok(self.finish(
            AuditEntry {
                action: "Delete".into(),
                subject: "AI review".into(),
                name: format!("Score {} · {}", gone.score, gone.at),
                ..Default::default()
            },
            "review-delete",
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Op, WriteError, Writer};
    use ledger_domain::Ledger;
    use ledger_domain::reviews::MAX_REVIEWS;
    use serde_json::json;

    fn apply(
        ledger: &mut Ledger,
        op: serde_json::Value,
    ) -> Result<ledger_domain::records::AuditEntry, WriteError> {
        let op: Op = serde_json::from_value(op).unwrap();
        Writer::new("test").apply(ledger, &op)
    }

    fn review(n: usize) -> serde_json::Value {
        json!({
            "id": format!("{n:032x}"),
            "at": "2026-12-21T10:00:00Z",
            "model": "test-model",
            "summary": "Fine.",
            "areas": [{ "key": "budget", "score": 10 }]
        })
    }

    #[test]
    fn a_review_is_kept_then_removed() {
        let mut ledger = Ledger::default();
        let made = apply(
            &mut ledger,
            json!({ "op": "review-add", "review": review(1) }),
        )
        .unwrap();
        assert_eq!(made.subject, "AI review");
        assert_eq!(ledger.reviews()[0].score, 10);
        assert!(matches!(
            apply(
                &mut ledger,
                json!({ "op": "review-add", "review": review(1) })
            ),
            Err(WriteError::Unchanged(_))
        ));
        let id = ledger.reviews()[0].id.clone();
        apply(&mut ledger, json!({ "op": "review-delete", "id": id })).unwrap();
        assert!(!ledger.unknown.contains_key("aiReviews"));
    }

    #[test]
    fn only_the_newest_are_kept() {
        let mut ledger = Ledger::default();
        for n in 1..=MAX_REVIEWS + 2 {
            apply(
                &mut ledger,
                json!({ "op": "review-add", "review": review(n) }),
            )
            .unwrap();
        }
        let kept = ledger.reviews();
        assert_eq!(kept.len(), MAX_REVIEWS);
        assert_eq!(kept[0].id, format!("{:032x}", 3));
    }
}
