use crate::{Workspace, store};
use anyhow::{Context, Result, anyhow, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Query, State},
    http::{HeaderMap, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use ring::{
    digest,
    rand::{SecureRandom, SystemRandom},
    signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey},
};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    io::Write,
    os::unix::fs::OpenOptionsExt,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

const PAIR_SESSION_TTL: Duration = Duration::from_secs(300);
const MAX_PAIR_SESSIONS: usize = 16;
const RP_ID: &str = "localhost";
const RP_NAME: &str = "Gotham";
const P256_SPKI_PREFIX: [u8; 26] = [
    0x30, 0x59, 0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a,
    0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07, 0x03, 0x42, 0x00,
];

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Summary,
    Capture {
        id: Uuid,
        title: String,
        project: String,
        notes: String,
        minutes: i64,
        decision: bool,
    },
    Sample {
        host: String,
    },
    Clear,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SessionQuery {
    session: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PairCompleteRequest {
    session_id: String,
    poll_secret: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum VerifyRequest {
    Create {
        session_id: String,
        credential_id: String,
        client_data_json: String,
        authenticator_data: String,
        public_key_spki: String,
        algorithm: i64,
    },
    Get {
        session_id: String,
        credential_id: String,
        client_data_json: String,
        authenticator_data: String,
        signature: String,
    },
}

fn ensure_passkey_schema(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS browser_passkey (
            credential_id TEXT PRIMARY KEY,
            public_key_spki BLOB NOT NULL,
            sign_count INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
        ) STRICT;",
    )?;
    Ok(())
}

fn handle(db: &mut Connection, request: Request) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let result = match request {
        Request::Summary => {
            let day: String = tx.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
            let next=store::queue(&tx,&day)?.into_iter().find(|t|t["done"].is_null() && t["paused"]==0 && t["later"]==0)
            .map(|t|json!({"title":t["title"],"reason":t["reason"],"project":t["project"],"minutes":t["minutes"]}));
            let sites = store::rows(
                &tx,
                "SELECT host, count(*) AS samples FROM browser_sample
                 WHERE minute >= unixepoch(?1, 'utc') / 60
                   AND minute < unixepoch(?1, '+1 day', 'utc') / 60
                 GROUP BY host ORDER BY samples DESC, host LIMIT 5",
                [day],
            )?;
            json!({"next":next,"projects":store::rows(&tx,"SELECT name FROM project WHERE paused=0 ORDER BY name",[])?,
                "sites":sites})
        }
        Request::Capture {
            id,
            title,
            project,
            notes,
            minutes,
            decision,
        } => {
            ensure!(
                !title.trim().is_empty() && notes.len() <= 50000,
                "Invalid capture"
            );
            let added = tx.execute(
                "INSERT INTO task(title,project,notes,minutes,decision,source,external_id)
                SELECT ?1,name,?3,?4,?5,'Browser',?6 FROM project WHERE name=?2 AND paused=0
                ON CONFLICT(external_id) DO NOTHING",
                params![
                    title.trim(),
                    project,
                    notes,
                    minutes,
                    decision,
                    format!("browser:{id}")
                ],
            )?;
            if added == 1 {
                tx.execute("UPDATE plan SET revision=revision+1", [])?;
            } else {
                ensure!(
                    tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM task WHERE external_id=?)",
                        [format!("browser:{id}")],
                        |r| r.get::<_, bool>(0)
                    )?,
                    "Unavailable project"
                );
            }
            json!({"added":added})
        }
        Request::Sample { host } => {
            ensure!(
                !host.is_empty()
                    && host.len() <= 253
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')),
                "Invalid host"
            );
            tx.execute(
                "INSERT OR IGNORE INTO browser_sample VALUES(unixepoch()/60,?)",
                [host],
            )?;
            json!({})
        }
        Request::Clear => {
            tx.execute("DELETE FROM browser_sample", [])?;
            tx.execute(
                "DELETE FROM event WHERE source='chrome' AND kind='browsing_hour'
                 AND external_id GLOB 'chrome:*:*'",
                [],
            )?;
            json!({})
        }
    };
    tx.commit()?;
    Ok(result)
}

fn token(workspace: &Workspace) -> Result<String> {
    let path = workspace.db.with_file_name("browser.key");
    if !path.exists() {
        let tmp = path.with_extension(Uuid::new_v4().to_string());
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        writeln!(file, "{}", Uuid::new_v4())?;
        let linked = fs::hard_link(&tmp, &path);
        fs::remove_file(tmp)?;
        if !path.exists() {
            linked?;
        }
    }
    Ok(Uuid::parse_str(fs::read_to_string(path)?.trim())?.to_string())
}

