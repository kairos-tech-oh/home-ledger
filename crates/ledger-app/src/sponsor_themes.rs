//! The sponsor theme packs: colour themes kept in a private GitHub repository
//! that sponsors are invited to, brought into the ledger on request.
//!
//! The person signs in to GitHub once, through the Home Ledger GitHub App and
//! GitHub's device flow, which needs no secret in the app: they enter a short
//! code on github.com. The token can only read what both the app and the
//! person can read, and it is limited to the theme repository besides. It is
//! kept in the keychain and renewed when it runs out.
//!
//! Whether someone may have the themes is decided by GitHub, not here: the
//! repository answers only people it has invited, so editing this code gives
//! no one the themes.
//!
//! Each theme file becomes a theme with an id fixed by its file name, so
//! checking again updates a theme in place rather than adding a second copy.
//! A theme that leaves the pack stays in the ledger: it was given, not lent.

use crate::commands::{Answer, CommandError, apply_via};
use crate::state::AppState;
use ledger_config::Secret;
use ledger_domain::css::{scope_css, scope_of};
use ledger_domain::styles::{Style, clean_style};
use ledger_domain::themes::{Theme, clean_theme};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The Home Ledger GitHub App's client id. Not a secret: the device flow is
/// built for apps that cannot keep one.
pub const CLIENT_ID: &str = "Iv23limS6PgqEKuCSe5F";
/// The repository the packs are in.
pub const OWNER: &str = "Kairos-Technologies-LLC";
pub const REPO: &str = "home-ledger-sponsor-theme-packs";
/// Its id, which limits the sign-in to this one repository.
pub const REPO_ID: u64 = 1_505_096_303;
/// The folder of theme files in it.
const FOLDER: &str = "themes";
const STYLES_FOLDER: &str = "styles";
/// Where the sign-in is kept in the keychain.
pub const TOKEN_ID: &str = "github-sponsor-themes";
/// The label these edits carry in the change history.
pub const VIA: &str = "sponsor-themes";
/// At most this many theme files are read, and none larger than this.
const MAX_FILES: usize = 100;
const MAX_FILE_BYTES: u64 = 64 * 1024;
/// A token this close to running out is renewed first.
const RENEW_EARLY_SECS: i64 = 120;

fn message(e: impl std::fmt::Display) -> CommandError {
    CommandError::Message(e.to_string())
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn http() -> Answer<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("home-ledger/", env!("CARGO_PKG_VERSION")))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(message)
}

fn configured() -> Answer<()> {
    if CLIENT_ID.is_empty() {
        return Err(message(
            "sponsor themes are not set up in this build of Home Ledger",
        ));
    }
    Ok(())
}

// ------------------------------------------------------------------ pure parts

/// The theme id for a file in the pack: fixed by its name, so the same file
/// always lands on the same theme. 128-bit FNV-1a, as 32 lowercase hex digits,
/// which is the shape every id in the ledger takes.
pub fn theme_id(file: &str) -> String {
    pack_id("sponsor-theme", file)
}

// Styles hash under their own prefix, so a style never shares a theme's id.
pub fn style_id(file: &str) -> String {
    pack_id("sponsor-style", file)
}

fn pack_id(kind: &str, file: &str) -> String {
    let mut hash: u128 = 0x6c62_272e_07bb_0142_62b8_2175_6295_c58d;
    for byte in format!("{kind}:{file}").bytes() {
        hash ^= u128::from(byte);
        hash = hash.wrapping_mul(0x0000_0000_0100_0000_0000_0000_0000_013b);
    }
    format!("{hash:032x}")
}

/// A theme file from the pack, read the way the ledger reads every theme, and
/// given the id its file name fixes. `None` when it is not a theme.
pub fn read_theme(file: &str, text: &str) -> Option<Theme> {
    let raw: Value = serde_json::from_str(text).ok()?;
    let id = theme_id(file);
    let mut theme = clean_theme(&raw, || id.clone())?;
    // A file cannot choose its own id, or it could overwrite any theme.
    theme.id = id;
    if theme.light.is_empty() && theme.dark.is_empty() {
        return None;
    }
    Some(theme)
}

