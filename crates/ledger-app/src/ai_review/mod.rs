//! AI review: the ledger's figures sent to an AI the person connects, and the score kept.
//! Settings are per machine, keys are in the keychain, reviews are in the ledger.

pub mod metrics;
pub mod prompt;
pub mod provider;
pub mod snapshot;

use crate::commands::{Answer, CommandError};
use crate::state::AppState;
use ledger_config::{AiSettings, Secret};
use ledger_domain::reviews::{Figure, Review, clean_review};
use ledger_domain::text::new_id;
use ledger_math::calendar::Day;
use serde::Serialize;
use serde_json::{Value, json};

fn key_id(provider: &str) -> String {
    format!("ai-key-{provider}")
}

fn err(message: impl Into<String>) -> CommandError {
    CommandError::Message(message.into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderView {
    pub id: String,
    pub label: String,
    pub needs_key: bool,
    pub has_key: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub provider: String,
    pub model: String,
    pub endpoint: String,
    pub base_prompt: String,
    pub default_base_prompt: String,
    /// The rubric and answer format added after the base prompt, shown but not editable.
    pub fixed_prompt: String,
    pub default_model: String,
    pub default_endpoint: String,
    pub previewed: bool,
    /// A provider and model are chosen and any key it needs is saved.
    pub ready: bool,
    pub providers: Vec<ProviderView>,
}

fn has_key(state: &AppState, provider: &str) -> bool {
    matches!(
        state.secrets.get(&key_id(provider)),
        Ok(Some(Secret::ApiKey { .. }))
    )
}

fn stored_key(state: &AppState, provider: &str) -> Option<String> {
    match state.secrets.get(&key_id(provider)) {
        Ok(Some(Secret::ApiKey { key })) => Some(key),
        _ => None,
    }
}

async fn settings(state: &AppState) -> AiSettings {
    state.config().await.ai_review.unwrap_or_default()
}

pub async fn ai_status(state: &AppState) -> Answer<Status> {
    let s = settings(state).await;
    let providers: Vec<ProviderView> = provider::PROVIDERS
        .iter()
        .map(|&(id, label)| ProviderView {
            id: id.into(),
            label: label.into(),
            needs_key: provider::needs_key(id),
            has_key: has_key(state, id),
        })
        .collect();
    let keyed = providers
        .iter()
        .any(|p| p.id == s.provider && (p.has_key || !p.needs_key));
    let fixed = prompt::system_prompt("x");
    Ok(Status {
        ready: provider::known(&s.provider) && !s.model.is_empty() && keyed,
        fixed_prompt: fixed.trim_start_matches('x').trim_start().to_string(),
        provider: s.provider,
        model: s.model,
        endpoint: s.endpoint,
        base_prompt: s.base_prompt,
        default_base_prompt: prompt::DEFAULT_BASE_PROMPT.into(),
        default_model: provider::DEFAULT_CLAUDE.into(),
        default_endpoint: provider::DEFAULT_LOCAL.into(),
        previewed: s.previewed,
        providers,
    })
}

async fn save(state: &AppState, next: AiSettings) -> Answer<()> {
    let mut config = state.config().await;
    config.ai_review = Some(next);
    state.reconfigure(config).await?;
    Ok(())
}

/// A blank model or prompt is allowed: the review page then asks for setup, or uses the built-in prompt.
pub async fn ai_save_settings(
    state: &AppState,
    provider_id: String,
    model: String,
    endpoint: String,
    base_prompt: String,
) -> Answer<Status> {
    if !provider::known(&provider_id) {
        return Err(err("choose one of the listed providers"));
    }
    let model = if model.trim().is_empty() {
        String::new()
    } else {
        provider::clean_model(&model)
            .ok_or_else(|| err("that model name has characters a model name cannot"))?
    };
    if provider_id == "google" && model.contains(':') {
        return Err(err("a Gemini model name has no colon in it"));
    }
    let endpoint = if provider_id == "local" {
        let raw = if endpoint.trim().is_empty() {
            provider::DEFAULT_LOCAL
        } else {
            &endpoint
        };
        provider::clean_endpoint(raw)
            .ok_or_else(|| err("the address must start with http:// or https://"))?
    } else {
        String::new()
    };
    let base_prompt = base_prompt.trim();
    if base_prompt.chars().count() > prompt::BASE_PROMPT_MAX {
        return Err(err(format!(
            "keep the base prompt under {} characters",
            prompt::BASE_PROMPT_MAX
        )));
    }
    let before = settings(state).await;
    // A different place to send the ledger means seeing again what goes there.
    let previewed =
        before.previewed && before.provider == provider_id && before.endpoint == endpoint;
    let base_prompt = if base_prompt == prompt::DEFAULT_BASE_PROMPT.trim() {
        ""
    } else {
        base_prompt
    };
    save(
        state,
        AiSettings {
            provider: provider_id,
            model,
            endpoint,
            base_prompt: base_prompt.to_string(),
            previewed,
        },
    )
    .await?;
    ai_status(state).await
}

pub async fn ai_save_key(state: &AppState, provider_id: String, key: String) -> Answer<Status> {
    if !provider::known(&provider_id) {
        return Err(err("choose one of the listed providers"));
    }
    let key = provider::clean_key(&key).ok_or_else(|| err("that does not look like an API key"))?;
    state
        .secrets
        .set(&key_id(&provider_id), &Secret::ApiKey { key })?;
    ai_status(state).await
}

pub async fn ai_forget_key(state: &AppState, provider_id: String) -> Answer<Status> {
    if provider::known(&provider_id) {
        state.secrets.forget(&key_id(&provider_id))?;
    }
    ai_status(state).await
}

/// `endpoint` is the one typed in the form, so models can be listed before saving.
pub async fn ai_models(
    state: &AppState,
    provider_id: String,
    endpoint: String,
) -> Answer<Vec<String>> {
    if !provider::known(&provider_id) {
        return Err(err("choose one of the listed providers"));
    }
    let endpoint = if provider_id == "local" {
        let raw = if endpoint.trim().is_empty() {
            provider::DEFAULT_LOCAL
        } else {
            &endpoint
        };
        provider::clean_endpoint(raw)
            .ok_or_else(|| err("the address must start with http:// or https://"))?
    } else {
        String::new()
    };
    let key = stored_key(state, &provider_id);
    provider::models(
        &reqwest::Client::new(),
        &provider_id,
        &endpoint,
        key.as_deref(),
    )
    .await
    .map_err(err)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Preview {
    pub provider: String,
    pub model: String,
    /// Where it goes: the provider's name, or the local server's address.
    pub destination: String,
    pub system: String,
    pub message: String,
    pub figures: Vec<Figure>,
}

struct Prepared {
    settings: AiSettings,
    system: String,
    message: String,
    figures: Vec<Figure>,
}

async fn prepare(state: &AppState, today: &str, offset: i64) -> Answer<Prepared> {
    let Some(today) = Day::parse(today) else {
        return Err(err("today must be yyyy-mm-dd"));
    };
    let s = settings(state).await;
    let doc = crate::commands::shown(state).await?.ledger;
    let target_year = state.retirement_target_year().await;
    let (this_year, months) = crate::clock::year_and_month();
    let figures = metrics::metrics(&doc, target_year, this_year, months, today, offset);
    let sent = snapshot::snapshot(&doc, &figures, today, offset);
    Ok(Prepared {
        system: prompt::system_prompt(&s.base_prompt),
        message: prompt::user_message(&sent),
        figures: figures.figures(),
        settings: s,
    })
}

fn destination(s: &AiSettings) -> String {
    match s.provider.as_str() {
        "local" => s.endpoint.clone(),
        id => provider::PROVIDERS
            .iter()
            .find(|p| p.0 == id)
            .map(|p| p.1.to_string())
            .unwrap_or_default(),
    }
}

/// Exactly what a review would send, word for word.
pub async fn ai_preview(state: &AppState, today: String, offset_minutes: i64) -> Answer<Preview> {
    let p = prepare(state, &today, offset_minutes).await?;
    Ok(Preview {
        destination: destination(&p.settings),
        provider: p.settings.provider,
        model: p.settings.model,
        system: p.system,
        message: p.message,
        figures: p.figures,
    })
}

fn now_iso() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
        now.year(),
        u8::from(now.month()),
        now.day(),
        now.hour(),
        now.minute(),
        now.second()
    )
}

/// The model's answer made into a review, with what the app knows added on top of it.
pub fn review_from(
    answer: &str,
    s: &AiSettings,
    figures: &[Figure],
    at: String,
) -> Result<Review, String> {
    let mut raw =
        prompt::answer_json(answer).ok_or("the model's answer was not the JSON asked for")?;
    let obj = raw
        .as_object_mut()
        .ok_or("the model's answer was not an object")?;
    obj.insert("at".into(), json!(at));
    obj.insert("provider".into(), json!(s.provider));
    obj.insert("model".into(), json!(s.model));
    obj.insert(
        "figures".into(),
        serde_json::to_value(figures).unwrap_or(Value::Null),
    );
    obj.remove("id");
    clean_review(&raw, new_id).ok_or_else(|| "the model's answer had no review in it".into())
}

/// Run a review and keep it. Sending is refused until the person has seen what goes.
pub async fn ai_run(state: &AppState, today: String, offset_minutes: i64) -> Answer<Review> {
    let status = ai_status(state).await?;
    if !status.ready {
        return Err(err("set up an AI connection in Settings first"));
    }
    let p = prepare(state, &today, offset_minutes).await?;
    if !p.settings.previewed {
        return Err(err("look over what will be sent before the first review"));
    }
    let key = stored_key(state, &p.settings.provider);
    let ask = provider::Ask {
        provider: &p.settings.provider,
        model: &p.settings.model,
        endpoint: &p.settings.endpoint,
        key: key.as_deref(),
        system: &p.system,
        user: &p.message,
        schema: &prompt::answer_schema(),
    };
    let answer = provider::complete(&reqwest::Client::new(), &ask)
        .await
        .map_err(err)?;
    let review = review_from(&answer, &p.settings, &p.figures, now_iso()).map_err(err)?;
    let op = json!({ "op": "review-add", "review": review });
    crate::commands::apply_value(state, op).await?;
    Ok(review)
}

/// Agreeing to what a review sends, after the preview.
pub async fn ai_accept_preview(state: &AppState) -> Answer<Status> {
    let mut s = settings(state).await;
    if !s.previewed {
        s.previewed = true;
        save(state, s).await?;
    }
    ai_status(state).await
}

pub async fn ai_reviews(state: &AppState) -> Answer<Vec<Review>> {
    Ok(crate::commands::shown(state).await?.ledger.reviews())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_answer_becomes_a_review_with_the_apps_own_details() {
        let s = AiSettings {
            provider: "local".into(),
            model: "llama3.1:8b".into(),
            ..Default::default()
        };
        let answer = r#"Sure! {"id": "not-ours", "summary": "Good.", "areas": [{"key": "goals", "score": 7, "note": "n"}]}"#;
        let figures = vec![Figure {
            label: "Savings rate".into(),
            value: "20%".into(),
        }];
        let review = review_from(answer, &s, &figures, "2026-12-21T00:00:00Z".into()).unwrap();
        assert_eq!(review.score, 7);
        assert_eq!(review.model, "llama3.1:8b");
        assert_eq!(review.figures, figures);
        assert_eq!(review.id.len(), 32);
        assert!(review_from("nope", &s, &figures, String::new()).is_err());
    }
}