#[derive(Clone)]
struct PairSession {
    poll_secret: String,
    challenge: String,
    code: String,
    created_at: Instant,
    approved: bool,
}

#[derive(Clone)]
struct Bridge {
    workspace: Workspace,
    host: String,
    localhost_host: String,
    localhost_origin: String,
    port: u16,
    token: String,
    authorization: String,
    user_id: String,
    sessions: Arc<Mutex<HashMap<String, PairSession>>>,
}

fn prune_sessions(sessions: &mut HashMap<String, PairSession>) {
    let now = Instant::now();
    sessions.retain(|_, session| now.duration_since(session.created_at) <= PAIR_SESSION_TTL);
    while sessions.len() >= MAX_PAIR_SESSIONS {
        let Some(oldest) = sessions
            .iter()
            .min_by_key(|(_, session)| session.created_at)
            .map(|(id, _)| id.clone())
        else {
            break;
        };
        sessions.remove(&oldest);
    }
}

fn new_pair_session() -> Result<PairSession> {
    let rng = SystemRandom::new();
    let mut challenge_bytes = [0u8; 32];
    rng.fill(&mut challenge_bytes)
        .map_err(|_| anyhow!("Random generation failed"))?;
    let mut code_bytes = [0u8; 4];
    rng.fill(&mut code_bytes)
        .map_err(|_| anyhow!("Random generation failed"))?;
    let raw_code = u32::from_be_bytes(code_bytes) % 1_000_000;
    let code = format!("{:03} {:03}", raw_code / 1000, raw_code % 1000);
    Ok(PairSession {
        poll_secret: Uuid::new_v4().to_string(),
        challenge: URL_SAFE_NO_PAD.encode(challenge_bytes),
        code,
        created_at: Instant::now(),
        approved: false,
    })
}

fn valid_host(state: &Bridge, headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| h == state.host || h == state.localhost_host)
}

fn valid_localhost_host(state: &Bridge, headers: &HeaderMap) -> bool {
    headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| h == state.localhost_host)
}

fn is_extension_origin(headers: &HeaderMap) -> bool {
    headers
        .get(header::ORIGIN)
        .is_some_and(|v| v.as_bytes().starts_with(b"chrome-extension://"))
}

fn no_store_json(value: Value) -> Response {
    ([(header::CACHE_CONTROL, "no-store")], Json(value)).into_response()
}

fn parse_client_data(
    client_data_b64: &str,
    expected_type: &str,
    expected_challenge: &str,
    expected_origin: &str,
) -> Result<Vec<u8>> {
    let raw = URL_SAFE_NO_PAD
        .decode(client_data_b64)
        .context("Invalid clientDataJSON encoding")?;
    let parsed: Value = serde_json::from_slice(&raw).context("Invalid clientDataJSON")?;
    ensure!(
        parsed["type"].as_str() == Some(expected_type),
        "Unexpected WebAuthn type"
    );
    ensure!(
        parsed["challenge"].as_str() == Some(expected_challenge),
        "WebAuthn challenge mismatch"
    );
    ensure!(
        parsed["origin"].as_str() == Some(expected_origin),
        "WebAuthn origin mismatch"
    );
    Ok(raw)
}

fn parse_authenticator_data(auth_data_b64: &str) -> Result<(Vec<u8>, i64)> {
    let raw = URL_SAFE_NO_PAD
        .decode(auth_data_b64)
        .context("Invalid authenticatorData encoding")?;
    ensure!(raw.len() >= 37, "Truncated authenticatorData");
    let expected_rp_hash = digest::digest(&digest::SHA256, RP_ID.as_bytes());
    ensure!(
        raw[..32] == *expected_rp_hash.as_ref(),
        "WebAuthn RP ID hash mismatch"
    );
    let flags = raw[32];
    ensure!(
        (flags & 0x05) == 0x05,
        "User presence and user verification required"
    );
    let sign_count = i64::from(u32::from_be_bytes([raw[33], raw[34], raw[35], raw[36]]));
    Ok((raw, sign_count))
}

fn validate_p256_spki(spki: &[u8]) -> Result<()> {
    ensure!(
        spki.len() == 91 && spki.starts_with(&P256_SPKI_PREFIX) && spki[26] == 0x04,
        "Unsupported passkey public key format"
    );
    Ok(())
}

