//! AI reviews of the ledger, kept so the score can be followed over time.
//! The model's answer is untrusted text, so everything is bounded and plain.

use crate::document::Ledger;
use crate::text::{plain, valid_id};
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const REVIEWS_KEY: &str = "aiReviews";
pub const MAX_REVIEWS: usize = 60;
pub const IMPACTS: [&str; 3] = ["high", "medium", "low"];

/// The scored areas and the points each is worth; together they make 100.
pub const AREAS: [(&str, &str, u8); 6] = [
    ("budget", "Budgeting and cash flow", 20),
    ("emergency", "Emergency savings", 15),
    ("debt", "Debt", 20),
    ("saving", "Saving and investing", 15),
    ("retirement", "Retirement", 20),
    ("goals", "Goals", 10),
];

const SUMMARY_MAX: usize = 1500;
const NOTE_MAX: usize = 400;
const STRENGTH_MAX: usize = 300;
const TITLE_MAX: usize = 120;
const DETAIL_MAX: usize = 900;
const MAX_STRENGTHS: usize = 8;
const MAX_IMPROVEMENTS: usize = 12;
const MAX_FIGURES: usize = 30;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AreaScore {
    pub key: String,
    pub name: String,
    pub score: u8,
    pub max: u8,
    pub note: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Improvement {
    pub title: String,
    pub detail: String,
    pub impact: String,
    pub area: String,
}

/// One figure the app worked out, kept as shown so an old review reads as it did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Figure {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: String,
    pub at: String,
    pub provider: String,
    pub model: String,
    /// The sum of the area scores, never the model's own total.
    pub score: u8,
    pub summary: String,
    pub areas: Vec<AreaScore>,
    pub strengths: Vec<String>,
    pub improvements: Vec<Improvement>,
    pub figures: Vec<Figure>,
}

fn text(obj: &serde_json::Map<String, Value>, key: &str, limit: usize) -> String {
    obj.get(key)
        .and_then(Value::as_str)
        .map(|s| plain(s, limit))
        .unwrap_or_default()
}

fn number(raw: Option<&Value>) -> Option<f64> {
    match raw? {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// Each known area once, in a fixed order, scored within its points; a missing one scores 0.
pub fn clean_areas(raw: Option<&Value>) -> Vec<AreaScore> {
    let given: Vec<&serde_json::Map<String, Value>> = raw
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_object).collect())
        .unwrap_or_default();
    AREAS
        .iter()
        .map(|&(key, name, max)| {
            let found = given
                .iter()
                .find(|o| o.get("key").and_then(Value::as_str) == Some(key));
            let score = found
                .and_then(|o| number(o.get("score")))
                .map(|n| n.round().clamp(0.0, f64::from(max)) as u8)
                .unwrap_or(0);
            AreaScore {
                key: key.into(),
                name: name.into(),
                score,
                max,
                note: found.map(|o| text(o, "note", NOTE_MAX)).unwrap_or_default(),
            }
        })
        .collect()
}

fn clean_improvement(raw: &Value) -> Option<Improvement> {
    let obj = raw.as_object()?;
    let title = text(obj, "title", TITLE_MAX);
    if title.is_empty() {
        return None;
    }
    let impact = text(obj, "impact", 10).to_lowercase();
    let area = text(obj, "area", 20);
    Some(Improvement {
        title,
        detail: text(obj, "detail", DETAIL_MAX),
        impact: if IMPACTS.contains(&impact.as_str()) {
            impact
        } else {
            "medium".into()
        },
        area: if AREAS.iter().any(|a| a.0 == area) {
            area
        } else {
            String::new()
        },
    })
}

fn clean_figure(raw: &Value) -> Option<Figure> {
    let obj = raw.as_object()?;
    let label = text(obj, "label", 60);
    (!label.is_empty()).then(|| Figure {
        label,
        value: text(obj, "value", 60),
    })
}

fn list<T>(raw: Option<&Value>, max: usize, each: impl Fn(&Value) -> Option<T>) -> Vec<T> {
    raw.and_then(Value::as_array)
        .map(|a| a.iter().filter_map(each).take(max).collect())
        .unwrap_or_default()
}

/// A review from a model's answer or from storage. `None` when nothing was scored or said.
pub fn clean_review(raw: &Value, make_id: impl Fn() -> String) -> Option<Review> {
    let obj = raw.as_object()?;
    let areas = clean_areas(obj.get("areas"));
    let summary = text(obj, "summary", SUMMARY_MAX);
    if summary.is_empty() && areas.iter().all(|a| a.note.is_empty()) {
        return None;
    }
    let id = obj
        .get("id")
        .and_then(Value::as_str)
        .map(valid_id)
        .filter(|id| !id.is_empty())
        .unwrap_or_else(make_id);
    let strengths = list(obj.get("strengths"), MAX_STRENGTHS, |v| {
        v.as_str()
            .map(|s| plain(s, STRENGTH_MAX))
            .filter(|s| !s.is_empty())
    });
    Some(Review {
        id,
        at: text(obj, "at", 40),
        provider: text(obj, "provider", 40),
        model: text(obj, "model", 120),
        score: areas.iter().map(|a| a.score).sum::<u8>().min(100),
        summary,
        areas,
        strengths,
        improvements: list(obj.get("improvements"), MAX_IMPROVEMENTS, clean_improvement),
        figures: list(obj.get("figures"), MAX_FIGURES, clean_figure),
    })
}

/// Newest last, as they were added; an unreadable entry is skipped.
pub fn clean_reviews(raw: Option<&Value>) -> Vec<Review> {
    list(raw, MAX_REVIEWS, |v| clean_review(v, String::new))
        .into_iter()
        .filter(|r| !r.id.is_empty())
        .collect()
}

impl Ledger {
    pub fn reviews(&self) -> Vec<Review> {
        clean_reviews(self.unknown.get(REVIEWS_KEY))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_score_is_the_sum_of_bounded_area_scores() {
        let raw = json!({
            "summary": "Solid footing.",
            "areas": [
                { "key": "budget", "score": 18, "note": "Every dollar has a job." },
                { "key": "debt", "score": 45, "note": "Over its points." },
                { "key": "emergency", "score": "9.6" },
                { "key": "made-up", "score": 50 }
            ],
            "score": 99
        });
        let review = clean_review(&raw, || "a".repeat(32)).unwrap();
        assert_eq!(review.areas.len(), AREAS.len());
        assert_eq!(review.areas[0].score, 18);
        assert_eq!(review.areas[1].score, 10);
        assert_eq!(review.areas[2].score, 20);
        assert_eq!(review.score, 48);
    }

    #[test]
    fn untrusted_text_is_bounded_and_unknown_values_fall_back() {
        let raw = json!({
            "summary": format!("line\u{0007}one {}", "x".repeat(5000)),
            "improvements": [
                { "title": "Pay the card", "impact": "URGENT", "area": "nowhere" },
                { "title": "" }
            ],
            "strengths": ["", "Saves monthly"]
        });
        let review = clean_review(&raw, || "b".repeat(32)).unwrap();
        assert!(review.summary.starts_with("line one"));
        assert_eq!(review.summary.chars().count(), SUMMARY_MAX);
        assert_eq!(review.improvements.len(), 1);
        assert_eq!(review.improvements[0].impact, "medium");
        assert_eq!(review.improvements[0].area, "");
        assert_eq!(review.strengths, vec!["Saves monthly".to_string()]);
    }

    #[test]
    fn an_empty_answer_is_not_a_review() {
        assert!(clean_review(&json!({ "areas": [] }), String::new).is_none());
        assert!(clean_review(&json!("text"), String::new).is_none());
    }
}