/// A style file from the pack, given the id its file name fixes. Its sheet, written against
/// `:style`, is moved to that id; a sheet that fails the check skips the whole style.
pub fn read_style(file: &str, text: &str, sheet: Option<&str>) -> Option<Style> {
    let mut raw: Value = serde_json::from_str(text).ok()?;
    let id = style_id(file);
    let obj = raw.as_object_mut()?;
    obj.remove("css");
    obj.insert("id".into(), Value::String(id.clone()));
    if let Some(sheet) = sheet {
        let scoped = scope_css(sheet, ":style", &scope_of(&id))?;
        obj.insert("css".into(), Value::String(scoped));
    }
    let mut style = clean_style(&raw, || id.clone())?;
    style.id = id;
    Some(style)
}

/// Something the pack delivers, matched to what the ledger has by id.
pub trait PackItem: PartialEq {
    fn id(&self) -> &str;
}

impl PackItem for Theme {
    fn id(&self) -> &str {
        &self.id
    }
}

impl PackItem for Style {
    fn id(&self) -> &str {
        &self.id
    }
}

/// What a check would do: items to add, items to update, and how many are
/// already as the pack has them.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan<T> {
    pub add: Vec<T>,
    pub update: Vec<T>,
    pub unchanged: usize,
}

// Derived Default would ask T for Default, which a plan never needs.
impl<T> Default for Plan<T> {
    fn default() -> Self {
        Self {
            add: Vec::new(),
            update: Vec::new(),
            unchanged: 0,
        }
    }
}

pub fn plan<T: PackItem>(pack: Vec<T>, have: &[T]) -> Plan<T> {
    let mut out = Plan::default();
    for item in pack {
        match have.iter().find(|t| t.id() == item.id()) {
            None => out.add.push(item),
            Some(stored) if *stored == item => out.unchanged += 1,
            Some(_) => out.update.push(item),
        }
    }
    out
}

/// Whether a token should be renewed before it is used.
pub fn needs_renewal(expires_at: i64, now: i64) -> bool {
    expires_at > 0 && expires_at - RENEW_EARLY_SECS <= now
}

// ------------------------------------------------------------------ sign-in

#[derive(Clone)]
struct Token {
    access: String,
    refresh: String,
    expires_at: i64,
    refresh_expires_at: i64,
    login: String,
}

impl Token {
    fn secret(&self) -> Secret {
        Secret::GitHubToken {
            access_token: self.access.clone(),
            refresh_token: self.refresh.clone(),
            expires_at: self.expires_at,
            refresh_expires_at: self.refresh_expires_at,
            login: self.login.clone(),
        }
    }
}

fn stored(state: &AppState) -> Answer<Option<Token>> {
    match state.secrets.get(TOKEN_ID).map_err(message)? {
        Some(Secret::GitHubToken {
            access_token,
            refresh_token,
            expires_at,
            refresh_expires_at,
            login,
        }) => Ok(Some(Token {
            access: access_token,
            refresh: refresh_token,
            expires_at,
            refresh_expires_at,
            login,
        })),
        _ => Ok(None),
    }
}

/// GitHub's answer from the token endpoint, for a sign-in or a renewal.
#[derive(Deserialize)]
struct TokenReply {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<i64>,
    refresh_token_expires_in: Option<i64>,
    error: Option<String>,
    interval: Option<u64>,
}

