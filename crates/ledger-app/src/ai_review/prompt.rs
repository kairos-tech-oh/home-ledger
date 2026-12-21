//! The instructions a review sends. The base prompt is the person's to edit; the rubric and
//! answer format are fixed, so every answer can be scored and read the same way.

use ledger_domain::reviews::{AREAS, IMPACTS};
use serde_json::{Value, json};

pub const BASE_PROMPT_MAX: usize = 6000;

pub const DEFAULT_BASE_PROMPT: &str = "\
You are a careful, encouraging financial coach reviewing a household's own budgeting ledger. \
Judge how well the household understands and manages its money: whether income is planned, \
whether there is a cushion for emergencies, how debt is handled, whether they save and invest \
steadily, whether retirement is on track, and whether their goals are funded.

Be specific and practical. Tie every point to figures in the ledger, and say what to change \
and roughly by how much. Prefer a few changes that matter most over a long list. Be kind but \
honest: do not inflate the score. This is education, not personalised investment, tax or legal \
advice, and you should not recommend specific securities to buy or sell.";

/// How each area is scored. The figures named here are worked out by the app and sent with the ledger.
pub const RUBRIC: &str = "\
Score each area against its points, using the figures object first and the detail second.

budget (20): Is all income given a job? monthlyUnbudgeted near zero or positive and small is best; \
a budget larger than income scores at most 8. Compare actualMonthlySpendingLast3Months with \
monthlyBudgeted when it is present; spending well over the budget loses points.

emergency (15): emergencyFundMonths is liquid cash over monthly essentials. 6 or more: 14-15. \
3 to 6: 10-13. 1 to 3: 5-9. Under 1: 0-4.

debt (20): debtToIncome is monthly debt payments over income. Under 0.10 with no highInterestDebt: \
18-20. Under 0.20: 13-17. Under 0.36: 7-12. Higher: 0-6. Take points off for highInterestDebt \
(APR of 8% or more) and for creditUtilisation over 0.30. No debt at all scores 20.

saving (15): savingsRate is monthly saving, retirement included, over income. 0.20 or more: 14-15. \
0.15: 11-13. 0.10: 7-10. 0.05: 3-6. Less: 0-2. Take up to 3 points off when largestHoldingShare \
is over 0.25, as that is concentrated.

retirement (20): retirementOnTrack is the balance projected at 6% to the target year over 25 times \
yearly spending. 1.0 or more: 18-20. 0.75: 13-17. 0.5: 8-12. Lower: 0-7. With no target year, \
judge by retirementMonthly against income, at most 12.

goals (10): goalsFundedAverage is how far the goals are funded on average. Reward goals that have \
targets, buckets that feed them and steady progress. With no goals at all, score 3.

When a figure is null, there is nothing to measure: say so in the note and score that area from \
what the ledger does show, without guessing amounts.";

fn answer_format() -> String {
    let keys: Vec<&str> = AREAS.iter().map(|a| a.0).collect();
    format!(
        "Answer with one JSON object and nothing else, shaped as follows. \
summary: two to four sentences on the overall picture. \
areas: one entry for each of {keys:?}, each with key, score (a whole number within that area's \
points) and note (one or two sentences naming the figures behind the score). \
strengths: up to five short sentences on what the household does well. \
improvements: three to eight changes, the most valuable first, each with title (short), detail \
(what to do, how much and why, in two to four sentences), impact (one of {IMPACTS:?}) and area \
(one of the area keys)."
    )
}

/// The base prompt, or the built-in one when it is empty, followed by the fixed parts.
pub fn system_prompt(base: &str) -> String {
    let base = base.trim();
    let base = if base.is_empty() {
        DEFAULT_BASE_PROMPT
    } else {
        base
    };
    format!("{base}\n\n{RUBRIC}\n\n{}", answer_format())
}

pub fn user_message(snapshot: &Value) -> String {
    format!(
        "Here is the household's ledger as JSON. Amounts are whole US dollars a month unless \
the field says otherwise; names of people, institutions and accounts have been replaced.\n\n{}",
        serde_json::to_string_pretty(snapshot).unwrap_or_default()
    )
}

/// The answer's shape, for providers that can hold a model to it.
pub fn answer_schema() -> Value {
    let keys: Vec<&str> = AREAS.iter().map(|a| a.0).collect();
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["summary", "areas", "strengths", "improvements"],
        "properties": {
            "summary": { "type": "string" },
            "areas": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["key", "score", "note"],
                    "properties": {
                        "key": { "type": "string", "enum": keys },
                        "score": { "type": "integer" },
                        "note": { "type": "string" }
                    }
                }
            },
            "strengths": { "type": "array", "items": { "type": "string" } },
            "improvements": {
                "type": "array",
                "items": {
                    "type": "object",
                    "additionalProperties": false,
                    "required": ["title", "detail", "impact", "area"],
                    "properties": {
                        "title": { "type": "string" },
                        "detail": { "type": "string" },
                        "impact": { "type": "string", "enum": IMPACTS },
                        "area": { "type": "string", "enum": keys }
                    }
                }
            }
        }
    })
}

/// The JSON object in a model's reply, allowing for a fence or a sentence around it.
pub fn answer_json(text: &str) -> Option<Value> {
    if let Ok(value) = serde_json::from_str::<Value>(text.trim()) {
        return value.is_object().then_some(value);
    }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    serde_json::from_str::<Value>(text.get(start..=end)?)
        .ok()
        .filter(Value::is_object)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_base_prompt_uses_the_built_in_one_and_the_rubric_is_always_there() {
        let built_in = system_prompt("  ");
        assert!(built_in.starts_with("You are a careful"));
        let own = system_prompt("Be blunt.");
        assert!(own.starts_with("Be blunt."));
        assert!(own.contains("emergency (15)") && own.contains("JSON object"));
    }

    #[test]
    fn the_answer_is_found_inside_a_fence_or_a_sentence() {
        let fenced = "Here you go:\n```json\n{\"summary\": \"ok\"}\n```";
        assert_eq!(answer_json(fenced).unwrap()["summary"], "ok");
        assert!(answer_json("no json here").is_none());
        assert!(answer_json("[1, 2]").is_none());
    }
}