fn verify_passkey(
    db: &mut Connection,
    expected_challenge: &str,
    expected_origin: &str,
    request: VerifyRequest,
) -> Result<()> {
    ensure_passkey_schema(db)?;
    match request {
        VerifyRequest::Create {
            session_id: _,
            credential_id,
            client_data_json,
            authenticator_data,
            public_key_spki,
            algorithm,
        } => {
            ensure!(
                !credential_id.is_empty() && credential_id.len() <= 512,
                "Invalid credential ID"
            );
            ensure!(algorithm == -7, "Unsupported passkey algorithm");
            parse_client_data(
                &client_data_json,
                "webauthn.create",
                expected_challenge,
                expected_origin,
            )?;
            let (_auth_data, sign_count) = parse_authenticator_data(&authenticator_data)?;
            let spki = URL_SAFE_NO_PAD
                .decode(&public_key_spki)
                .context("Invalid public key encoding")?;
            validate_p256_spki(&spki)?;
            db.execute(
                "INSERT OR REPLACE INTO browser_passkey (credential_id, public_key_spki, sign_count)
                 VALUES (?1, ?2, ?3)",
                params![credential_id, spki, sign_count],
            )?;
            Ok(())
        }
        VerifyRequest::Get {
            session_id: _,
            credential_id,
            client_data_json,
            authenticator_data,
            signature,
        } => {
            ensure!(
                !credential_id.is_empty() && credential_id.len() <= 512,
                "Invalid credential ID"
            );
            let client_data_raw = parse_client_data(
                &client_data_json,
                "webauthn.get",
                expected_challenge,
                expected_origin,
            )?;
            let (auth_data_raw, sign_count) = parse_authenticator_data(&authenticator_data)?;
            let signature_raw = URL_SAFE_NO_PAD
                .decode(&signature)
                .context("Invalid signature encoding")?;
            let stored: Option<(Vec<u8>, i64)> = db
                .query_row(
                    "SELECT public_key_spki, sign_count FROM browser_passkey WHERE credential_id = ?1",
                    [&credential_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let (spki, stored_sign_count) =
                stored.ok_or_else(|| anyhow!("Unknown passkey credential"))?;
            validate_p256_spki(&spki)?;
            let client_data_hash = digest::digest(&digest::SHA256, &client_data_raw);
            let mut signed_data = Vec::with_capacity(auth_data_raw.len() + 32);
            signed_data.extend_from_slice(&auth_data_raw);
            signed_data.extend_from_slice(client_data_hash.as_ref());
            UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, &spki[26..])
                .verify(&signed_data, &signature_raw)
                .map_err(|_| anyhow!("Invalid passkey signature"))?;
            if (stored_sign_count > 0 || sign_count > 0) && sign_count <= stored_sign_count {
                anyhow::bail!("Replayed passkey counter");
            }
            db.execute(
                "UPDATE browser_passkey SET sign_count = ?2 WHERE credential_id = ?1",
                params![credential_id, sign_count],
            )?;
            Ok(())
        }
    }
}

async fn receive(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Json(request): Json<Request>,
) -> Result<Json<Value>, StatusCode> {
    if !valid_host(&state, &headers)
        || headers
            .get(header::AUTHORIZATION)
            .is_none_or(|v| v != &state.authorization)
        || headers
            .get(header::ORIGIN)
            .is_some_and(|v| !v.as_bytes().starts_with(b"chrome-extension://"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    tokio::task::spawn_blocking(move || {
        let mut db =
            store::open(&state.workspace.db).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        handle(&mut db, request)
            .map(Json)
            .map_err(|_| StatusCode::BAD_REQUEST)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

async fn status(State(state): State<Bridge>, headers: HeaderMap) -> Result<Response, StatusCode> {
    let origin_ok = headers.get(header::ORIGIN).is_none_or(|v| {
        v.as_bytes().starts_with(b"chrome-extension://") || v == state.localhost_origin.as_str()
    });
    if !valid_host(&state, &headers) || !origin_ok {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(no_store_json(json!({ "ok": true, "port": state.port })))
}

async fn pair_start(
    State(state): State<Bridge>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if !valid_host(&state, &headers) || !is_extension_origin(&headers) {
        return Err(StatusCode::FORBIDDEN);
    }
    let session_id = Uuid::new_v4().to_string();
    let session = new_pair_session().map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let poll_secret = session.poll_secret.clone();
    let code = session.code.clone();
    {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        prune_sessions(&mut sessions);
        sessions.insert(session_id.clone(), session);
    }
    Ok(no_store_json(json!({
        "session_id": session_id,
        "poll_secret": poll_secret,
        "code": code,
        "pair_url": format!("{}/browser/pair?session={}", state.localhost_origin, session_id),
    })))
}

async fn pair_complete(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Json(input): Json<PairCompleteRequest>,
) -> Result<Response, StatusCode> {
    if !valid_host(&state, &headers) || !is_extension_origin(&headers) {
        return Err(StatusCode::FORBIDDEN);
    }
    let mut sessions = state
        .sessions
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    prune_sessions(&mut sessions);
    let Some(session) = sessions.get(&input.session_id) else {
        return Err(StatusCode::NOT_FOUND);
    };
    if session.poll_secret != input.poll_secret {
        return Err(StatusCode::FORBIDDEN);
    }
    if session.approved {
        sessions.remove(&input.session_id);
        Ok(no_store_json(json!({
            "status": "approved",
            "token": state.token,
        })))
    } else {
        Ok(no_store_json(json!({ "status": "pending" })))
    }
}

async fn pair_page(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Query(query): Query<SessionQuery>,
) -> Result<Response, StatusCode> {
    let session_id = query
        .session
        .as_deref()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(StatusCode::BAD_REQUEST)?;
    if headers
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|h| h == state.host)
    {
        let target = format!(
            "{}/browser/pair?session={session_id}",
            state.localhost_origin
        );
        return Ok(Redirect::temporary(&target).into_response());
    }
    if !valid_localhost_host(&state, &headers) {
        return Err(StatusCode::FORBIDDEN);
    }
    let headers = [
        (header::CACHE_CONTROL, "no-store"),
        (
            header::CONTENT_SECURITY_POLICY,
            "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'",
        ),
    ];
    Ok((headers, Html(PAIR_HTML)).into_response())
}

async fn pair_options(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Query(query): Query<SessionQuery>,
) -> Result<Response, StatusCode> {
    let origin_ok = headers
        .get(header::ORIGIN)
        .is_none_or(|v| v == state.localhost_origin.as_str());
    if !valid_localhost_host(&state, &headers) || !origin_ok {
        return Err(StatusCode::FORBIDDEN);
    }
    let session_id = query
        .session
        .as_deref()
        .and_then(|s| Uuid::parse_str(s).ok())
        .ok_or(StatusCode::BAD_REQUEST)?
        .to_string();
    let (code, challenge) = {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        prune_sessions(&mut sessions);
        let Some(session) = sessions.get(&session_id) else {
            return Err(StatusCode::NOT_FOUND);
        };
        if session.approved {
            return Err(StatusCode::NOT_FOUND);
        }
        (session.code.clone(), session.challenge.clone())
    };
    let workspace = state.workspace.clone();
    let credential_ids = tokio::task::spawn_blocking(move || -> Result<Vec<String>> {
        let db = store::open(&workspace.db)?;
        ensure_passkey_schema(&db)?;
        let mut stmt =
            db.prepare("SELECT credential_id FROM browser_passkey ORDER BY created_at DESC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect::<rusqlite::Result<Vec<String>>>()
            .map_err(Into::into)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
    .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    Ok(no_store_json(json!({
        "code": code,
        "challenge": challenge,
        "rp_id": RP_ID,
        "rp_name": RP_NAME,
        "user_id": state.user_id,
        "credential_ids": credential_ids,
    })))
}

async fn pair_verify(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Json(request): Json<VerifyRequest>,
) -> Result<Response, StatusCode> {
    if !valid_localhost_host(&state, &headers)
        || headers
            .get(header::ORIGIN)
            .is_none_or(|v| v != state.localhost_origin.as_str())
    {
        return Err(StatusCode::FORBIDDEN);
    }
    let session_id = match &request {
        VerifyRequest::Create { session_id, .. } | VerifyRequest::Get { session_id, .. } => {
            session_id.clone()
        }
    };
    let challenge = {
        let mut sessions = state
            .sessions
            .lock()
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
        prune_sessions(&mut sessions);
        let Some(session) = sessions.get(&session_id) else {
            return Err(StatusCode::NOT_FOUND);
        };
        if session.approved {
            return Err(StatusCode::CONFLICT);
        }
        session.challenge.clone()
    };
    let workspace = state.workspace.clone();
    let expected_origin = state.localhost_origin.clone();
    tokio::task::spawn_blocking(move || {
        let mut db = store::open(&workspace.db).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        verify_passkey(&mut db, &challenge, &expected_origin, request)
            .map_err(|_| StatusCode::FORBIDDEN)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    let mut sessions = state
        .sessions
        .lock()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    prune_sessions(&mut sessions);
    let Some(session) = sessions.get_mut(&session_id) else {
        return Err(StatusCode::NOT_FOUND);
    };
    if session.approved {
        return Err(StatusCode::CONFLICT);
    }
    session.approved = true;
    Ok(no_store_json(json!({ "ok": true })))
}

const PAIR_HTML: &str = r##"<!doctype html>
<html lang="en">
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width,initial-scale=1" />
<title>Connect Gotham</title>
<style>
  :root {
    color-scheme: light dark;
    font: 14px/1.45 Arial, sans-serif;
    --line: color-mix(in srgb, CanvasText 18%, Canvas);
    --muted: color-mix(in srgb, CanvasText 70%, Canvas);
  }
  * { box-sizing: border-box; }
  body {
    margin: 0;
    min-height: 100vh;
    display: grid;
    place-items: center;
    padding: 20px;
    background: Canvas;
    color: CanvasText;
  }
  main {
    width: 100%;
    max-width: 340px;
    border: 1px solid var(--line);
    border-radius: 12px;
    padding: 20px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 14px;
  }
  h1 {
    font-size: 18px;
    letter-spacing: -0.4px;
    margin: 0;
  }
  p {
    margin: 8px 0;
    color: var(--muted);
  }
  .code {
    margin: 14px 0;
    padding: 10px 12px;
    border: 1px solid var(--line);
    border-radius: 8px;
    font-size: 20px;
    font-weight: 700;
    letter-spacing: 3px;
    text-align: center;
  }
  button {
    width: 100%;
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: 8px;
    border: 1px solid var(--line);
    background: Canvas;
    color: CanvasText;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  button.primary {
    background: CanvasText;
    color: Canvas;
    border-color: CanvasText;
  }
  button:disabled { opacity: 0.55; cursor: default; }
  .status {
    margin-top: 12px;
    font-size: 13px;
    color: CanvasText;
    min-height: 18px;
  }
</style>
<main>
  <header>
    <svg xmlns="http://www.w3.org/2000/svg" width="26" height="26" viewBox="0 0 32 32" aria-hidden="true">
      <rect width="32" height="32" rx="7.5" fill="#17181c"/>
      <path fill="none" stroke="#fff" stroke-width="2.25" stroke-linejoin="round"
        d="M10 6.5h12q1 0 1 1v1c0 3.8-4 5.3-7 7.5s-7 3.7-7 7.5v1q0 1 1 1h12q1 0 1-1v-1c0-3.8-4-5.3-7-7.5S9 12.3 9 8.5v-1q0-1 1-1Z"/>
    </svg>
    <h1>Connect Chrome Extension</h1>
  </header>
  <p id="subtitle">Checking Gotham pairing session...</p>
  <div id="code" class="code" hidden></div>
  <div id="actions"></div>
  <p id="status" class="status" role="status"></p>
</main>
<script>
const session = new URLSearchParams(location.search).get("session");
const subtitle = document.getElementById("subtitle");
const codeEl = document.getElementById("code");
const actions = document.getElementById("actions");
const statusEl = document.getElementById("status");

function b64uToBytes(value) {
  const padded = value.replace(/-/g, "+").replace(/_/g, "/") + "=".repeat((4 - (value.length % 4)) % 4);
  const bin = atob(padded);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function bytesToB64u(buf) {
  const bytes = new Uint8Array(buf);
  let bin = "";
  for (let i = 0; i < bytes.length; i++) bin += String.fromCharCode(bytes[i]);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function setBusy(busy) {
  for (const btn of actions.querySelectorAll("button")) btn.disabled = busy;
}

async function completeVerify(payload) {
  const res = await fetch("/browser/pair/verify", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(payload),
  });
  if (!res.ok) throw new Error("Passkey verification failed.");
  actions.replaceChildren();
  subtitle.textContent = "Connected to Gotham.";
  statusEl.textContent = "You can close this window.";
  setTimeout(() => window.close(), 900);
}

async function createPasskey(opts) {
  setBusy(true);
  statusEl.textContent = "Waiting for passkey...";
  try {
    const platform = await PublicKeyCredential.isUserVerifyingPlatformAuthenticatorAvailable().catch(() => false);
    const cred = await navigator.credentials.create({
      publicKey: {
        rp: { name: opts.rp_name, id: opts.rp_id },
        user: {
          id: b64uToBytes(opts.user_id),
          name: "gotham",
          displayName: "Gotham",
        },
        challenge: b64uToBytes(opts.challenge),
        pubKeyCredParams: [{ type: "public-key", alg: -7 }],
        authenticatorSelection: {
          userVerification: "required",
          residentKey: "preferred",
          ...(platform ? { authenticatorAttachment: "platform" } : {}),
        },
        attestation: "none",
      },
    });
    if (!cred) throw new Error("Passkey creation was cancelled.");
    const resp = cred.response;
    const spki = typeof resp.getPublicKey === "function" ? resp.getPublicKey() : null;
    const alg = typeof resp.getPublicKeyAlgorithm === "function" ? resp.getPublicKeyAlgorithm() : null;
    const authData = typeof resp.getAuthenticatorData === "function" ? resp.getAuthenticatorData() : null;
    if (!spki || !authData || alg === null) {
      throw new Error("This browser does not expose passkey public key metadata.");
    }
    await completeVerify({
      kind: "create",
      session_id: session,
      credential_id: cred.id,
      client_data_json: bytesToB64u(resp.clientDataJSON),
      authenticator_data: bytesToB64u(authData),
      public_key_spki: bytesToB64u(spki),
      algorithm: alg,
    });
  } catch (err) {
    statusEl.textContent = err instanceof Error ? err.message : "Could not verify passkey.";
    setBusy(false);
  }
}

async function getPasskey(opts) {
  setBusy(true);
  statusEl.textContent = "Waiting for passkey...";
  try {
    const cred = await navigator.credentials.get({
      publicKey: {
        rpId: opts.rp_id,
        challenge: b64uToBytes(opts.challenge),
        allowCredentials: opts.credential_ids.map((id) => ({
          type: "public-key",
          id: b64uToBytes(id),
        })),
        userVerification: "required",
      },
    });
    if (!cred) throw new Error("Passkey prompt was cancelled.");
    const resp = cred.response;
    await completeVerify({
      kind: "get",
      session_id: session,
      credential_id: cred.id,
      client_data_json: bytesToB64u(resp.clientDataJSON),
      authenticator_data: bytesToB64u(resp.authenticatorData),
      signature: bytesToB64u(resp.signature),
    });
  } catch (err) {
    statusEl.textContent = err instanceof Error ? err.message : "Could not verify passkey.";
    setBusy(false);
  }
}

async function init() {
  if (!session) {
    subtitle.textContent = "Missing pairing session.";
    return;
  }
  const res = await fetch("/browser/pair/options?session=" + encodeURIComponent(session));
  if (!res.ok) {
    subtitle.textContent = "This pairing session expired. Retry from the extension.";
    return;
  }
  const opts = await res.json();
  codeEl.textContent = opts.code;
  codeEl.hidden = false;
  if (!window.PublicKeyCredential) {
    subtitle.textContent = "Passkeys are unavailable in this browser.";
    return;
  }
  if (opts.credential_ids.length > 0) {
    subtitle.textContent = "Verify with your passkey to connect the extension.";
    const primary = document.createElement("button");
    primary.className = "primary";
    primary.textContent = "Verify with Passkey";
    primary.autofocus = true;
    primary.onclick = () => void getPasskey(opts);
    const secondary = document.createElement("button");
    secondary.textContent = "Register a new passkey on this browser";
    secondary.onclick = () => void createPasskey(opts);
    actions.replaceChildren(primary, secondary);
    primary.focus();
  } else {
    subtitle.textContent = "Create a passkey to connect the extension.";
    const primary = document.createElement("button");
    primary.className = "primary";
    primary.textContent = "Create Passkey & Connect";
    primary.autofocus = true;
    primary.onclick = () => void createPasskey(opts);
    actions.replaceChildren(primary);
    primary.focus();
  }
}

init().catch(() => {
  subtitle.textContent = "Could not load pairing session.";
});
</script>
</html>
"##;

pub fn router(workspace: Workspace, host: String) -> Result<Router> {
    let port = host
        .rsplit_once(':')
        .and_then(|(_, p)| p.parse::<u16>().ok())
        .ok_or_else(|| anyhow!("Invalid browser bridge host: {host}"))?;
    let token = token(&workspace)?;
    let authorization = format!("Bearer {token}");
    let user_hash = digest::digest(
        &digest::SHA256,
        format!("gotham-passkey-user:{token}").as_bytes(),
    );
    let user_id = URL_SAFE_NO_PAD.encode(&user_hash.as_ref()[..16]);
    let localhost_host = format!("{RP_ID}:{port}");
    let localhost_origin = format!("http://{localhost_host}");
    Ok(Router::new()
        .route("/browser", post(receive))
        .route("/browser/status", get(status))
        .route("/browser/pair/start", post(pair_start))
        .route("/browser/pair/complete", post(pair_complete))
        .route("/browser/pair", get(pair_page))
        .route("/browser/pair/options", get(pair_options))
        .route("/browser/pair/verify", post(pair_verify))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(Bridge {
            workspace,
            host,
            localhost_host,
            localhost_origin,
            port,
            token,
            authorization,
            user_id,
            sessions: Arc::new(Mutex::new(HashMap::new())),
        }))
}

pub fn desktop(workspace: Workspace) {
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                crate::health::spawn_mobile_lan_server(workspace.clone());
                crate::connectors::spawn_oauth_callback_server(workspace.clone());
                let listener = tokio::net::TcpListener::bind("127.0.0.1:4782").await?;
                let app = router(workspace.clone(), listener.local_addr()?.to_string())?
                    .merge(crate::health::mobile_router(workspace)?);
                axum::serve(listener, app).await?;
                Ok(())
            })
        };
        if let Err(error) = run() {
            eprintln!("Browser connection unavailable: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair};

    fn test_auth_data(flags: u8, sign_count: u32) -> Vec<u8> {
        let mut out = Vec::with_capacity(37);
        out.extend_from_slice(digest::digest(&digest::SHA256, RP_ID.as_bytes()).as_ref());
        out.push(flags);
        out.extend_from_slice(&sign_count.to_be_bytes());
        out
    }

    fn test_client_data(kind: &str, challenge: &str, origin: &str) -> String {
        let json = serde_json::json!({
            "type": kind,
            "challenge": challenge,
            "origin": origin,
        })
        .to_string();
        URL_SAFE_NO_PAD.encode(json.as_bytes())
    }

    fn sign_assertion(
        keypair: &EcdsaKeyPair,
        rng: &SystemRandom,
        client_data_b64: &str,
        auth_data: &[u8],
    ) -> String {
        let client_raw = URL_SAFE_NO_PAD.decode(client_data_b64).unwrap();
        let client_hash = digest::digest(&digest::SHA256, &client_raw);
        let mut signed = Vec::with_capacity(auth_data.len() + 32);
        signed.extend_from_slice(auth_data);
        signed.extend_from_slice(client_hash.as_ref());
        let sig = keypair.sign(rng, &signed).unwrap();
        URL_SAFE_NO_PAD.encode(sig.as_ref())
    }

    #[test]
    fn captures_are_atomic_and_retryable() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let id = Uuid::new_v4();
        let capture = |minutes| Request::Capture {
            id,
            title: "Review".into(),
            notes: "private".into(),
            minutes,
            decision: true,
            project: "Personal".into(),
        };
        assert!(handle(&mut db, capture(0)).is_err());
        assert_eq!(handle(&mut db, capture(10))?["added"], 1);
        assert_eq!(handle(&mut db, capture(10))?["added"], 0);
        let summary = handle(&mut db, Request::Summary)?;
        assert_eq!(summary["next"]["title"], "Review");
        assert!(!summary.to_string().contains("private"));
        assert_eq!(
            db.query_row("SELECT revision FROM plan", [], |r| r.get::<_, i64>(0))?,
            1
        );
        Ok(())
    }

    #[test]
    fn samples_are_retained_until_cleared_but_summary_only_shows_today() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let sample = |host: &str| Request::Sample { host: host.into() };
        assert!(handle(&mut db, sample("example.org/private")).is_err());
        handle(&mut db, sample("example.org"))?;
        db.execute("INSERT INTO browser_sample VALUES(0,'yesterday.org')", [])?;
        assert_eq!(
            handle(&mut db, Request::Summary)?["sites"],
            json!([{"host":"example.org","samples":1}])
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM browser_sample", [], |r| r
                .get::<_, i64>(0))?,
            2
        );
        assert_eq!(crate::bucket::sync_browser(&mut db)?.ingested, 2);
        handle(&mut db, Request::Clear)?;
        assert_eq!(
            db.query_row("SELECT count(*) FROM browser_sample", [], |r| r
                .get::<_, i64>(0))?,
            0
        );
        assert_eq!(crate::bucket::stats(&db)?["total"], 0);
        assert_eq!(handle(&mut db, Request::Summary)?["sites"], json!([]));
        Ok(())
    }

    #[test]
    fn passkey_create_and_get_accepts_zero_and_incrementing_counters() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
            .map_err(|_| anyhow!("pkcs8"))?;
        let keypair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
                .map_err(|_| anyhow!("keypair"))?;
        let mut spki = Vec::with_capacity(91);
        spki.extend_from_slice(&P256_SPKI_PREFIX);
        spki.extend_from_slice(keypair.public_key().as_ref());

        let origin = "http://localhost:4782";
        let cred_id = "cred-apple-zero";

        verify_passkey(
            &mut db,
            "challenge-1",
            origin,
            VerifyRequest::Create {
                session_id: "s1".into(),
                credential_id: cred_id.into(),
                client_data_json: test_client_data("webauthn.create", "challenge-1", origin),
                authenticator_data: URL_SAFE_NO_PAD.encode(test_auth_data(0x45, 0)),
                public_key_spki: URL_SAFE_NO_PAD.encode(&spki),
                algorithm: -7,
            },
        )?;

        // Apple / macOS passkeys keep sign_count at 0 across assertions.
        for challenge in ["challenge-2", "challenge-3"] {
            let auth = test_auth_data(0x05, 0);
            let client = test_client_data("webauthn.get", challenge, origin);
            let sig = sign_assertion(&keypair, &rng, &client, &auth);
            verify_passkey(
                &mut db,
                challenge,
                origin,
                VerifyRequest::Get {
                    session_id: "s2".into(),
                    credential_id: cred_id.into(),
                    client_data_json: client,
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth),
                    signature: sig,
                },
            )?;
        }

        // Incrementing non-zero sign_count succeeds, and replaying it fails.
        let auth5 = test_auth_data(0x05, 5);
        let client4 = test_client_data("webauthn.get", "challenge-4", origin);
        let sig4 = sign_assertion(&keypair, &rng, &client4, &auth5);
        verify_passkey(
            &mut db,
            "challenge-4",
            origin,
            VerifyRequest::Get {
                session_id: "s4".into(),
                credential_id: cred_id.into(),
                client_data_json: client4,
                authenticator_data: URL_SAFE_NO_PAD.encode(&auth5),
                signature: sig4,
            },
        )?;

        let replay_client = test_client_data("webauthn.get", "challenge-5", origin);
        let replay_sig = sign_assertion(&keypair, &rng, &replay_client, &auth5);
        assert!(
            verify_passkey(
                &mut db,
                "challenge-5",
                origin,
                VerifyRequest::Get {
                    session_id: "s5".into(),
                    credential_id: cred_id.into(),
                    client_data_json: replay_client,
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth5),
                    signature: replay_sig,
                },
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn passkey_rejects_bad_challenge_origin_uv_and_signature() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &rng)
            .map_err(|_| anyhow!("pkcs8"))?;
        let keypair =
            EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
                .map_err(|_| anyhow!("keypair"))?;
        let mut spki = Vec::with_capacity(91);
        spki.extend_from_slice(&P256_SPKI_PREFIX);
        spki.extend_from_slice(keypair.public_key().as_ref());

        let origin = "http://localhost:4782";
        let cred_id = "cred-check";
        verify_passkey(
            &mut db,
            "create-ch",
            origin,
            VerifyRequest::Create {
                session_id: "s1".into(),
                credential_id: cred_id.into(),
                client_data_json: test_client_data("webauthn.create", "create-ch", origin),
                authenticator_data: URL_SAFE_NO_PAD.encode(test_auth_data(0x45, 1)),
                public_key_spki: URL_SAFE_NO_PAD.encode(&spki),
                algorithm: -7,
            },
        )?;

        let auth_uv = test_auth_data(0x05, 2);
        let good_client = test_client_data("webauthn.get", "expected-ch", origin);
        let good_sig = sign_assertion(&keypair, &rng, &good_client, &auth_uv);

        // Wrong challenge
        assert!(
            verify_passkey(
                &mut db,
                "other-ch",
                origin,
                VerifyRequest::Get {
                    session_id: "s2".into(),
                    credential_id: cred_id.into(),
                    client_data_json: good_client.clone(),
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth_uv),
                    signature: good_sig.clone(),
                },
            )
            .is_err()
        );

        // Wrong origin
        let bad_origin_client =
            test_client_data("webauthn.get", "expected-ch", "http://127.0.0.1:4782");
        let bad_origin_sig = sign_assertion(&keypair, &rng, &bad_origin_client, &auth_uv);
        assert!(
            verify_passkey(
                &mut db,
                "expected-ch",
                origin,
                VerifyRequest::Get {
                    session_id: "s3".into(),
                    credential_id: cred_id.into(),
                    client_data_json: bad_origin_client,
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth_uv),
                    signature: bad_origin_sig,
                },
            )
            .is_err()
        );

        // Missing UV flag (UP only = 0x01)
        let auth_no_uv = test_auth_data(0x01, 2);
        let no_uv_sig = sign_assertion(&keypair, &rng, &good_client, &auth_no_uv);
        assert!(
            verify_passkey(
                &mut db,
                "expected-ch",
                origin,
                VerifyRequest::Get {
                    session_id: "s4".into(),
                    credential_id: cred_id.into(),
                    client_data_json: good_client.clone(),
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth_no_uv),
                    signature: no_uv_sig,
                },
            )
            .is_err()
        );

        // Invalid signature
        let mut tampered = URL_SAFE_NO_PAD.decode(&good_sig)?;
        tampered[0] ^= 0xff;
        assert!(
            verify_passkey(
                &mut db,
                "expected-ch",
                origin,
                VerifyRequest::Get {
                    session_id: "s5".into(),
                    credential_id: cred_id.into(),
                    client_data_json: good_client,
                    authenticator_data: URL_SAFE_NO_PAD.encode(&auth_uv),
                    signature: URL_SAFE_NO_PAD.encode(tampered),
                },
            )
            .is_err()
        );

        Ok(())
    }
}