impl TokenReply {
    fn token(&self, login: String) -> Option<Token> {
        let at = now();
        Some(Token {
            access: self.access_token.clone()?,
            refresh: self.refresh_token.clone().unwrap_or_default(),
            expires_at: self.expires_in.map(|s| at + s).unwrap_or(0),
            refresh_expires_at: self.refresh_token_expires_in.map(|s| at + s).unwrap_or(0),
            login,
        })
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// False when this build has no GitHub App to sign in through.
    pub available: bool,
    pub signed_in: bool,
    /// The GitHub account signed in, when there is one.
    pub login: String,
}

pub async fn sponsor_themes_status(state: &AppState) -> Answer<Status> {
    let token = stored(state)?;
    Ok(Status {
        available: !CLIENT_ID.is_empty(),
        signed_in: token.is_some(),
        login: token.map(|t| t.login).unwrap_or_default(),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignIn {
    /// What the person types on GitHub's page, such as `WDJB-MJHT`.
    pub user_code: String,
    pub verification_uri: String,
    /// Passed back to [`sponsor_themes_sign_in_check`]. Not a secret on its own.
    pub device_code: String,
    /// Seconds to wait between checks.
    pub interval: u64,
    pub expires_in: u64,
}

/// Starts signing in: asks GitHub for a code, and opens its page for it.
pub async fn sponsor_themes_sign_in(state: &AppState) -> Answer<SignIn> {
    configured()?;
    state.not_in_demo("sign in for sponsor themes")?;
    #[derive(Deserialize)]
    struct Reply {
        device_code: String,
        user_code: String,
        verification_uri: String,
        expires_in: u64,
        interval: u64,
    }
    let reply: Reply = http()?
        .post("https://github.com/login/device/code")
        .header("Accept", "application/json")
        .form(&[("client_id", CLIENT_ID)])
        .send()
        .await
        .map_err(|e| message(format!("could not reach GitHub: {e}")))?
        .error_for_status()
        .map_err(|e| message(format!("GitHub refused to start a sign-in: {e}")))?
        .json()
        .await
        .map_err(message)?;
    if reply.verification_uri.starts_with("https://github.com/") {
        crate::bank::open_in_browser(&reply.verification_uri);
    }
    Ok(SignIn {
        user_code: reply.user_code,
        verification_uri: reply.verification_uri,
        device_code: reply.device_code,
        interval: reply.interval.max(5),
        expires_in: reply.expires_in,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SignInCheck {
    /// "waiting", "done", "expired" or "denied".
    pub state: String,
    /// Seconds to wait before checking again, when still waiting.
    pub interval: u64,
    pub login: String,
}

/// One look at whether the person has entered the code. Call no more often
/// than the interval GitHub gave.
pub async fn sponsor_themes_sign_in_check(
    state: &AppState,
    device_code: String,
) -> Answer<SignInCheck> {
    configured()?;
    let repo_id = REPO_ID.to_string();
    let reply: TokenReply = http()?
        .post("https://github.com/login/oauth/access_token")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", CLIENT_ID),
            ("device_code", device_code.as_str()),
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("repository_id", repo_id.as_str()),
        ])
        .send()
        .await
        .map_err(|e| message(format!("could not reach GitHub: {e}")))?
        .json()
        .await
        .map_err(message)?;
    let waiting = |interval: u64| SignInCheck {
        state: "waiting".into(),
        interval,
        login: String::new(),
    };
    match reply.error.as_deref() {
        Some("authorization_pending") => return Ok(waiting(reply.interval.unwrap_or(5))),
        Some("slow_down") => return Ok(waiting(reply.interval.unwrap_or(10))),
        Some("expired_token") => {
            return Ok(SignInCheck {
                state: "expired".into(),
                interval: 0,
                login: String::new(),
            });
        }
        Some("access_denied") => {
            return Ok(SignInCheck {
                state: "denied".into(),
                interval: 0,
                login: String::new(),
            });
        }
        Some(other) => return Err(message(format!("GitHub would not sign in: {other}"))),
        None => {}
    }
    let Some(mut token) = reply.token(String::new()) else {
        return Err(message("GitHub's answer had no token in it"));
    };
    token.login = login(&token.access).await.unwrap_or_default();
    state
        .secrets
        .set(TOKEN_ID, &token.secret())
        .map_err(message)?;
    Ok(SignInCheck {
        state: "done".into(),
        interval: 0,
        login: token.login,
    })
}

async fn login(access: &str) -> Answer<String> {
    #[derive(Deserialize)]
    struct User {
        login: String,
    }
    let user: User = http()?
        .get("https://api.github.com/user")
        .bearer_auth(access)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(message)?
        .error_for_status()
        .map_err(message)?
        .json()
        .await
        .map_err(message)?;
    Ok(user.login)
}

pub async fn sponsor_themes_sign_out(state: &AppState) -> Answer<bool> {
    state.secrets.forget(TOKEN_ID).map_err(message)?;
    Ok(true)
}

/// A token that works now: the stored one, renewed first when it is about to
/// run out. Signed out when there is none, or it cannot be renewed.
async fn usable(state: &AppState) -> Answer<Token> {
    let Some(token) = stored(state)? else {
        return Err(message("sign in with GitHub first"));
    };
    if !needs_renewal(token.expires_at, now()) {
        return Ok(token);
    }
    let gone = || {
        let _ = state.secrets.forget(TOKEN_ID);
        message("your GitHub sign-in has run out; sign in again")
    };
    if token.refresh.is_empty() || needs_renewal(token.refresh_expires_at, now()) {
        return Err(gone());
    }
    // A token from the device flow is renewed without the app's secret.
    let reply: TokenReply = http()?
        .post("https://github.com/login/oauth/access_token")
        .header("Accept", "application/json")
        .form(&[
            ("client_id", CLIENT_ID),
            ("grant_type", "refresh_token"),
            ("refresh_token", token.refresh.as_str()),
        ])
        .send()
        .await
        .map_err(|e| message(format!("could not reach GitHub: {e}")))?
        .json()
        .await
        .map_err(message)?;
    let Some(renewed) = reply.token(token.login.clone()) else {
        return Err(gone());
    };
    state
        .secrets
        .set(TOKEN_ID, &renewed.secret())
        .map_err(message)?;
    Ok(renewed)
}

// ------------------------------------------------------------------ checking

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    pub added: Vec<String>,
    pub updated: Vec<String>,
    pub added_styles: Vec<String>,
    pub updated_styles: Vec<String>,
    /// Themes and styles already as the pack has them.
    pub unchanged: usize,
    /// Files in the pack that are not themes or styles this app can read.
    pub skipped: Vec<String>,
}

/// One folder of the pack as (file name, text), or `None` for a folder it lacks.
async fn fetch_folder(
    client: &reqwest::Client,
    state: &AppState,
    token: &Token,
    folder: &str,
    skipped: &mut Vec<String>,
) -> Answer<Option<Vec<(String, String)>>> {
    #[derive(Deserialize)]
    struct Entry {
        name: String,
        #[serde(rename = "type")]
        kind: String,
        size: u64,
    }
    let listing = client
        .get(format!(
            "https://api.github.com/repos/{OWNER}/{REPO}/contents/{folder}"
        ))
        .bearer_auth(&token.access)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| message(format!("could not reach GitHub: {e}")))?;
    match listing.status().as_u16() {
        200 => {}
        401 => {
            let _ = state.secrets.forget(TOKEN_ID);
            return Err(message(
                "GitHub no longer accepts this sign-in; sign in again",
            ));
        }
        404 if folder != FOLDER => return Ok(None),
        403 | 404 => {
            return Err(message(format!(
                "{} does not have the sponsor themes. They come with sponsoring \
                 Home Ledger at $10 or more; an invitation to them arrives by \
                 email within a few hours, and must be accepted first.",
                if token.login.is_empty() {
                    "This GitHub account".to_string()
                } else {
                    token.login.clone()
                }
            )));
        }
        code => {
            return Err(message(format!(
                "GitHub answered {code} for the theme pack"
            )));
        }
    }
    let entries: Vec<Entry> = listing.json().await.map_err(message)?;

    let mut out = Vec::new();
    for entry in entries
        .into_iter()
        .filter(|e| e.kind == "file" && (e.name.ends_with(".json") || e.name.ends_with(".css")))
        .take(MAX_FILES)
    {
        if entry.size > MAX_FILE_BYTES {
            skipped.push(entry.name);
            continue;
        }
        let text = client
            .get(format!(
                "https://api.github.com/repos/{OWNER}/{REPO}/contents/{folder}/{}",
                entry.name
            ))
            .bearer_auth(&token.access)
            .header("Accept", "application/vnd.github.raw+json")
            .send()
            .await
            .map_err(|e| message(format!("could not reach GitHub: {e}")))?
            .error_for_status()
            .map_err(message)?
            .text()
            .await
            .map_err(message)?;
        out.push((entry.name, text));
    }
    Ok(Some(out))
}

/// Fetches the pack and brings its themes and styles into the ledger: new ones
/// added, changed ones updated, the rest left alone.
pub async fn sponsor_themes_check(state: &AppState) -> Answer<Checked> {
    configured()?;
    state.not_in_demo("bring in sponsor themes")?;
    let token = usable(state).await?;
    let client = http()?;
    let mut out = Checked::default();

    let theme_files = fetch_folder(&client, state, &token, FOLDER, &mut out.skipped).await?;
    let style_files = fetch_folder(&client, state, &token, STYLES_FOLDER, &mut out.skipped).await?;

    let mut themes = Vec::new();
    for (name, text) in theme_files.unwrap_or_default() {
        match read_theme(&name, &text) {
            Some(theme) => themes.push(theme),
            None => out.skipped.push(name),
        }
    }
    let style_files = style_files.unwrap_or_default();
    let sheet = |json: &str| {
        let css = format!("{}.css", json.trim_end_matches(".json"));
        style_files
            .iter()
            .find(|(n, _)| *n == css)
            .map(|(_, t)| t.as_str())
    };
    let mut styles = Vec::new();
    for (name, text) in style_files.iter().filter(|(n, _)| n.ends_with(".json")) {
        match read_style(name, text, sheet(name)) {
            Some(style) => styles.push(style),
            None => out.skipped.push(format!("{STYLES_FOLDER}/{name}")),
        }
    }

    let doc = crate::commands::shown(state).await?.ledger;
    let (have_themes, have_styles) = (doc.themes(), doc.styles());

    let todo = plan(themes, &have_themes);
    out.unchanged += todo.unchanged;
    for theme in todo.add.into_iter().chain(todo.update) {
        let added = !have_themes.iter().any(|t| t.id == theme.id);
        let name = theme.name.clone();
        let value = serde_json::to_value(&theme).map_err(message)?;
        apply_via(state, json!({ "op": "theme-set", "theme": value }), VIA).await?;
        if added {
            &mut out.added
        } else {
            &mut out.updated
        }
        .push(name);
    }

    let todo = plan(styles, &have_styles);
    out.unchanged += todo.unchanged;
    for style in todo.add.into_iter().chain(todo.update) {
        let added = !have_styles.iter().any(|s| s.id == style.id);
        let name = style.name.clone();
        let value = serde_json::to_value(&style).map_err(message)?;
        apply_via(state, json!({ "op": "style-set", "style": value }), VIA).await?;
        if added {
            &mut out.added_styles
        } else {
            &mut out.updated_styles
        }
        .push(name);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HARBOR: &str = r##"{
        "homeLedgerTheme": 1,
        "name": "Harbor",
        "light": { "ground": "#ecf2f5", "accent": "#0b6a80" },
        "dark": { "ground": "#0b161d", "accent": "#4cc7d9" }
    }"##;

    #[test]
    fn a_style_file_gets_an_id_of_its_own_and_only_its_safe_shape() {
        let text = r#"{ "id": "0123456789abcdef0123456789abcdef", "name": "Ledger",
            "base": "trading", "shape": { "font": "serif", "corners": 0, "size": 99 } }"#;
        let style = read_style("ledger.json", text, None).unwrap();
        assert_eq!(style.id, style_id("ledger.json"));
        assert_ne!(style.id, theme_id("ledger.json"));
        assert_eq!(style.base, "trading");
        assert_eq!(style.shape.font.as_deref(), Some("serif"));
        assert_eq!((style.shape.corners, style.shape.size), (Some(0), None));
        assert!(read_style("x.json", "{}", None).is_none());
        assert!(read_style("x.json", "not json", None).is_none());
    }

    #[test]
    fn a_styles_sheet_is_moved_to_its_own_id_or_the_style_is_skipped() {
        let text = r#"{ "name": "Study", "css": ":root { smuggled: in }" }"#;
        let sheet = ":style { --text: #222; }\n:style[data-mode=\"dark\"] { --text: #eee; }";
        let style = read_style("study.json", text, Some(sheet)).unwrap();
        let scope = format!(":root[data-theme=\"{}\"]", style_id("study.json"));
        assert!(style.css.starts_with(&format!("{scope} {{")));
        assert!(style.css.contains(&format!("{scope}[data-mode=\"dark\"]")));
        assert!(!style.css.contains("smuggled"));
        assert!(read_style("study.json", text, Some("body { color: red }")).is_none());
        assert!(read_style("study.json", text, None).unwrap().css.is_empty());
    }

    #[test]
    fn checking_styles_again_updates_in_place() {
        let first = read_style(
            "a.json",
            r#"{ "name": "A", "shape": { "lines": 1 } }"#,
            None,
        )
        .unwrap();
        let changed = read_style(
            "a.json",
            r#"{ "name": "A", "shape": { "lines": 2 } }"#,
            None,
        )
        .unwrap();
        let todo = plan(vec![changed.clone()], std::slice::from_ref(&first));
        assert_eq!(
            (todo.add.len(), todo.update, todo.unchanged),
            (0, vec![changed], 0)
        );
    }

    #[test]
    fn a_files_theme_id_is_fixed_by_its_name_and_shaped_like_every_id() {
        let id = theme_id("harbor.json");
        assert_eq!(id, theme_id("harbor.json"));
        assert_ne!(id, theme_id("evergreen.json"));
        assert_eq!(ledger_domain::text::valid_id(&id), id, "a valid ledger id");
    }

    #[test]
    fn a_theme_file_cannot_choose_its_own_id() {
        let stored = "0123456789abcdef0123456789abcdef";
        let text = HARBOR.replacen("{", &format!("{{ \"id\": \"{stored}\","), 1);
        let theme = read_theme("harbor.json", &text).unwrap();
        assert_eq!(theme.id, theme_id("harbor.json"));
    }

    #[test]
    fn a_file_that_is_not_a_theme_is_skipped() {
        assert!(read_theme("x.json", "not json").is_none());
        assert!(read_theme("x.json", r#"{"name": "No colours"}"#).is_none());
        assert!(read_theme("x.json", r##"{"light": {"accent": "#123"}}"##).is_none());
        // Colours that are not hex are dropped the way every theme's are.
        let theme = read_theme(
            "x.json",
            r##"{"name": "Odd", "light": {"accent": "red", "text": "#111"}}"##,
        )
        .unwrap();
        assert_eq!(theme.light.len(), 1);
    }

    #[test]
    fn checking_again_updates_in_place_and_adds_only_what_is_new() {
        let harbor = read_theme("harbor.json", HARBOR).unwrap();
        let first = plan(vec![harbor.clone()], &[]);
        assert_eq!(first.add.len(), 1);

        let same = plan(vec![harbor.clone()], std::slice::from_ref(&harbor));
        assert_eq!(
            (same.add.len(), same.update.len(), same.unchanged),
            (0, 0, 1)
        );

        let mut recoloured = harbor.clone();
        recoloured.light.insert("accent".into(), "#005566".into());
        let changed = plan(vec![recoloured], &[harbor]);
        assert_eq!((changed.add.len(), changed.update.len()), (0, 1));
    }

    #[test]
    fn a_theme_that_left_the_pack_is_not_removed() {
        let harbor = read_theme("harbor.json", HARBOR).unwrap();
        let mine = Theme {
            id: "0123456789abcdef0123456789abcdef".into(),
            name: "Mine".into(),
            ..Default::default()
        };
        let todo = plan(vec![], &[harbor, mine]);
        assert_eq!(todo, Plan::default(), "nothing to add, update or remove");
    }

    #[test]
    fn a_token_is_renewed_shortly_before_it_runs_out_and_never_if_it_does_not() {
        assert!(!needs_renewal(0, 1_000), "a token without an expiry");
        assert!(!needs_renewal(10_000, 1_000));
        assert!(needs_renewal(1_100, 1_000), "within two minutes");
        assert!(needs_renewal(900, 1_000), "already out");
    }
}
