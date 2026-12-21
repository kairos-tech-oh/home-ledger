//! One call to whichever AI the person chose, and a list of the models it offers.
//! Raw HTTPS: there is no official Rust SDK for any of these providers.

use reqwest::{Client, RequestBuilder, Response};
use serde_json::{Value, json};
use std::time::Duration;

pub const PROVIDERS: [(&str, &str); 4] = [
    ("anthropic", "Anthropic (Claude)"),
    ("openai", "OpenAI"),
    ("google", "Google Gemini"),
    ("local", "Local model (Ollama, LM Studio)"),
];

pub const DEFAULT_LOCAL: &str = "http://localhost:11434/v1";
pub const DEFAULT_CLAUDE: &str = "claude-opus-5-5";

const ANTHROPIC: &str = "https://api.anthropic.com/v1";
const ANTHROPIC_VERSION: &str = "2026-10-21";
const FALLBACK_BETA: &str = "server-side-fallback-2026-07-01";
const OPENAI: &str = "https://api.openai.com/v1";
const GOOGLE: &str = "https://generativelanguage.googleapis.com/v1beta";

const CLOUD_WAIT: Duration = Duration::from_secs(300);
// A model running on a laptop's CPU can take many minutes over a whole ledger.
const LOCAL_WAIT: Duration = Duration::from_secs(900);
const LIST_WAIT: Duration = Duration::from_secs(20);

pub struct Ask<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    pub endpoint: &'a str,
    pub key: Option<&'a str>,
    pub system: &'a str,
    pub user: &'a str,
    pub schema: &'a Value,
}

pub fn known(provider: &str) -> bool {
    PROVIDERS.iter().any(|p| p.0 == provider)
}

pub fn needs_key(provider: &str) -> bool {
    provider != "local"
}

/// Keys are pasted, so a stray line of shell must not travel as a header.
pub fn clean_key(raw: &str) -> Option<String> {
    let key = raw.trim();
    let ok = (8..=400).contains(&key.len()) && key.chars().all(|c| c.is_ascii_graphic());
    ok.then(|| key.to_string())
}

/// A model name goes into a URL path for Gemini, so only plain name characters pass.
pub fn clean_model(raw: &str) -> Option<String> {
    let model = raw.trim();
    let ok = (1..=120).contains(&model.len())
        && model
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/'))
        && !model.contains("..");
    ok.then(|| model.to_string())
}

/// A local server's address: http or https, with no query, and no trailing slash.
pub fn clean_endpoint(raw: &str) -> Option<String> {
    let text = raw.trim().trim_end_matches('/');
    let url = reqwest::Url::parse(text).ok()?;
    let ok = matches!(url.scheme(), "http" | "https")
        && url.host_str().is_some()
        && url.query().is_none()
        && url.username().is_empty()
        && url.password().is_none();
    ok.then(|| text.to_string())
}

/// The newer Claude models: these take effort, a fixed answer format and fallbacks.
fn claude_current(model: &str) -> bool {
    [
        "opus-5",
        "fable-5",
        "sonnet-5",
        "haiku-5",
        "opus-4-6",
        "opus-4-7",
        "opus-4-8",
        "sonnet-4-6",
    ]
    .iter()
    .any(|m| model.contains(m))
}

fn claude_fallback(model: &str) -> bool {
    [
        "claude-opus-5-5",
        "claude-opus-5",
        "claude-fable-5-1",
        "claude-fable-5-2",
        "claude-sonnet-5-5",
    ]
    .contains(&model)
}

async fn reason(response: Response, who: &str) -> String {
    let code = response.status().as_u16();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    let said = body["error"]["message"]
        .as_str()
        .or_else(|| body["error"].as_str())
        .map(|s| ledger_domain::plain(s, 300))
        .unwrap_or_default();
    let what = match code {
        401 | 403 => "the API key was rejected".to_string(),
        404 => "that model was not found".to_string(),
        429 => "rate limited, or out of credit".to_string(),
        _ => format!("{who} returned {code}"),
    };
    if said.is_empty() {
        what
    } else {
        format!("{what}: {said}")
    }
}

