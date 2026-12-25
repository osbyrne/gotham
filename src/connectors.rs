use crate::{Workspace, bucket, ontology, store};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::{
    LazyLock, Mutex,
    atomic::{AtomicU16, Ordering},
};

#[cfg(feature = "server")]
use axum::{
    Router,
    extract::{Path as AxumPath, Query, State},
    http::StatusCode,
    response::{Html, IntoResponse},
    routing::get,
};
#[cfg(feature = "server")]
use reqwest::Client;
#[cfg(feature = "server")]
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
};
#[cfg(feature = "server")]
use std::time::Duration;

pub const DEFAULT_OAUTH_PORT: u16 = 4785;
static ACTIVE_OAUTH_PORT: AtomicU16 = AtomicU16::new(DEFAULT_OAUTH_PORT);

#[derive(Debug, Clone, Copy)]
pub struct ProviderSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub capabilities: &'static [&'static str],
    pub auth_url: &'static str,
    pub token_url: &'static str,
    pub scopes: &'static str,
    pub uses_user_scope: bool,
    pub uses_pkce: bool,
    pub uses_basic_auth: bool,
    pub requires_client_secret: bool,
    pub extra_auth_params: &'static [(&'static str, &'static str)],
    pub env_client_id: &'static str,
    pub env_client_secret: &'static str,
    pub docs_url: &'static str,
    pub supports_manual_token: bool,
}

pub const PROVIDERS: &[ProviderSpec] = &[
    ProviderSpec {
        id: "google",
        name: "Google",
        subtitle: "Gmail, Google Calendar, Contacts & Tasks",
        capabilities: &["gmail", "calendar", "contacts", "tasks"],
        auth_url: "https://accounts.google.com/o/oauth2/v2/auth",
        token_url: "https://oauth2.googleapis.com/token",
        scopes: "openid email profile https://www.googleapis.com/auth/gmail.readonly https://www.googleapis.com/auth/calendar.readonly https://www.googleapis.com/auth/contacts.readonly https://www.googleapis.com/auth/tasks.readonly",
        uses_user_scope: false,
        uses_pkce: true,
        uses_basic_auth: false,
        requires_client_secret: false,
        extra_auth_params: &[("access_type", "offline"), ("prompt", "consent")],
        env_client_id: "GOTHAM_GOOGLE_CLIENT_ID",
        env_client_secret: "GOTHAM_GOOGLE_CLIENT_SECRET",
        docs_url: "https://console.cloud.google.com/apis/credentials",
        supports_manual_token: false,
    },
    ProviderSpec {
        id: "github",
        name: "GitHub",
        subtitle: "Repositories, Issues, Pull Requests & Notifications",
        capabilities: &["repos", "issues", "pull_requests", "notifications"],
        auth_url: "https://github.com/login/oauth/authorize",
        token_url: "https://github.com/login/oauth/access_token",
        scopes: "repo read:user notifications",
        uses_user_scope: false,
        uses_pkce: true,
        uses_basic_auth: false,
        requires_client_secret: true,
        extra_auth_params: &[],
        env_client_id: "GOTHAM_GITHUB_CLIENT_ID",
        env_client_secret: "GOTHAM_GITHUB_CLIENT_SECRET",
        docs_url: "https://github.com/settings/developers",
        supports_manual_token: true,
    },
    ProviderSpec {
        id: "slack",
        name: "Slack",
        subtitle: "Channels, Direct Messages, Users & Workspace Threads",
        capabilities: &["channels", "messages", "users"],
        auth_url: "https://slack.com/oauth/v2/authorize",
        token_url: "https://slack.com/api/oauth.v2.access",
        scopes: "channels:read,channels:history,groups:read,groups:history,im:read,im:history,mpim:read,mpim:history,users:read,users:read.email",
        uses_user_scope: true,
        uses_pkce: false,
        uses_basic_auth: false,
        requires_client_secret: true,
        extra_auth_params: &[],
        env_client_id: "GOTHAM_SLACK_CLIENT_ID",
        env_client_secret: "GOTHAM_SLACK_CLIENT_SECRET",
        docs_url: "https://api.slack.com/apps",
        supports_manual_token: true,
    },
    ProviderSpec {
        id: "notion",
        name: "Notion",
        subtitle: "Workspace Pages, Knowledge Bases & Databases",
        capabilities: &["pages", "databases"],
        auth_url: "https://api.notion.com/v1/oauth/authorize",
        token_url: "https://api.notion.com/v1/oauth/token",
        scopes: "",
        uses_user_scope: false,
        uses_pkce: false,
        uses_basic_auth: true,
        requires_client_secret: true,
        extra_auth_params: &[("owner", "user")],
        env_client_id: "GOTHAM_NOTION_CLIENT_ID",
        env_client_secret: "GOTHAM_NOTION_CLIENT_SECRET",
        docs_url: "https://www.notion.so/profile/integrations",
        supports_manual_token: true,
    },
    ProviderSpec {
        id: "linear",
        name: "Linear",
        subtitle: "Teams, Projects, Cycles & Active Issues",
        capabilities: &["teams", "projects", "issues"],
        auth_url: "https://linear.app/oauth/authorize",
        token_url: "https://api.linear.app/oauth/token",
        scopes: "read",
        uses_user_scope: false,
        uses_pkce: true,
        uses_basic_auth: false,
        requires_client_secret: true,
        extra_auth_params: &[("prompt", "consent")],
        env_client_id: "GOTHAM_LINEAR_CLIENT_ID",
        env_client_secret: "GOTHAM_LINEAR_CLIENT_SECRET",
        docs_url: "https://linear.app/settings/api",
        supports_manual_token: true,
    },
];

pub fn provider_spec(id: &str) -> Result<&'static ProviderSpec> {
    PROVIDERS
        .iter()
        .find(|p| p.id == id)
        .with_context(|| format!("Unknown OAuth provider: {id}"))
}

pub fn oauth_port() -> u16 {
    let active = ACTIVE_OAUTH_PORT.load(Ordering::Relaxed);
    if active != 0 {
        return active;
    }
    std::env::var("GOTHAM_OAUTH_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok())
        .unwrap_or(DEFAULT_OAUTH_PORT)
}

pub fn redirect_uri(provider: &str) -> String {
    format!(
        "http://127.0.0.1:{}/oauth/callback/{provider}",
        oauth_port()
    )
}

#[derive(Debug, Clone)]
struct PendingAuth {
    provider: String,
    code_verifier: String,
    redirect_uri: String,
    created_at: i64,
}

static PENDING_STATES: LazyLock<Mutex<HashMap<String, PendingAuth>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ConnectorCommand {
    List,
    Configure {
        provider: String,
        client_id: String,
        client_secret: Option<String>,
    },
    SetToken {
        provider: String,
        access_token: String,
        account_label: Option<String>,
    },
    StartAuth {
        provider: String,
    },
    Disconnect {
        provider: String,
    },
    Sync {
        provider: String,
    },
}

#[derive(Debug, Clone)]
struct StoredConnection {
    client_id: String,
    client_secret: String,
    access_token: String,
    refresh_token: String,
    token_type: String,
    scope: String,
    expires_at: Option<i64>,
    account_id: String,
    account_label: String,
    metadata_json: String,
    status: String,
    last_error: Option<String>,
    updated_at: i64,
}

fn load_stored(db: &Connection, provider: &str) -> Result<Option<StoredConnection>> {
    db.query_row(
        "SELECT client_id, client_secret, access_token, refresh_token, token_type, scope,
                expires_at, account_id, account_label, metadata_json, status, last_error, updated_at
         FROM oauth_connection WHERE provider=?",
        [provider],
        |r| {
            Ok(StoredConnection {
                client_id: r.get(0)?,
                client_secret: r.get(1)?,
                access_token: r.get(2)?,
                refresh_token: r.get(3)?,
                token_type: r.get(4)?,
                scope: r.get(5)?,
                expires_at: r.get(6)?,
                account_id: r.get(7)?,
                account_label: r.get(8)?,
                metadata_json: r.get(9)?,
                status: r.get(10)?,
                last_error: r.get(11)?,
                updated_at: r.get(12)?,
            })
        },
    )
    .optional()
    .map_err(Into::into)
}

fn effective_credentials(
    spec: &ProviderSpec,
    stored: Option<&StoredConnection>,
) -> (String, String, bool) {
    let env_id = std::env::var(spec.env_client_id).unwrap_or_default();
    let env_secret = std::env::var(spec.env_client_secret).unwrap_or_default();
    let db_id = stored.map(|s| s.client_id.as_str()).unwrap_or_default();
    let db_secret = stored.map(|s| s.client_secret.as_str()).unwrap_or_default();

    let client_id = if !db_id.trim().is_empty() {
        db_id.trim().to_string()
    } else {
        env_id.trim().to_string()
    };
    let client_secret = if !db_secret.trim().is_empty() {
        db_secret.trim().to_string()
    } else {
        env_secret.trim().to_string()
    };
    let from_env = db_id.trim().is_empty() && !env_id.trim().is_empty();
    (client_id, client_secret, from_env)
}

pub fn list_connectors(db: &Connection) -> Result<Value> {
    let mut sync_map: HashMap<String, Value> = HashMap::new();
    for row in store::rows(db, "SELECT * FROM sync_state", [])? {
        if let Some(src) = row["source"].as_str() {
            sync_map.insert(src.to_string(), row);
        }
    }

    let mut providers = Vec::with_capacity(PROVIDERS.len());
    for spec in PROVIDERS {
        let stored = load_stored(db, spec.id)?;
        let (client_id, client_secret, from_env) = effective_credentials(spec, stored.as_ref());
        let has_client_id = !client_id.is_empty();
        let has_client_secret = !client_secret.is_empty();
        let configured = has_client_id && (!spec.requires_client_secret || has_client_secret);
        let status = stored
            .as_ref()
            .map(|s| s.status.as_str())
            .unwrap_or("disconnected");
        let connected =
            status == "connected" && stored.as_ref().is_some_and(|s| !s.access_token.is_empty());

        let sync_state = sync_map.get(spec.id).cloned().unwrap_or(Value::Null);
        let event_count: i64 = db.query_row(
            "SELECT count(*) FROM event WHERE source=?1 OR source LIKE ?2",
            params![spec.id, format!("{}_%", spec.id)],
            |r| r.get(0),
        )?;

        providers.push(json!({
            "provider": spec.id,
            "name": spec.name,
            "subtitle": spec.subtitle,
            "capabilities": spec.capabilities,
            "scopes": spec.scopes,
            "redirect_uri": redirect_uri(spec.id),
            "docs_url": spec.docs_url,
            "env_client_id": spec.env_client_id,
            "env_client_secret": spec.env_client_secret,
            "requires_client_secret": spec.requires_client_secret,
            "supports_manual_token": spec.supports_manual_token,
            "client_id": client_id,
            "has_client_id": has_client_id,
            "has_client_secret": has_client_secret,
            "credentials_from_env": from_env,
            "configured": configured,
            "connected": connected,
            "status": status,
            "account_id": stored.as_ref().map(|s| s.account_id.as_str()).unwrap_or(""),
            "account_label": stored.as_ref().map(|s| s.account_label.as_str()).unwrap_or(""),
            "expires_at": stored.as_ref().and_then(|s| s.expires_at),
            "last_error": stored.as_ref().and_then(|s| s.last_error.clone()),
            "updated_at": stored.as_ref().map(|s| s.updated_at),
            "event_count": event_count,
            "sync_state": sync_state,
        }));
    }

    let local_sources = store::rows(
        db,
        "SELECT * FROM sync_state WHERE source NOT IN ('google','github','slack','notion','linear') ORDER BY source",
        [],
    )?;

    Ok(json!({
        "oauth_port": oauth_port(),
        "providers": providers,
        "local_sync_state": local_sources,
    }))
}

pub fn configure_connection(
    db: &Connection,
    provider: &str,
    client_id: &str,
    client_secret: Option<&str>,
) -> Result<()> {
    let spec = provider_spec(provider)?;
    let client_id = client_id.trim();
    ensure!(client_id.len() <= 512, "Client ID is too long");
    let existing = load_stored(db, spec.id)?;
    let secret = match client_secret {
        Some(val) if !val.trim().is_empty() => val.trim().to_string(),
        Some(_) => String::new(),
        None => existing.map(|e| e.client_secret).unwrap_or_default(),
    };
    ensure!(secret.len() <= 1024, "Client secret is too long");
    db.execute(
        "INSERT INTO oauth_connection(provider, client_id, client_secret, updated_at)
         VALUES(?1, ?2, ?3, unixepoch())
         ON CONFLICT(provider) DO UPDATE SET
            client_id=excluded.client_id,
            client_secret=CASE WHEN ?4 THEN excluded.client_secret ELSE oauth_connection.client_secret END,
            last_error=NULL,
            updated_at=unixepoch()",
        params![spec.id, client_id, secret, client_secret.is_some()],
    )?;
    Ok(())
}

pub fn set_manual_token(
    db: &Connection,
    provider: &str,
    access_token: &str,
    account_label: Option<&str>,
) -> Result<()> {
    let spec = provider_spec(provider)?;
    ensure!(
        spec.supports_manual_token,
        "{} requires OAuth authorization",
        spec.name
    );
    let token = access_token.trim();
    ensure!(!token.is_empty() && token.len() <= 4096, "Invalid token");
    let label = account_label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Personal access token");
    db.execute(
        "INSERT INTO oauth_connection(provider, access_token, refresh_token, token_type, account_label, status, last_error, updated_at)
         VALUES(?1, ?2, '', 'Bearer', ?3, 'connected', NULL, unixepoch())
         ON CONFLICT(provider) DO UPDATE SET
            access_token=excluded.access_token,
            refresh_token='',
            token_type='Bearer',
            expires_at=NULL,
            account_label=excluded.account_label,
            status='connected',
            last_error=NULL,
            updated_at=unixepoch()",
        params![spec.id, token, label],
    )?;
    Ok(())
}

pub fn disconnect_connection(db: &Connection, provider: &str) -> Result<()> {
    let spec = provider_spec(provider)?;
    db.execute(
        "UPDATE oauth_connection
         SET access_token='', refresh_token='', scope='', expires_at=NULL,
             account_id='', account_label='', metadata_json='{}',
             status='disconnected', last_error=NULL, updated_at=unixepoch()
         WHERE provider=?",
        [spec.id],
    )?;
    Ok(())
}

struct TokenRecord<'a> {
    provider: &'a str,
    access_token: &'a str,
    refresh_token: Option<&'a str>,
    token_type: &'a str,
    scope: &'a str,
    expires_at: Option<i64>,
    account_id: &'a str,
    account_label: &'a str,
    metadata: &'a Value,
}

fn save_tokens(db: &Connection, rec: &TokenRecord<'_>) -> Result<()> {
    db.execute(
        "INSERT INTO oauth_connection(
            provider, access_token, refresh_token, token_type, scope, expires_at,
            account_id, account_label, metadata_json, status, last_error, updated_at
         ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'connected',NULL,unixepoch())
         ON CONFLICT(provider) DO UPDATE SET
            access_token=excluded.access_token,
            refresh_token=CASE WHEN excluded.refresh_token <> '' THEN excluded.refresh_token ELSE oauth_connection.refresh_token END,
            token_type=excluded.token_type,
            scope=CASE WHEN excluded.scope <> '' THEN excluded.scope ELSE oauth_connection.scope END,
            expires_at=excluded.expires_at,
            account_id=CASE WHEN excluded.account_id <> '' THEN excluded.account_id ELSE oauth_connection.account_id END,
            account_label=CASE WHEN excluded.account_label <> '' THEN excluded.account_label ELSE oauth_connection.account_label END,
            metadata_json=excluded.metadata_json,
            status='connected',
            last_error=NULL,
            updated_at=unixepoch()",
        params![
            rec.provider,
            rec.access_token,
            rec.refresh_token.unwrap_or_default(),
            rec.token_type,
            rec.scope,
            rec.expires_at,
            rec.account_id,
            rec.account_label,
            serde_json::to_string(rec.metadata)?
        ],
    )?;
    Ok(())
}

fn record_error(db: &Connection, provider: &str, message: &str) {
    let _ = db.execute(
        "INSERT INTO oauth_connection(provider, status, last_error, updated_at)
         VALUES(?1, 'error', ?2, unixepoch())
         ON CONFLICT(provider) DO UPDATE SET
            status=CASE WHEN access_token <> '' THEN status ELSE 'error' END,
            last_error=excluded.last_error,
            updated_at=unixepoch()",
        params![provider, message],
    );
}