async fn send(request: RequestBuilder, who: &str) -> Result<Value, String> {
    let response = request.send().await.map_err(|e| {
        if e.is_timeout() {
            format!("{who} took too long to answer")
        } else {
            format!("could not reach {who}: {e}")
        }
    })?;
    if !response.status().is_success() {
        return Err(reason(response, who).await);
    }
    response
        .json()
        .await
        .map_err(|e| format!("{who} sent an answer that is not JSON: {e}"))
}

fn key_or_err(key: Option<&str>) -> Result<&str, String> {
    key.ok_or_else(|| "no API key is saved for this provider".to_string())
}

async fn anthropic(client: &Client, ask: &Ask<'_>) -> Result<String, String> {
    let current = claude_current(ask.model);
    let mut body = json!({
        "model": ask.model,
        "max_tokens": 16000,
        "system": ask.system,
        "messages": [{ "role": "user", "content": ask.user }],
    });
    if current {
        body["output_config"] =
            json!({ "effort": "high", "format": { "type": "json_schema", "schema": ask.schema } });
    }
    let mut request = client
        .post(format!("{ANTHROPIC}/messages"))
        .header("x-api-key", key_or_err(ask.key)?)
        .header("anthropic-version", ANTHROPIC_VERSION)
        .timeout(CLOUD_WAIT);
    // If the model declines, the API retries on a fallback model within the same call.
    if claude_fallback(ask.model) {
        body["fallbacks"] = json!("default");
        request = request.header("anthropic-beta", FALLBACK_BETA);
    }
    let answer = send(request.json(&body), "Anthropic").await?;
    match answer["stop_reason"].as_str() {
        Some("refusal") => return Err("Claude declined to review this ledger".into()),
        Some("max_tokens") => return Err("the answer was cut off before it finished".into()),
        _ => {}
    }
    let text: String = answer["content"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|b| b["type"] == "text")
        .filter_map(|b| b["text"].as_str())
        .collect();
    Ok(text)
}

fn chat_body(ask: &Ask<'_>, format: bool) -> Value {
    let mut body = json!({
        "model": ask.model,
        "messages": [
            { "role": "system", "content": ask.system },
            { "role": "user", "content": ask.user }
        ],
    });
    if format {
        body["response_format"] = json!({
            "type": "json_schema",
            "json_schema": { "name": "ledger_review", "strict": true, "schema": ask.schema }
        });
    }
    body
}

fn chat_text(answer: &Value) -> Result<String, String> {
    let choice = &answer["choices"][0];
    if let Some(refused) = choice["message"]["refusal"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        return Err(format!(
            "the model declined: {}",
            ledger_domain::plain(refused, 200)
        ));
    }
    if choice["finish_reason"] == "length" {
        return Err("the answer was cut off before it finished".into());
    }
    Ok(choice["message"]["content"]
        .as_str()
        .unwrap_or_default()
        .to_string())
}

async fn openai(client: &Client, ask: &Ask<'_>) -> Result<String, String> {
    let request = client
        .post(format!("{OPENAI}/chat/completions"))
        .bearer_auth(key_or_err(ask.key)?)
        .timeout(CLOUD_WAIT)
        .json(&chat_body(ask, true));
    chat_text(&send(request, "OpenAI").await?)
}

/// Not every local server can hold a model to a schema, so a refusal of it is retried without.
async fn local(client: &Client, ask: &Ask<'_>) -> Result<String, String> {
    let url = format!("{}/chat/completions", ask.endpoint);
    let call = |format: bool| {
        let mut request = client
            .post(&url)
            .timeout(LOCAL_WAIT)
            .json(&chat_body(ask, format));
        if let Some(key) = ask.key {
            request = request.bearer_auth(key);
        }
        request
    };
    let answer = match send(call(true), "the local server").await {
        Err(e) if e.contains("returned 400") || e.contains("returned 422") => {
            send(call(false), "the local server").await?
        }
        other => other?,
    };
    chat_text(&answer)
}