#[cfg(feature = "server")]
fn random_url_token(byte_len: usize) -> Result<String> {
    let rng = SystemRandom::new();
    let mut buf = vec![0u8; byte_len];
    rng.fill(&mut buf)
        .map_err(|_| anyhow!("Could not generate random bytes"))?;
    Ok(URL_SAFE_NO_PAD.encode(&buf))
}

#[cfg(feature = "server")]
pub fn pkce_s256_challenge(verifier: &str) -> String {
    let hash = digest::digest(&digest::SHA256, verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash.as_ref())
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 16);
    for b in input.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn build_query(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .filter(|(_, v)| !v.is_empty())
        .map(|(k, v)| format!("{}={}", percent_encode(k), percent_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

#[cfg(feature = "server")]
pub fn start_oauth(db: &Connection, provider: &str) -> Result<Value> {
    let spec = provider_spec(provider)?;
    let stored = load_stored(db, spec.id)?;
    let (client_id, client_secret, _) = effective_credentials(spec, stored.as_ref());
    ensure!(
        !client_id.is_empty(),
        "Configure Client ID for {} first (or set {})",
        spec.name,
        spec.env_client_id
    );
    if spec.requires_client_secret {
        ensure!(
            !client_secret.is_empty(),
            "Configure Client Secret for {} first (or set {})",
            spec.name,
            spec.env_client_secret
        );
    }

    let state = random_url_token(24)?;
    let code_verifier = random_url_token(48)?;
    let code_challenge = pkce_s256_challenge(&code_verifier);
    let callback = redirect_uri(spec.id);
    let now = bucket::now();

    {
        let mut guard = PENDING_STATES
            .lock()
            .map_err(|_| anyhow!("OAuth state lock poisoned"))?;
        guard.retain(|_, v| now - v.created_at < 600);
        guard.insert(
            state.clone(),
            PendingAuth {
                provider: spec.id.to_string(),
                code_verifier,
                redirect_uri: callback.clone(),
                created_at: now,
            },
        );
    }

    let mut params_vec: Vec<(&str, &str)> = vec![
        ("client_id", &client_id),
        ("redirect_uri", &callback),
        ("response_type", "code"),
        ("state", &state),
    ];
    if !spec.scopes.is_empty() {
        if spec.uses_user_scope {
            params_vec.push(("user_scope", spec.scopes));
        } else {
            params_vec.push(("scope", spec.scopes));
        }
    }
    if spec.uses_pkce {
        params_vec.push(("code_challenge", &code_challenge));
        params_vec.push(("code_challenge_method", "S256"));
    }
    for (k, v) in spec.extra_auth_params {
        params_vec.push((k, v));
    }

    let authorize_url = format!("{}?{}", spec.auth_url, build_query(&params_vec));

    db.execute(
        "INSERT INTO oauth_connection(provider, status, last_error, updated_at)
         VALUES(?1, 'pending', NULL, unixepoch())
         ON CONFLICT(provider) DO UPDATE SET
            status=CASE WHEN access_token <> '' THEN 'connected' ELSE 'pending' END,
            last_error=NULL,
            updated_at=unixepoch()",
        [spec.id],
    )?;

    Ok(json!({
        "provider": spec.id,
        "authorize_url": authorize_url,
        "redirect_uri": callback,
        "state": state,
    }))
}

#[cfg(feature = "server")]
#[derive(Debug, Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

#[cfg(feature = "server")]
fn callback_html(ok: bool, title: &str, detail: &str) -> Html<String> {
    let color = if ok { "#16a34a" } else { "#dc2626" };
    let esc = |s: &str| {
        s.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('"', "&quot;")
    };
    Html(format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>Gotham OAuth</title>
<style>
  body {{ font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", sans-serif; margin: 0; min-height: 100vh; display: grid; place-items: center; background: #09090b; color: #fafafa; padding: 24px; }}
  main {{ max-width: 460px; border: 1px solid #27272a; border-radius: 12px; padding: 28px; background: #111114; }}
  .dot {{ display: inline-block; width: 10px; height: 10px; border-radius: 99px; background: {color}; margin-right: 8px; }}
  h1 {{ font-size: 18px; margin: 0 0 10px; display: flex; align-items: center; }}
  p {{ color: #a1a1aa; font-size: 14px; line-height: 1.5; margin: 0; }}
</style>
</head>
<body>
  <main>
    <h1><span class="dot"></span>{}</h1>
    <p>{}</p>
  </main>
</body>
</html>"#,
        esc(title),
        esc(detail)
    ))
}

#[cfg(feature = "server")]
async fn oauth_callback_handler(
    State(workspace): State<Workspace>,
    AxumPath(provider): AxumPath<String>,
    Query(query): Query<CallbackQuery>,
) -> impl IntoResponse {
    if let Some(err) = query.error {
        let msg = query
            .error_description
            .filter(|s| !s.is_empty())
            .unwrap_or(err);
        if let Ok(db) = store::open(&workspace.db) {
            record_error(&db, &provider, &msg);
        }
        return (
            StatusCode::BAD_REQUEST,
            callback_html(
                false,
                "Authorization declined",
                &format!("Provider returned an error: {msg}. You can close this tab."),
            ),
        );
    }

    let (Some(code), Some(state)) = (query.code, query.state) else {
        return (
            StatusCode::BAD_REQUEST,
            callback_html(
                false,
                "Missing OAuth parameters",
                "Expected code and state parameters in callback URL.",
            ),
        );
    };

    let pending = {
        let mut guard = match PENDING_STATES.lock() {
            Ok(g) => g,
            Err(_) => {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    callback_html(false, "Internal error", "OAuth state store unavailable."),
                );
            }
        };
        guard.remove(&state)
    };

    let Some(pending) = pending else {
        return (
            StatusCode::BAD_REQUEST,
            callback_html(
                false,
                "Expired or invalid OAuth state",
                "Start the connection again from Gotham Connectors.",
            ),
        );
    };

    if pending.provider != provider || bucket::now() - pending.created_at > 600 {
        return (
            StatusCode::BAD_REQUEST,
            callback_html(
                false,
                "State mismatch or timeout",
                "Start the connection again from Gotham Connectors.",
            ),
        );
    }

    match exchange_code_and_store(&workspace, &provider, &code, &pending).await {
        Ok(label) => (
            StatusCode::OK,
            callback_html(
                true,
                &format!("Connected {provider}"),
                &format!(
                    "Authorized {label}. Return to Gotham and click Sync to pull events into your bucket."
                ),
            ),
        ),
        Err(err) => {
            let msg = format!("{err:#}");
            if let Ok(db) = store::open(&workspace.db) {
                record_error(&db, &provider, &msg);
            }
            (
                StatusCode::BAD_GATEWAY,
                callback_html(false, "Token exchange failed", &msg),
            )
        }
    }
}

#[cfg(feature = "server")]
async fn exchange_code_and_store(
    workspace: &Workspace,
    provider: &str,
    code: &str,
    pending: &PendingAuth,
) -> Result<String> {
    let spec = provider_spec(provider)?;
    let (client_id, client_secret) = {
        let db = store::open(&workspace.db)?;
        let stored = load_stored(&db, spec.id)?;
        let (id, secret, _) = effective_credentials(spec, stored.as_ref());
        (id, secret)
    };

    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("Gotham/0.1")
        .build()?;

    let payload: Value = if spec.uses_basic_auth {
        let res = client
            .post(spec.token_url)
            .basic_auth(&client_id, Some(&client_secret))
            .header("Accept", "application/json")
            .json(&json!({
                "grant_type": "authorization_code",
                "code": code,
                "redirect_uri": pending.redirect_uri,
            }))
            .send()
            .await
            .context("Token request failed")?;
        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            bail!("Token endpoint returned {status}: {text}");
        }
        res.json().await.context("Invalid token JSON")?
    } else {
        let mut form: Vec<(&str, String)> = vec![
            ("grant_type", "authorization_code".into()),
            ("code", code.into()),
            ("redirect_uri", pending.redirect_uri.clone()),
            ("client_id", client_id.clone()),
        ];
        if !client_secret.is_empty() {
            form.push(("client_secret", client_secret.clone()));
        }
        if spec.uses_pkce {
            form.push(("code_verifier", pending.code_verifier.clone()));
        }
        let res = client
            .post(spec.token_url)
            .header("Accept", "application/json")
            .form(&form)
            .send()
            .await
            .context("Token request failed")?;
        if !res.status().is_success() {
            let status = res.status();
            let text = res.text().await.unwrap_or_default();
            bail!("Token endpoint returned {status}: {text}");
        }
        res.json().await.context("Invalid token JSON")?
    };

    if spec.id == "slack" && payload["ok"] == json!(false) {
        bail!(
            "Slack OAuth failed: {}",
            payload["error"].as_str().unwrap_or("unknown_error")
        );
    }
    if let Some(err) = payload["error"].as_str()
        && !err.is_empty()
    {
        let desc = payload["error_description"].as_str().unwrap_or(err);
        bail!("OAuth error: {desc}");
    }

    let (access_token, refresh_token, scope, expires_in, mut account_id, mut account_label) =
        if spec.id == "slack" {
            let authed = &payload["authed_user"];
            let token = authed["access_token"]
                .as_str()
                .or_else(|| payload["access_token"].as_str())
                .context("Missing Slack access_token")?
                .to_string();
            let refresh = authed["refresh_token"]
                .as_str()
                .or_else(|| payload["refresh_token"].as_str())
                .map(str::to_string);
            let scope = authed["scope"]
                .as_str()
                .or_else(|| payload["scope"].as_str())
                .unwrap_or("")
                .to_string();
            let exp = authed["expires_in"]
                .as_i64()
                .or_else(|| payload["expires_in"].as_i64());
            let team = payload["team"]["name"]
                .as_str()
                .unwrap_or("Slack workspace");
            let uid = authed["id"].as_str().unwrap_or("");
            (
                token,
                refresh,
                scope,
                exp,
                uid.to_string(),
                team.to_string(),
            )
        } else if spec.id == "notion" {
            let token = payload["access_token"]
                .as_str()
                .context("Missing Notion access_token")?
                .to_string();
            let workspace_name = payload["workspace_name"]
                .as_str()
                .unwrap_or("Notion workspace")
                .to_string();
            let workspace_id = payload["workspace_id"].as_str().unwrap_or("").to_string();
            (
                token,
                None,
                String::new(),
                None,
                workspace_id,
                workspace_name,
            )
        } else {
            let token = payload["access_token"]
                .as_str()
                .context("Missing access_token in OAuth response")?
                .to_string();
            let refresh = payload["refresh_token"].as_str().map(str::to_string);
            let scope = payload["scope"].as_str().unwrap_or("").to_string();
            let exp = payload["expires_in"].as_i64();
            (token, refresh, scope, exp, String::new(), String::new())
        };

    let token_type = payload["token_type"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("Bearer");
    let expires_at = expires_in.map(|sec| bucket::now() + sec);

    // Fetch human-readable account label if not already returned in token payload.
    if account_label.is_empty()
        && let Ok((id, label)) = fetch_account_identity(&client, spec.id, &access_token).await
    {
        account_id = id;
        account_label = label;
    }
    if account_label.is_empty() {
        account_label = format!("{} account", spec.name);
    }

    let db = store::open(&workspace.db)?;
    save_tokens(
        &db,
        &TokenRecord {
            provider: spec.id,
            access_token: &access_token,
            refresh_token: refresh_token.as_deref(),
            token_type,
            scope: &scope,
            expires_at,
            account_id: &account_id,
            account_label: &account_label,
            metadata: &json!({ "connected_via": "oauth2" }),
        },
    )?;
    Ok(account_label)
}

#[cfg(feature = "server")]
async fn fetch_account_identity(
    client: &Client,
    provider: &str,
    token: &str,
) -> Result<(String, String)> {
    match provider {
        "google" => {
            let res: Value = client
                .get("https://www.googleapis.com/oauth2/v2/userinfo")
                .bearer_auth(token)
                .send()
                .await?
                .json()
                .await?;
            let id = res["id"].as_str().unwrap_or("").to_string();
            let label = res["email"]
                .as_str()
                .or_else(|| res["name"].as_str())
                .unwrap_or("Google")
                .to_string();
            Ok((id, label))
        }
        "github" => {
            let res: Value = client
                .get("https://api.github.com/user")
                .bearer_auth(token)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await?
                .json()
                .await?;
            let id = res["id"].to_string();
            let login = res["login"].as_str().unwrap_or("github").to_string();
            Ok((id, format!("@{login}")))
        }
        "linear" => {
            let res: Value = client
                .post("https://api.linear.app/graphql")
                .bearer_auth(token)
                .json(&json!({"query": "{ viewer { id name email } }"}))
                .send()
                .await?
                .json()
                .await?;
            let viewer = &res["data"]["viewer"];
            let id = viewer["id"].as_str().unwrap_or("").to_string();
            let label = viewer["email"]
                .as_str()
                .or_else(|| viewer["name"].as_str())
                .unwrap_or("Linear")
                .to_string();
            Ok((id, label))
        }
        _ => Ok((String::new(), String::new())),
    }
}

#[cfg(feature = "server")]
async fn ensure_fresh_token(
    client: &Client,
    workspace: &Workspace,
    provider: &str,
) -> Result<String> {
    let spec = provider_spec(provider)?;
    let (stored, client_id, client_secret) = {
        let db = store::open(&workspace.db)?;
        let stored = load_stored(&db, spec.id)?
            .filter(|s| !s.access_token.is_empty())
            .with_context(|| format!("{} is not connected", spec.name))?;
        let (id, secret, _) = effective_credentials(spec, Some(&stored));
        (stored, id, secret)
    };

    let needs_refresh = stored
        .expires_at
        .is_some_and(|exp| exp <= bucket::now() + 90)
        && !stored.refresh_token.is_empty();

    if !needs_refresh {
        return Ok(stored.access_token);
    }

    let mut form = vec![
        ("grant_type", "refresh_token".to_string()),
        ("refresh_token", stored.refresh_token.clone()),
        ("client_id", client_id),
    ];
    if !client_secret.is_empty() {
        form.push(("client_secret", client_secret));
    }

    let res = client
        .post(spec.token_url)
        .header("Accept", "application/json")
        .form(&form)
        .send()
        .await
        .context("Token refresh request failed")?;
    if !res.status().is_success() {
        let status = res.status();
        let text = res.text().await.unwrap_or_default();
        bail!("Token refresh failed ({status}): {text}");
    }
    let payload: Value = res.json().await.context("Invalid refresh JSON")?;
    let new_token = payload["access_token"]
        .as_str()
        .context("Missing access_token in refresh response")?
        .to_string();
    let new_refresh = payload["refresh_token"].as_str();
    let expires_at = payload["expires_in"]
        .as_i64()
        .map(|sec| bucket::now() + sec);

    let db = store::open(&workspace.db)?;
    save_tokens(
        &db,
        &TokenRecord {
            provider: spec.id,
            access_token: &new_token,
            refresh_token: new_refresh,
            token_type: &stored.token_type,
            scope: payload["scope"].as_str().unwrap_or(&stored.scope),
            expires_at,
            account_id: &stored.account_id,
            account_label: &stored.account_label,
            metadata: &serde_json::from_str(&stored.metadata_json).unwrap_or_else(|_| json!({})),
        },
    )?;
    Ok(new_token)
}

#[derive(Debug, Default, Serialize)]
pub struct ConnectorSyncResult {
    pub provider: String,
    pub ingested: usize,
    pub entities_upserted: usize,
    pub error: Option<String>,
}

fn record_sync_state(db: &Connection, source: &str, count: usize, err: Option<&str>) -> Result<()> {
    db.execute(
        "INSERT INTO sync_state(source, last_synced_at, last_count, last_error)
         VALUES(?1, unixepoch(), ?2, ?3)
         ON CONFLICT(source) DO UPDATE SET
            last_synced_at=excluded.last_synced_at,
            last_count=excluded.last_count,
            last_error=excluded.last_error",
        params![source, i64::try_from(count).unwrap_or(0), err],
    )?;
    Ok(())
}

fn parse_rfc3339_ts(db: &Connection, iso: &str) -> i64 {
    db.query_row("SELECT unixepoch(?)", [iso], |r| r.get::<_, Option<i64>>(0))
        .ok()
        .flatten()
        .unwrap_or_else(bucket::now)
}

fn ingest_connector_batch(
    db: &mut Connection,
    provider: &str,
    events: &[bucket::EventInput],
    entities: &[ontology::EntityInput],
    edges: &[(String, String, String)], // (from_canonical_key, to_canonical_key, relation)
) -> Result<(usize, usize)> {
    let tx = db.transaction()?;
    for ev in events {
        bucket::ingest_event(&tx, ev)?;
    }
    for ent in entities {
        let _ = ontology::write_entity(&tx, ent, true);
    }
    for (from_key, to_key, relation) in edges {
        let from_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM entity WHERE canonical_key=?",
                [from_key],
                |r| r.get(0),
            )
            .optional()?;
        let to_id: Option<i64> = tx
            .query_row(
                "SELECT id FROM entity WHERE canonical_key=?",
                [to_key],
                |r| r.get(0),
            )
            .optional()?;
        if let (Some(from_id), Some(to_id)) = (from_id, to_id)
            && from_id != to_id
        {
            let _ = ontology::link_entities(
                &tx,
                &ontology::EdgeInput {
                    from_entity_id: from_id,
                    to_entity_id: to_id,
                    relation: relation.clone(),
                    confidence: Some(0.9),
                    evidence_event_id: None,
                    notes: Some(format!("Synced from {provider}")),
                },
            );
        }
    }
    record_sync_state(&tx, provider, events.len(), None)?;
    tx.commit()?;
    Ok((events.len(), entities.len()))
}

#[cfg(feature = "server")]
pub async fn sync_provider(workspace: &Workspace, provider: &str) -> Result<ConnectorSyncResult> {
    let spec = provider_spec(provider)?;
    let client = Client::builder()
        .timeout(Duration::from_secs(30))
        .user_agent("Gotham/0.1")
        .build()?;

    let outcome: Result<(usize, usize)> = async {
        let token = ensure_fresh_token(&client, workspace, spec.id).await?;
        let (events, entities, edges) = match spec.id {
            "google" => fetch_google(&client, workspace, &token).await?,
            "github" => fetch_github(&client, workspace, &token).await?,
            "slack" => fetch_slack(&client, &token).await?,
            "notion" => fetch_notion(&client, workspace, &token).await?,
            "linear" => fetch_linear(&client, workspace, &token).await?,
            _ => bail!("Unsupported provider"),
        };
        let mut db = store::open(&workspace.db)?;
        let res = ingest_connector_batch(&mut db, spec.id, &events, &entities, &edges)?;
        let _ = ontology::bootstrap_from_bucket(&mut db);
        Ok(res)
    }
    .await;

    match outcome {
        Ok((ingested, entities_upserted)) => Ok(ConnectorSyncResult {
            provider: spec.id.into(),
            ingested,
            entities_upserted,
            error: None,
        }),
        Err(err) => {
            let msg = format!("{err:#}");
            if let Ok(db) = store::open(&workspace.db) {
                let _ = record_sync_state(&db, spec.id, 0, Some(&msg));
                record_error(&db, spec.id, &msg);
            }
            Ok(ConnectorSyncResult {
                provider: spec.id.into(),
                ingested: 0,
                entities_upserted: 0,
                error: Some(msg),
            })
        }
    }
}

#[cfg(feature = "server")]
async fn fetch_google(
    client: &Client,
    workspace: &Workspace,
    token: &str,
) -> Result<(
    Vec<bucket::EventInput>,
    Vec<ontology::EntityInput>,
    Vec<(String, String, String)>,
)> {
    let db = store::open(&workspace.db)?;
    let mut events = Vec::new();
    let mut entities = Vec::new();
    let mut edges = Vec::new();

    // 1. Gmail recent messages (metadata + snippet)
    if let Ok(resp) = client
        .get("https://gmail.googleapis.com/gmail/v1/users/me/messages?maxResults=25")
        .bearer_auth(token)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(list) = resp.json::<Value>().await
        && let Some(msgs) = list["messages"].as_array()
    {
        for msg in msgs.iter().take(25) {
            let Some(id) = msg["id"].as_str() else {
                continue;
            };
            let url = format!(
                "https://gmail.googleapis.com/gmail/v1/users/me/messages/{id}?format=metadata&metadataHeaders=Subject&metadataHeaders=From&metadataHeaders=To&metadataHeaders=Date"
            );
            let Ok(detail_resp) = client.get(&url).bearer_auth(token).send().await else {
                continue;
            };
            if !detail_resp.status().is_success() {
                continue;
            }
            let Ok(detail) = detail_resp.json::<Value>().await else {
                continue;
            };
            let header = |name: &str| -> String {
                detail["payload"]["headers"]
                    .as_array()
                    .and_then(|hs| {
                        hs.iter().find(|h| {
                            h["name"]
                                .as_str()
                                .is_some_and(|n| n.eq_ignore_ascii_case(name))
                        })
                    })
                    .and_then(|h| h["value"].as_str())
                    .unwrap_or("")
                    .to_string()
            };
            let subject = header("Subject");
            let from = header("From");
            let to = header("To");
            let snippet = detail["snippet"].as_str().unwrap_or("");
            let occurred_at = detail["internalDate"]
                .as_str()
                .and_then(|ms| ms.parse::<i64>().ok())
                .map(|ms| ms / 1000)
                .unwrap_or_else(bucket::now);

            events.push(bucket::EventInput {
                source: "google_gmail".into(),
                kind: "email".into(),
                external_id: Some(format!("gmail:{id}")),
                occurred_at,
                title: if subject.is_empty() {
                    "(No subject)".into()
                } else {
                    subject
                },
                body: format!("From: {from}\nTo: {to}\n\n{snippet}"),
                payload: json!({
                    "id": id,
                    "thread_id": detail["threadId"],
                    "from": from,
                    "to": to,
                    "labels": detail["labelIds"],
                }),
            });
        }
    }

    // 2. Google Calendar events (past 7 days + next 14 days)
    let time_min = db
        .query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now', '-7 days')",
            [],
            |r| r.get::<_, String>(0),
        )
        .unwrap_or_default();
    let cal_url = format!(
        "https://www.googleapis.com/calendar/v3/calendars/primary/events?singleEvents=true&orderBy=startTime&maxResults=50&timeMin={}",
        percent_encode(&time_min)
    );
    if let Ok(resp) = client.get(&cal_url).bearer_auth(token).send().await
        && resp.status().is_success()
        && let Ok(cal) = resp.json::<Value>().await
        && let Some(items) = cal["items"].as_array()
    {
        for item in items {
            let Some(id) = item["id"].as_str() else {
                continue;
            };
            let start_str = item["start"]["dateTime"]
                .as_str()
                .or_else(|| item["start"]["date"].as_str())
                .unwrap_or("");
            let occurred_at = parse_rfc3339_ts(&db, start_str);
            let summary = item["summary"].as_str().unwrap_or("Calendar event");
            let description = item["description"].as_str().unwrap_or("");
            let attendees: Vec<String> = item["attendees"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|a| {
                            let email = a["email"].as_str()?;
                            let name = a["displayName"].as_str().unwrap_or(email);
                            entities.push(ontology::EntityInput {
                                kind: "person".into(),
                                name: name.into(),
                                aliases: vec![email.into()],
                                summary: None,
                                metadata: Some(
                                    json!({"email": email, "origin": "google_calendar"}),
                                ),
                            });
                            Some(format!("{name} <{email}>"))
                        })
                        .collect()
                })
                .unwrap_or_default();

            events.push(bucket::EventInput {
                source: "google_calendar".into(),
                kind: "meeting".into(),
                external_id: Some(format!("gcal:{id}")),
                occurred_at,
                title: summary.into(),
                body: if attendees.is_empty() {
                    description.into()
                } else {
                    format!("Attendees: {}\n{}", attendees.join(", "), description)
                },
                payload: json!({
                    "id": id,
                    "start": item["start"],
                    "end": item["end"],
                    "html_link": item["htmlLink"],
                    "location": item["location"],
                    "attendees": attendees,
                }),
            });
        }
    }

    // 3. Google Contacts (People API -> person & organization entities)
    if let Ok(resp) = client
        .get("https://people.googleapis.com/v1/people/me/connections?personFields=names,emailAddresses,organizations,phoneNumbers&pageSize=100")
        .bearer_auth(token)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(people) = resp.json::<Value>().await
        && let Some(conns) = people["connections"].as_array()
    {
        for person in conns {
            let Some(name) = person["names"][0]["displayName"].as_str() else {
                continue;
            };
            let emails: Vec<String> = person["emailAddresses"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|e| e["value"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();
            let org = person["organizations"][0]["name"].as_str();
            let title = person["organizations"][0]["title"].as_str();
            let summary = match (title, org) {
                (Some(t), Some(o)) => Some(format!("{t} at {o}")),
                (None, Some(o)) => Some(o.to_string()),
                (Some(t), None) => Some(t.to_string()),
                _ => None,
            };
            entities.push(ontology::EntityInput {
                kind: "person".into(),
                name: name.into(),
                aliases: emails.clone(),
                summary,
                metadata: Some(json!({"emails": emails, "origin": "google_contacts"})),
            });
            if let Some(org_name) = org
                && !org_name.trim().is_empty()
            {
                entities.push(ontology::EntityInput {
                    kind: "organization".into(),
                    name: org_name.into(),
                    aliases: vec![],
                    summary: None,
                    metadata: Some(json!({"origin": "google_contacts"})),
                });
                edges.push((
                    ontology::canonical_key("person", name),
                    ontology::canonical_key("organization", org_name),
                    "works_at".into(),
                ));
            }
        }
    }

    // 4. Google Tasks
    if let Ok(resp) = client
        .get("https://tasks.googleapis.com/tasks/v1/users/@me/lists")
        .bearer_auth(token)
        .send()
        .await
        && resp.status().is_success()
        && let Ok(lists) = resp.json::<Value>().await
        && let Some(task_lists) = lists["items"].as_array()
    {
        for list in task_lists.iter().take(10) {
            let Some(list_id) = list["id"].as_str() else {
                continue;
            };
            let list_title = list["title"].as_str().unwrap_or("Tasks");
            let url = format!(
                "https://tasks.googleapis.com/tasks/v1/lists/{list_id}/tasks?maxResults=50&showCompleted=true"
            );
            let Ok(t_resp) = client.get(&url).bearer_auth(token).send().await else {
                continue;
            };
            if !t_resp.status().is_success() {
                continue;
            }
            let Ok(t_json) = t_resp.json::<Value>().await else {
                continue;
            };
            if let Some(items) = t_json["items"].as_array() {
                for task in items {
                    let Some(id) = task["id"].as_str() else {
                        continue;
                    };
                    let title = task["title"].as_str().unwrap_or("");
                    if title.trim().is_empty() {
                        continue;
                    }
                    let updated = task["updated"].as_str().unwrap_or("");
                    events.push(bucket::EventInput {
                        source: "google_tasks".into(),
                        kind: "task".into(),
                        external_id: Some(format!("gtask:{id}")),
                        occurred_at: parse_rfc3339_ts(&db, updated),
                        title: title.into(),
                        body: format!(
                            "List: {list_title}\nStatus: {}\n{}",
                            task["status"].as_str().unwrap_or("needsAction"),
                            task["notes"].as_str().unwrap_or("")
                        ),
                        payload: task.clone(),
                    });
                }
            }
        }
    }

    Ok((events, entities, edges))
}

#[cfg(feature = "server")]
async fn fetch_github(
    client: &Client,
    workspace: &Workspace,
    token: &str,
) -> Result<(
    Vec<bucket::EventInput>,
    Vec<ontology::EntityInput>,
    Vec<(String, String, String)>,
)> {
    let db = store::open(&workspace.db)?;
    let mut events = Vec::new();
    let mut entities = Vec::new();
    let edges = Vec::new();

    // 1. Repositories
    let repos: Value = client
        .get("https://api.github.com/user/repos?sort=updated&per_page=50")
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if let Some(arr) = repos.as_array() {
        for repo in arr {
            let Some(full_name) = repo["full_name"].as_str() else {
                continue;
            };
            let name = repo["name"].as_str().unwrap_or(full_name);
            let pushed = repo["pushed_at"]
                .as_str()
                .or_else(|| repo["updated_at"].as_str())
                .unwrap_or("");
            entities.push(ontology::EntityInput {
                kind: "project".into(),
                name: name.into(),
                aliases: vec![full_name.into()],
                summary: repo["description"].as_str().map(str::to_string),
                metadata: Some(json!({
                    "url": repo["html_url"],
                    "language": repo["language"],
                    "origin": "github"
                })),
            });
            events.push(bucket::EventInput {
                source: "github".into(),
                kind: "repo".into(),
                external_id: Some(format!("gh:repo:{}", repo["id"])),
                occurred_at: parse_rfc3339_ts(&db, pushed),
                title: full_name.into(),
                body: repo["description"].as_str().unwrap_or("").into(),
                payload: json!({
                    "full_name": full_name,
                    "url": repo["html_url"],
                    "language": repo["language"],
                    "open_issues": repo["open_issues_count"],
                }),
            });
        }
    }

    // 2. Assigned / involved issues & PRs
    if let Ok(resp) = client
        .get("https://api.github.com/issues?filter=all&state=all&sort=updated&per_page=50")
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(issues) = resp.json::<Value>().await
        && let Some(arr) = issues.as_array()
    {
        for issue in arr {
            let Some(id) = issue["id"].as_i64() else {
                continue;
            };
            let is_pr = issue.get("pull_request").is_some();
            let repo_name = issue["repository"]["full_name"].as_str().unwrap_or("");
            let title = issue["title"].as_str().unwrap_or("Issue");
            let updated = issue["updated_at"].as_str().unwrap_or("");
            events.push(bucket::EventInput {
                source: "github".into(),
                kind: if is_pr { "pull_request" } else { "issue" }.into(),
                external_id: Some(format!("gh:issue:{id}")),
                occurred_at: parse_rfc3339_ts(&db, updated),
                title: format!("[{repo_name}] #{}: {title}", issue["number"]),
                body: issue["body"]
                    .as_str()
                    .unwrap_or("")
                    .chars()
                    .take(1200)
                    .collect(),
                payload: json!({
                    "number": issue["number"],
                    "state": issue["state"],
                    "repo": repo_name,
                    "url": issue["html_url"],
                    "author": issue["user"]["login"],
                }),
            });
        }
    }

    // 3. Notifications
    if let Ok(resp) = client
        .get("https://api.github.com/notifications?all=true&per_page=30")
        .bearer_auth(token)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        && resp.status().is_success()
        && let Ok(notifs) = resp.json::<Value>().await
        && let Some(arr) = notifs.as_array()
    {
        for notif in arr {
            let Some(id) = notif["id"].as_str() else {
                continue;
            };
            let repo_name = notif["repository"]["full_name"].as_str().unwrap_or("");
            let title = notif["subject"]["title"].as_str().unwrap_or("Notification");
            let updated = notif["updated_at"].as_str().unwrap_or("");
            events.push(bucket::EventInput {
                source: "github".into(),
                kind: "notification".into(),
                external_id: Some(format!("gh:notif:{id}")),
                occurred_at: parse_rfc3339_ts(&db, updated),
                title: format!("[{repo_name}] {title}"),
                body: format!(
                    "Reason: {} · Type: {}",
                    notif["reason"].as_str().unwrap_or(""),
                    notif["subject"]["type"].as_str().unwrap_or("")
                ),
                payload: notif.clone(),
            });
        }
    }

    Ok((events, entities, edges))
}

#[cfg(feature = "server")]
async fn fetch_slack(
    client: &Client,
    token: &str,
) -> Result<(
    Vec<bucket::EventInput>,
    Vec<ontology::EntityInput>,
    Vec<(String, String, String)>,
)> {
    let mut events = Vec::new();
    let mut entities = Vec::new();
    let edges = Vec::new();
    let mut user_names: HashMap<String, String> = HashMap::new();

    // 1. Users -> person entities
    if let Ok(resp) = client
        .get("https://slack.com/api/users.list?limit=200")
        .bearer_auth(token)
        .send()
        .await
        && let Ok(data) = resp.json::<Value>().await
        && data["ok"] == json!(true)
        && let Some(members) = data["members"].as_array()
    {
        for m in members {
            if m["deleted"] == json!(true) || m["is_bot"] == json!(true) {
                continue;
            }
            let Some(uid) = m["id"].as_str() else {
                continue;
            };
            let name = m["profile"]["real_name"]
                .as_str()
                .filter(|s| !s.is_empty())
                .or_else(|| m["name"].as_str())
                .unwrap_or(uid);
            user_names.insert(uid.to_string(), name.to_string());
            let mut aliases = Vec::new();
            if let Some(handle) = m["name"].as_str() {
                aliases.push(format!("@{handle}"));
            }
            if let Some(email) = m["profile"]["email"].as_str()
                && !email.is_empty()
            {
                aliases.push(email.into());
            }
            entities.push(ontology::EntityInput {
                kind: "person".into(),
                name: name.into(),
                aliases,
                summary: m["profile"]["title"].as_str().map(str::to_string),
                metadata: Some(json!({"slack_id": uid, "origin": "slack"})),
            });
        }
    }

    // 2. Channels & recent messages
    let convs: Value = client
        .get("https://slack.com/api/conversations.list?types=public_channel,private_channel,im,mpim&limit=25")
        .bearer_auth(token)
        .send()
        .await?
        .json()
        .await?;
    ensure!(
        convs["ok"] == json!(true),
        "Slack conversations.list failed: {}",
        convs["error"].as_str().unwrap_or("unknown")
    );
    if let Some(channels) = convs["channels"].as_array() {
        for ch in channels.iter().take(15) {
            let Some(cid) = ch["id"].as_str() else {
                continue;
            };
            let cname = ch["name"]
                .as_str()
                .map(|n| format!("#{n}"))
                .or_else(|| {
                    ch["user"]
                        .as_str()
                        .and_then(|u| user_names.get(u))
                        .map(|n| format!("DM with {n}"))
                })
                .unwrap_or_else(|| cid.to_string());

            let hist_url =
                format!("https://slack.com/api/conversations.history?channel={cid}&limit=15");
            let Ok(h_resp) = client.get(&hist_url).bearer_auth(token).send().await else {
                continue;
            };
            let Ok(h_json) = h_resp.json::<Value>().await else {
                continue;
            };
            if h_json["ok"] != json!(true) {
                continue;
            }
            if let Some(msgs) = h_json["messages"].as_array() {
                for msg in msgs {
                    let Some(ts) = msg["ts"].as_str() else {
                        continue;
                    };
                    let text = msg["text"].as_str().unwrap_or("");
                    if text.trim().is_empty() {
                        continue;
                    }
                    let occurred_at = ts
                        .split('.')
                        .next()
                        .and_then(|s| s.parse::<i64>().ok())
                        .unwrap_or_else(bucket::now);
                    let author = msg["user"]
                        .as_str()
                        .and_then(|u| user_names.get(u))
                        .cloned()
                        .unwrap_or_else(|| msg["user"].as_str().unwrap_or("user").to_string());
                    events.push(bucket::EventInput {
                        source: "slack".into(),
                        kind: "message".into(),
                        external_id: Some(format!("slack:{cid}:{ts}")),
                        occurred_at,
                        title: format!("{cname} · {author}"),
                        body: text.into(),
                        payload: json!({
                            "channel_id": cid,
                            "channel": cname,
                            "author": author,
                            "ts": ts,
                        }),
                    });
                }
            }
        }
    }

    Ok((events, entities, edges))
}

#[cfg(feature = "server")]
async fn fetch_notion(
    client: &Client,
    workspace: &Workspace,
    token: &str,
) -> Result<(
    Vec<bucket::EventInput>,
    Vec<ontology::EntityInput>,
    Vec<(String, String, String)>,
)> {
    let db = store::open(&workspace.db)?;
    let mut events = Vec::new();
    let mut entities = Vec::new();
    let edges = Vec::new();

    let res: Value = client
        .post("https://api.notion.com/v1/search")
        .bearer_auth(token)
        .header("Notion-Version", "2022-06-28")
        .json(&json!({
            "page_size": 50,
            "sort": { "direction": "descending", "timestamp": "last_edited_time" }
        }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    if let Some(results) = res["results"].as_array() {
        for item in results {
            let Some(id) = item["id"].as_str() else {
                continue;
            };
            let object = item["object"].as_str().unwrap_or("page");
            let title = extract_notion_title(item).unwrap_or_else(|| format!("Untitled {object}"));
            let edited = item["last_edited_time"].as_str().unwrap_or("");
            let url = item["url"].as_str().unwrap_or("");

            if object == "database" {
                entities.push(ontology::EntityInput {
                    kind: "topic".into(),
                    name: title.clone(),
                    aliases: vec![],
                    summary: Some("Notion database".into()),
                    metadata: Some(json!({"url": url, "origin": "notion"})),
                });
            }

            events.push(bucket::EventInput {
                source: "notion".into(),
                kind: object.into(),
                external_id: Some(format!("notion:{id}")),
                occurred_at: parse_rfc3339_ts(&db, edited),
                title,
                body: url.into(),
                payload: json!({
                    "id": id,
                    "object": object,
                    "url": url,
                    "last_edited_time": edited,
                }),
            });
        }
    }

    Ok((events, entities, edges))
}

fn extract_notion_title(item: &Value) -> Option<String> {
    if let Some(arr) = item["title"].as_array() {
        let joined: String = arr
            .iter()
            .filter_map(|t| t["plain_text"].as_str())
            .collect();
        if !joined.trim().is_empty() {
            return Some(joined.trim().to_string());
        }
    }
    if let Some(props) = item["properties"].as_object() {
        for prop in props.values() {
            if prop["type"] == "title"
                && let Some(arr) = prop["title"].as_array()
            {
                let joined: String = arr
                    .iter()
                    .filter_map(|t| t["plain_text"].as_str())
                    .collect();
                if !joined.trim().is_empty() {
                    return Some(joined.trim().to_string());
                }
            }
        }
    }
    None
}

#[cfg(feature = "server")]
async fn fetch_linear(
    client: &Client,
    workspace: &Workspace,
    token: &str,
) -> Result<(
    Vec<bucket::EventInput>,
    Vec<ontology::EntityInput>,
    Vec<(String, String, String)>,
)> {
    let db = store::open(&workspace.db)?;
    let mut events = Vec::new();
    let mut entities = Vec::new();
    let mut edges = Vec::new();

    let query = r#"{
        projects(first: 40) {
            nodes { id name description state url updatedAt }
        }
        issues(first: 60, orderBy: updatedAt) {
            nodes {
                id identifier title description url updatedAt priority
                state { name }
                assignee { name email }
                project { name }
                team { name key }
            }
        }
    }"#;

    let res: Value = client
        .post("https://api.linear.app/graphql")
        .bearer_auth(token)
        .json(&json!({ "query": query }))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;

    if let Some(errs) = res["errors"].as_array()
        && !errs.is_empty()
    {
        bail!(
            "Linear GraphQL error: {}",
            errs[0]["message"].as_str().unwrap_or("unknown")
        );
    }

    if let Some(projects) = res["data"]["projects"]["nodes"].as_array() {
        for proj in projects {
            let Some(name) = proj["name"].as_str() else {
                continue;
            };
            entities.push(ontology::EntityInput {
                kind: "project".into(),
                name: name.into(),
                aliases: vec![],
                summary: proj["description"].as_str().map(str::to_string),
                metadata: Some(json!({
                    "state": proj["state"],
                    "url": proj["url"],
                    "origin": "linear"
                })),
            });
        }
    }

    if let Some(issues) = res["data"]["issues"]["nodes"].as_array() {
        for issue in issues {
            let Some(id) = issue["id"].as_str() else {
                continue;
            };
            let ident = issue["identifier"].as_str().unwrap_or("");
            let title = issue["title"].as_str().unwrap_or("Issue");
            let state = issue["state"]["name"].as_str().unwrap_or("");
            let project_name = issue["project"]["name"].as_str();
            let updated = issue["updatedAt"].as_str().unwrap_or("");

            if let Some(assignee_name) = issue["assignee"]["name"].as_str() {
                let mut aliases = Vec::new();
                if let Some(email) = issue["assignee"]["email"].as_str() {
                    aliases.push(email.into());
                }
                entities.push(ontology::EntityInput {
                    kind: "person".into(),
                    name: assignee_name.into(),
                    aliases,
                    summary: None,
                    metadata: Some(json!({"origin": "linear"})),
                });
                if let Some(proj) = project_name {
                    edges.push((
                        ontology::canonical_key("person", assignee_name),
                        ontology::canonical_key("project", proj),
                        "works_on".into(),
                    ));
                }
            }

            events.push(bucket::EventInput {
                source: "linear".into(),
                kind: "issue".into(),
                external_id: Some(format!("linear:{id}")),
                occurred_at: parse_rfc3339_ts(&db, updated),
                title: format!("{ident} · {title}"),
                body: format!(
                    "State: {state}{}\n{}",
                    project_name
                        .map(|p| format!(" · Project: {p}"))
                        .unwrap_or_default(),
                    issue["description"]
                        .as_str()
                        .unwrap_or("")
                        .chars()
                        .take(1200)
                        .collect::<String>()
                ),
                payload: json!({
                    "identifier": ident,
                    "state": state,
                    "project": project_name,
                    "team": issue["team"]["name"],
                    "url": issue["url"],
                    "priority": issue["priority"],
                }),
            });
        }
    }

    Ok((events, entities, edges))
}

#[cfg(feature = "server")]
pub async fn handle(workspace: &Workspace, cmd: ConnectorCommand) -> Result<Value> {
    match cmd {
        ConnectorCommand::List => {
            let db = store::open(&workspace.db)?;
            list_connectors(&db)
        }
        ConnectorCommand::Configure {
            provider,
            client_id,
            client_secret,
        } => {
            let db = store::open(&workspace.db)?;
            configure_connection(&db, &provider, &client_id, client_secret.as_deref())?;
            list_connectors(&db)
        }
        ConnectorCommand::SetToken {
            provider,
            access_token,
            account_label,
        } => {
            let db = store::open(&workspace.db)?;
            set_manual_token(&db, &provider, &access_token, account_label.as_deref())?;
            list_connectors(&db)
        }
        ConnectorCommand::StartAuth { provider } => {
            let db = store::open(&workspace.db)?;
            start_oauth(&db, &provider)
        }
        ConnectorCommand::Disconnect { provider } => {
            let db = store::open(&workspace.db)?;
            disconnect_connection(&db, &provider)?;
            list_connectors(&db)
        }
        ConnectorCommand::Sync { provider } => {
            if provider == "all" {
                let connected: Vec<String> = {
                    let db = store::open(&workspace.db)?;
                    let mut stmt = db.prepare(
                        "SELECT provider FROM oauth_connection WHERE status='connected' AND access_token <> '' ORDER BY provider",
                    )?;
                    stmt.query_map([], |r| r.get(0))?
                        .collect::<Result<Vec<_>, _>>()?
                };
                let mut results = Vec::new();
                for p in connected {
                    results.push(sync_provider(workspace, &p).await?);
                }
                let db = store::open(&workspace.db)?;
                Ok(json!({
                    "results": results,
                    "connectors": list_connectors(&db)?,
                }))
            } else {
                let result = sync_provider(workspace, &provider).await?;
                let db = store::open(&workspace.db)?;
                Ok(json!({
                    "results": [result],
                    "connectors": list_connectors(&db)?,
                }))
            }
        }
    }
}

#[cfg(feature = "server")]
pub fn oauth_router(workspace: Workspace) -> Router {
    Router::new()
        .route("/oauth/callback/{provider}", get(oauth_callback_handler))
        .with_state(workspace)
}

#[cfg(feature = "server")]
pub fn spawn_oauth_callback_server(workspace: Workspace) {
    let explicit_port = std::env::var("GOTHAM_OAUTH_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok());
    if explicit_port == Some(0) {
        return;
    }
    let requested = explicit_port.unwrap_or(DEFAULT_OAUTH_PORT);
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(("127.0.0.1", requested)).await {
            Ok(l) => l,
            Err(err) => {
                eprintln!(
                    "Gotham OAuth callback listener unavailable on 127.0.0.1:{requested}: {err}"
                );
                return;
            }
        };
        let bound_port = listener.local_addr().map(|a| a.port()).unwrap_or(requested);
        ACTIVE_OAUTH_PORT.store(bound_port, Ordering::Relaxed);
        eprintln!(
            "Gotham OAuth callback listening at http://127.0.0.1:{bound_port}/oauth/callback/{{provider}}"
        );
        if let Err(err) = axum::serve(listener, oauth_router(workspace)).await {
            eprintln!("Gotham OAuth callback server stopped: {err}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn configure_and_list_never_exposes_secrets() -> Result<()> {
        let db = store::open(Path::new(":memory:"))?;
        configure_connection(&db, "google", "client-123", Some("super-secret"))?;
        configure_connection(&db, "github", "gh-id", Some("gh-secret"))?;
        set_manual_token(&db, "github", "ghp_secret_token", Some("@octocat"))?;

        let list = list_connectors(&db)?;
        let raw = serde_json::to_string(&list)?;
        assert!(!raw.contains("super-secret"));
        assert!(!raw.contains("gh-secret"));
        assert!(!raw.contains("ghp_secret_token"));

        let providers = list["providers"].as_array().unwrap();
        assert_eq!(providers.len(), 5);
        let google = providers
            .iter()
            .find(|p| p["provider"] == "google")
            .unwrap();
        assert_eq!(google["configured"], true);
        assert_eq!(google["has_client_secret"], true);
        assert_eq!(google["connected"], false);

        let github = providers
            .iter()
            .find(|p| p["provider"] == "github")
            .unwrap();
        assert_eq!(github["connected"], true);
        assert_eq!(github["account_label"], "@octocat");

        disconnect_connection(&db, "github")?;
        let after = list_connectors(&db)?;
        let github_after = after["providers"]
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["provider"] == "github")
            .unwrap();
        assert_eq!(github_after["connected"], false);
        assert_eq!(github_after["status"], "disconnected");
        Ok(())
    }

    #[cfg(feature = "server")]
    #[test]
    fn start_oauth_builds_pkce_url_and_tracks_state() -> Result<()> {
        let db = store::open(Path::new(":memory:"))?;
        assert!(start_oauth(&db, "google").is_err());
        configure_connection(&db, "google", "google-client-id", None)?;
        let started = start_oauth(&db, "google")?;
        let url = started["authorize_url"].as_str().unwrap();
        assert!(url.starts_with("https://accounts.google.com/o/oauth2/v2/auth?"));
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("access_type=offline"));
        assert!(url.contains("client_id=google-client-id"));
        let state = started["state"].as_str().unwrap();
        let guard = PENDING_STATES.lock().unwrap();
        assert_eq!(guard.get(state).unwrap().provider, "google");
        Ok(())
    }

    #[cfg(feature = "server")]
    #[test]
    fn pkce_s256_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            pkce_s256_challenge(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn ingest_connector_batch_persists_events_entities_and_edges() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        let events = vec![bucket::EventInput {
            source: "google_calendar".into(),
            kind: "meeting".into(),
            external_id: Some("gcal:1".into()),
            occurred_at: 1000,
            title: "Design review".into(),
            body: "With Ada Lovelace".into(),
            payload: json!({}),
        }];
        let entities = vec![
            ontology::EntityInput {
                kind: "person".into(),
                name: "Ada Lovelace".into(),
                aliases: vec!["ada@acme.io".into()],
                summary: Some("CTO at Acme".into()),
                metadata: None,
            },
            ontology::EntityInput {
                kind: "organization".into(),
                name: "Acme".into(),
                aliases: vec![],
                summary: None,
                metadata: None,
            },
        ];
        let edges = vec![(
            ontology::canonical_key("person", "Ada Lovelace"),
            ontology::canonical_key("organization", "Acme"),
            "works_at".into(),
        )];
        let (ev_count, ent_count) =
            ingest_connector_batch(&mut db, "google", &events, &entities, &edges)?;
        assert_eq!(ev_count, 1);
        assert_eq!(ent_count, 2);
        let ada = ontology::get_entity(&db, "ada@acme.io")?.unwrap();
        assert_eq!(ada["outgoing_edges"][0]["relation"], "works_at");
        assert_eq!(ada["outgoing_edges"][0]["to_name"], "Acme");
        Ok(())
    }
}