async fn google(client: &Client, ask: &Ask<'_>) -> Result<String, String> {
    let body = json!({
        "systemInstruction": { "parts": [{ "text": ask.system }] },
        "contents": [{ "role": "user", "parts": [{ "text": ask.user }] }],
        "generationConfig": { "responseMimeType": "application/json" },
    });
    let model = ask.model.trim_start_matches("models/");
    let request = client
        .post(format!("{GOOGLE}/models/{model}:generateContent"))
        .header("x-goog-api-key", key_or_err(ask.key)?)
        .timeout(CLOUD_WAIT)
        .json(&body);
    let answer = send(request, "Google").await?;
    if let Some(blocked) = answer["promptFeedback"]["blockReason"].as_str() {
        return Err(format!("Gemini declined to review this ledger ({blocked})"));
    }
    let candidate = &answer["candidates"][0];
    match candidate["finishReason"].as_str() {
        Some("SAFETY") | Some("PROHIBITED_CONTENT") => {
            return Err("Gemini declined to review this ledger".into());
        }
        Some("MAX_TOKENS") => return Err("the answer was cut off before it finished".into()),
        _ => {}
    }
    Ok(candidate["content"]["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["text"].as_str())
        .collect())
}

/// The model's reply as text, or a reason fit to show the person.
pub async fn complete(client: &Client, ask: &Ask<'_>) -> Result<String, String> {
    let text = match ask.provider {
        "anthropic" => anthropic(client, ask).await?,
        "openai" => openai(client, ask).await?,
        "google" => google(client, ask).await?,
        "local" => local(client, ask).await?,
        _ => return Err("choose an AI provider first".into()),
    };
    if text.trim().is_empty() {
        return Err("the model sent an empty answer".into());
    }
    Ok(text)
}

/// Models that can't write a review: speech, pictures, embeddings and the like.
fn not_for_text(id: &str) -> bool {
    [
        "embed",
        "tts",
        "whisper",
        "dall-e",
        "image",
        "audio",
        "realtime",
        "moderation",
        "transcribe",
        "search",
        "aqa",
        "veo",
        "imagen",
    ]
    .iter()
    .any(|w| id.contains(w))
}

pub async fn models(
    client: &Client,
    provider: &str,
    endpoint: &str,
    key: Option<&str>,
) -> Result<Vec<String>, String> {
    let mut ids: Vec<String> = match provider {
        "anthropic" => {
            let request = client
                .get(format!("{ANTHROPIC}/models?limit=100"))
                .header("x-api-key", key_or_err(key)?)
                .header("anthropic-version", ANTHROPIC_VERSION)
                .timeout(LIST_WAIT);
            let answer = send(request, "Anthropic").await?;
            ids_at(&answer["data"], "id")
        }
        "openai" | "local" => {
            let base = if provider == "openai" {
                OPENAI
            } else {
                endpoint
            };
            let who = if provider == "openai" {
                "OpenAI"
            } else {
                "the local server"
            };
            let mut request = client.get(format!("{base}/models")).timeout(LIST_WAIT);
            if let Some(key) = key {
                request = request.bearer_auth(key);
            } else if provider == "openai" {
                key_or_err(None)?;
            }
            let answer = send(request, who).await?;
            ids_at(&answer["data"], "id")
        }
        "google" => {
            let request = client
                .get(format!("{GOOGLE}/models?pageSize=200"))
                .header("x-goog-api-key", key_or_err(key)?)
                .timeout(LIST_WAIT);
            let answer = send(request, "Google").await?;
            answer["models"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|m| {
                    m["supportedGenerationMethods"]
                        .as_array()
                        .is_some_and(|a| a.iter().any(|x| x == "generateContent"))
                })
                .filter_map(|m| m["name"].as_str())
                .map(|n| n.trim_start_matches("models/").to_string())
                .collect()
        }
        _ => return Err("choose an AI provider first".into()),
    };
    ids.retain(|id| !not_for_text(id) && clean_model(id).is_some());
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn ids_at(list: &Value, field: &str) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|m| m[field].as_str().map(String::from))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasted_values_are_checked_before_they_travel() {
        assert_eq!(clean_key("  sk-abc12345  ").as_deref(), Some("sk-abc12345"));
        assert!(clean_key("sk-abc 12345").is_none());
        assert!(clean_model("gemini-2.5-pro").is_some());
        assert!(clean_model("llama3.1:8b").is_some());
        assert!(clean_model("../../etc").is_none());
        assert!(clean_model("a b").is_none());
        assert_eq!(
            clean_endpoint("http://localhost:11434/v1/").as_deref(),
            Some("http://localhost:11434/v1")
        );
        assert!(clean_endpoint("file:///etc/passwd").is_none());
        assert!(clean_endpoint("http://user:pw@host/v1").is_none());
    }

    #[test]
    fn only_current_claude_models_get_the_newer_request_fields() {
        assert!(claude_current("claude-opus-5-5") && claude_fallback("claude-opus-5-5"));
        assert!(claude_current("claude-haiku-5-5") && !claude_fallback("claude-haiku-5-5"));
        assert!(!claude_current("claude-3-5-haiku-latest"));
    }

    #[test]
    fn a_chat_answer_reports_a_refusal_or_a_cut_off() {
        let refused = json!({ "choices": [{ "message": { "refusal": "no" } }] });
        assert!(chat_text(&refused).is_err());
        let cut =
            json!({ "choices": [{ "finish_reason": "length", "message": { "content": "{" } }] });
        assert!(chat_text(&cut).is_err());
        let fine = json!({ "choices": [{ "message": { "content": "{}" } }] });
        assert_eq!(chat_text(&fine).unwrap(), "{}");
    }

    /// A local server that refuses a schema the first time, as some do, then answers.
    async fn fake_server() -> (String, tokio::task::JoinHandle<Vec<String>>) {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = format!("http://{}/v1", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move {
            let mut seen = Vec::new();
            for round in 0..2 {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = Vec::new();
                let mut buf = [0u8; 65536];
                loop {
                    let n = socket.read(&mut buf).await.unwrap();
                    request.extend_from_slice(&buf[..n]);
                    let text = String::from_utf8_lossy(&request);
                    if let Some(at) = text.find("\r\n\r\n") {
                        let length: usize = text
                            .lines()
                            .find_map(|l| {
                                l.to_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|v| v.trim().parse().unwrap())
                            })
                            .unwrap_or(0);
                        if request.len() >= at + 4 + length {
                            break;
                        }
                    }
                }
                seen.push(String::from_utf8_lossy(&request).to_string());
                let (status, body) = if round == 0 {
                    (
                        "400 Bad Request",
                        r#"{"error":{"message":"response_format not supported"}}"#.to_string(),
                    )
                } else {
                    let content = r#"{\"summary\":\"ok\",\"areas\":[]}"#;
                    (
                        "200 OK",
                        format!(r#"{{"choices":[{{"message":{{"content":"{content}"}}}}]}}"#),
                    )
                };
                let reply = format!(
                    "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                socket.write_all(reply.as_bytes()).await.unwrap();
            }
            seen
        });
        (address, handle)
    }

    #[tokio::test]
    async fn a_local_server_that_refuses_the_schema_is_asked_again_without_it() {
        let (endpoint, server) = fake_server().await;
        let schema = json!({ "type": "object" });
        let ask = Ask {
            provider: "local",
            model: "llama3.1:8b",
            endpoint: &endpoint,
            key: None,
            system: "be kind",
            user: "the ledger",
            schema: &schema,
        };
        let text = complete(&Client::new(), &ask).await.unwrap();
        assert_eq!(
            crate::ai_review::prompt::answer_json(&text).unwrap()["summary"],
            "ok"
        );
        let seen = server.await.unwrap();
        assert!(seen[0].contains("response_format") && !seen[1].contains("response_format"));
        assert!(seen[0].starts_with("POST /v1/chat/completions"));
        assert!(!seen[0].to_lowercase().contains("authorization"));
    }
}
