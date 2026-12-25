use crate::{Workspace, store};
use anyhow::{Context, Result, anyhow, ensure};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use qrcode::{QrCode, render::svg};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::Write,
    net::{IpAddr, UdpSocket},
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::Path,
    sync::atomic::{AtomicU16, Ordering},
};
use uuid::Uuid;

#[cfg(feature = "server")]
use crate::vision::{self, NutritionEstimate, VisionConfig};
#[cfg(feature = "server")]
use axum::{
    Json, Router,
    body::Body,
    extract::{DefaultBodyLimit, Path as AxumPath, Query, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{delete, get, post},
};

const MAX_MEAL_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MAX_MOBILE_BODY_BYTES: usize = 16 * 1024 * 1024;
const DEFAULT_MOBILE_PORT: u16 = 4784;
static ACTIVE_MOBILE_PORT: AtomicU16 = AtomicU16::new(0);

pub fn detect_lan_ipv4() -> String {
    if let Ok(host) = std::env::var("GOTHAM_MOBILE_HOST") {
        let trimmed = host.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
    }
    if let Ok(socket) = UdpSocket::bind("0.0.0.0:0")
        && socket.connect("8.8.8.8:80").is_ok()
        && let Ok(addr) = socket.local_addr()
        && let IpAddr::V4(v4) = addr.ip()
        && !v4.is_loopback()
        && !v4.is_unspecified()
    {
        return v4.to_string();
    }
    "127.0.0.1".into()
}

fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{:02X}", byte));
        }
    }
    out
}

pub fn build_pair_uri(base_url: &str, token: &str) -> String {
    format!(
        "gotham://pair?url={}&key={}",
        percent_encode(base_url.trim_end_matches('/')),
        percent_encode(token.trim())
    )
}

pub fn render_qr_svg(payload: &str) -> Result<String> {
    let code = QrCode::new(payload.as_bytes()).context("QR payload too large")?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(200, 200)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

pub fn ensure_schema(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS sleep_session (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            external_id TEXT UNIQUE NOT NULL,
            started_at TEXT NOT NULL,
            ended_at TEXT NOT NULL,
            duration_minutes INTEGER NOT NULL CHECK(duration_minutes BETWEEN 0 AND 2880),
            mode TEXT NOT NULL CHECK(mode IN ('passive','audio_breathing','manual')),
            breathing_enabled INTEGER NOT NULL DEFAULT 0,
            avg_breathing_bpm REAL,
            min_breathing_bpm REAL,
            max_breathing_bpm REAL,
            breathing_regularity REAL,
            disturbance_count INTEGER NOT NULL DEFAULT 0,
            pause_event_count INTEGER NOT NULL DEFAULT 0,
            ambient_db_avg REAL,
            confidence REAL NOT NULL DEFAULT 0.5,
            notes TEXT NOT NULL DEFAULT '',
            samples_json TEXT NOT NULL DEFAULT '[]',
            created_at TEXT NOT NULL DEFAULT (datetime('now','localtime'))
        ) STRICT;
        CREATE INDEX IF NOT EXISTS sleep_session_ended ON sleep_session(ended_at DESC);

        CREATE TABLE IF NOT EXISTS meal_entry (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            external_id TEXT UNIQUE NOT NULL,
            eaten_at TEXT NOT NULL,
            photo_file TEXT NOT NULL,
            mime_type TEXT NOT NULL DEFAULT 'image/jpeg',
            note TEXT NOT NULL DEFAULT '',
            status TEXT NOT NULL CHECK(status IN ('pending','analyzed','failed')),
            provider TEXT,
            summary TEXT NOT NULL DEFAULT '',
            items_json TEXT NOT NULL DEFAULT '[]',
            calories_kcal INTEGER,
            protein_g REAL,
            carbs_g REAL,
            fat_g REAL,
            fiber_g REAL,
            confidence TEXT,
            error TEXT,
            created_at TEXT NOT NULL DEFAULT (datetime('now','localtime')),
            analyzed_at TEXT
        ) STRICT;
        CREATE INDEX IF NOT EXISTS meal_entry_eaten ON meal_entry(eaten_at DESC);",
    )?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct SleepSample {
    pub t: String,
    pub bpm: Option<f64>,
    pub db: Option<f64>,
    pub stillness: Option<f64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SleepUpsert {
    pub external_id: String,
    pub started_at: String,
    pub ended_at: String,
    pub duration_minutes: i64,
    pub mode: String,
    #[serde(default)]
    pub breathing_enabled: bool,
    pub avg_breathing_bpm: Option<f64>,
    pub min_breathing_bpm: Option<f64>,
    pub max_breathing_bpm: Option<f64>,
    pub breathing_regularity: Option<f64>,
    #[serde(default)]
    pub disturbance_count: i64,
    #[serde(default)]
    pub pause_event_count: i64,
    pub ambient_db_avg: Option<f64>,
    #[serde(default = "default_sleep_confidence")]
    pub confidence: f64,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub samples: Vec<SleepSample>,
}

fn default_sleep_confidence() -> f64 {
    0.5
}

#[derive(Debug, Clone, Deserialize)]
pub struct MealUpload {
    pub external_id: String,
    pub eaten_at: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub mime_type: String,
    pub image_base64: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum LocalHealthCommand {
    Read,
    ReanalyzeMeal { id: i64 },
    DeleteMeal { id: i64 },
    DeleteSleep { id: i64 },
}

pub fn sniff_image_format(bytes: &[u8]) -> Result<(&'static str, &'static str)> {
    ensure!(
        !bytes.is_empty() && bytes.len() <= MAX_MEAL_IMAGE_BYTES,
        "Image must be between 1 byte and 10 MB"
    );
    if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok(("image/jpeg", "jpg"))
    } else if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        Ok(("image/png", "png"))
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Ok(("image/webp", "webp"))
    } else {
        Err(anyhow!(
            "Unsupported image format (expected JPEG, PNG, or WebP)"
        ))
    }
}

fn ensure_private_dir(dir: &Path) -> Result<()> {
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    Ok(())
}

fn write_private_file_atomic(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        ensure_private_dir(parent)?;
    }
    let tmp = path.with_extension(format!("tmp.{}", Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?;
    file.write_all(data)?;
    file.sync_all()?;
    fs::rename(&tmp, path)?;
    Ok(())
}

pub fn mobile_token(workspace: &Workspace) -> Result<String> {
    let path = workspace.data_dir().join("mobile.key");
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

pub fn upsert_sleep_session(db: &mut Connection, input: SleepUpsert) -> Result<Value> {
    ensure_schema(db)?;
    let ext_id = input.external_id.trim();
    ensure!(
        !ext_id.is_empty() && ext_id.len() <= 128,
        "Invalid external_id"
    );
    ensure!(
        !input.started_at.trim().is_empty() && !input.ended_at.trim().is_empty(),
        "Missing sleep timestamps"
    );
    ensure!(
        (0..=2880).contains(&input.duration_minutes),
        "Invalid sleep duration"
    );
    ensure!(
        matches!(
            input.mode.as_str(),
            "passive" | "audio_breathing" | "manual"
        ),
        "Invalid sleep mode"
    );
    ensure!(input.notes.len() <= 4000, "Notes too long");
    let samples_json = serde_json::to_string(&input.samples)?;
    ensure!(samples_json.len() <= 100_000, "Too many sleep samples");

    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute(
        "INSERT INTO sleep_session (
            external_id, started_at, ended_at, duration_minutes, mode, breathing_enabled,
            avg_breathing_bpm, min_breathing_bpm, max_breathing_bpm, breathing_regularity,
            disturbance_count, pause_event_count, ambient_db_avg, confidence, notes, samples_json
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)
         ON CONFLICT(external_id) DO UPDATE SET
            started_at=excluded.started_at,
            ended_at=excluded.ended_at,
            duration_minutes=excluded.duration_minutes,
            mode=excluded.mode,
            breathing_enabled=excluded.breathing_enabled,
            avg_breathing_bpm=excluded.avg_breathing_bpm,
            min_breathing_bpm=excluded.min_breathing_bpm,
            max_breathing_bpm=excluded.max_breathing_bpm,
            breathing_regularity=excluded.breathing_regularity,
            disturbance_count=excluded.disturbance_count,
            pause_event_count=excluded.pause_event_count,
            ambient_db_avg=excluded.ambient_db_avg,
            confidence=excluded.confidence,
            notes=excluded.notes,
            samples_json=excluded.samples_json",
        params![
            ext_id,
            input.started_at.trim(),
            input.ended_at.trim(),
            input.duration_minutes,
            input.mode,
            input.breathing_enabled,
            input.avg_breathing_bpm,
            input.min_breathing_bpm,
            input.max_breathing_bpm,
            input.breathing_regularity,
            input.disturbance_count.max(0),
            input.pause_event_count.max(0),
            input.ambient_db_avg,
            input.confidence.clamp(0.0, 1.0),
            input.notes.trim(),
            samples_json,
        ],
    )?;
    let row = store::rows(
        &tx,
        "SELECT * FROM sleep_session WHERE external_id=?",
        [ext_id],
    )?
    .into_iter()
    .next()
    .ok_or_else(|| anyhow!("Missing saved sleep session"))?;
    tx.commit()?;
    Ok(row)
}

pub fn create_meal_entry(
    db: &mut Connection,
    meals_dir: &Path,
    input: MealUpload,
    vision_configured: bool,
) -> Result<(Value, bool)> {
    ensure_schema(db)?;
    let ext_id = input.external_id.trim();
    ensure!(
        !ext_id.is_empty() && ext_id.len() <= 128,
        "Invalid external_id"
    );
    ensure!(!input.eaten_at.trim().is_empty(), "Missing eaten_at");
    ensure!(input.note.len() <= 2000, "Note too long");

    if let Some(existing) =
        store::rows(db, "SELECT * FROM meal_entry WHERE external_id=?", [ext_id])?
            .into_iter()
            .next()
    {
        return Ok((existing, false));
    }

    let b64 = input
        .image_base64
        .trim()
        .strip_prefix("data:")
        .and_then(|rest| rest.split_once(";base64,").map(|(_, data)| data))
        .unwrap_or_else(|| input.image_base64.trim());
    let image_bytes = STANDARD.decode(b64).context("Invalid base64 meal image")?;
    let (detected_mime, ext) = sniff_image_format(&image_bytes)?;
    let _requested_mime = input.mime_type.trim();
    let filename = format!("{}.{ext}", Uuid::new_v4());
    let file_path = meals_dir.join(&filename);
    write_private_file_atomic(&file_path, &image_bytes)?;

    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let inserted = tx.execute(
        "INSERT INTO meal_entry (external_id, eaten_at, photo_file, mime_type, note, status)
         VALUES (?1, ?2, ?3, ?4, ?5, 'pending')
         ON CONFLICT(external_id) DO NOTHING",
        params![
            ext_id,
            input.eaten_at.trim(),
            filename,
            detected_mime,
            input.note.trim(),
        ],
    )?;
    if inserted == 0 {
        let _ = fs::remove_file(&file_path);
    }
    let row = store::rows(
        &tx,
        "SELECT * FROM meal_entry WHERE external_id=?",
        [ext_id],
    )?
    .into_iter()
    .next()
    .ok_or_else(|| anyhow!("Missing saved meal entry"))?;
    tx.commit()?;
    Ok((row, inserted == 1 && vision_configured))
}

#[cfg(feature = "server")]
pub fn apply_nutrition_estimate(
    db: &mut Connection,
    meal_id: i64,
    provider: &str,
    estimate: &NutritionEstimate,
) -> Result<Value> {
    ensure_schema(db)?;
    let items_json = serde_json::to_string(&estimate.items)?;
    let calories = estimate.calories_kcal.round().max(0.0) as i64;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let updated = tx.execute(
        "UPDATE meal_entry SET
            status='analyzed',
            provider=?2,
            summary=?3,
            items_json=?4,
            calories_kcal=?5,
            protein_g=?6,
            carbs_g=?7,
            fat_g=?8,
            fiber_g=?9,
            confidence=?10,
            error=NULL,
            analyzed_at=datetime('now','localtime')
         WHERE id=?1",
        params![
            meal_id,
            provider,
            estimate.summary,
            items_json,
            calories,
            round1(estimate.protein_g),
            round1(estimate.carbs_g),
            round1(estimate.fat_g),
            round1(estimate.fiber_g),
            estimate.confidence,
        ],
    )?;
    ensure!(updated == 1, "Unknown meal");
    let row = store::rows(&tx, "SELECT * FROM meal_entry WHERE id=?", [meal_id])?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Unknown meal"))?;
    tx.commit()?;
    Ok(row)
}

#[cfg(feature = "server")]
fn round1(value: f64) -> f64 {
    (value.max(0.0) * 10.0).round() / 10.0
}

pub fn mark_meal_failed(
    db: &mut Connection,
    meal_id: i64,
    provider: &str,
    error: &str,
) -> Result<()> {
    ensure_schema(db)?;
    db.execute(
        "UPDATE meal_entry SET status='failed', provider=?2, error=?3 WHERE id=?1",
        params![meal_id, provider, error],
    )?;
    Ok(())
}

pub fn reset_meal_pending(db: &mut Connection, meal_id: i64) -> Result<Value> {
    ensure_schema(db)?;
    let updated = db.execute(
        "UPDATE meal_entry SET status='pending', error=NULL WHERE id=?",
        [meal_id],
    )?;
    ensure!(updated == 1, "Unknown meal");
    store::rows(db, "SELECT * FROM meal_entry WHERE id=?", [meal_id])?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("Unknown meal"))
}

pub fn delete_sleep_row(db: &mut Connection, id: i64) -> Result<bool> {
    ensure_schema(db)?;
    Ok(db.execute("DELETE FROM sleep_session WHERE id=?", [id])? == 1)
}

pub fn delete_meal_row(db: &mut Connection, meals_dir: &Path, id: i64) -> Result<bool> {
    ensure_schema(db)?;
    let photo_file: Option<String> = db
        .query_row("SELECT photo_file FROM meal_entry WHERE id=?", [id], |r| {
            r.get(0)
        })
        .optional()?;
    let deleted = db.execute("DELETE FROM meal_entry WHERE id=?", [id])? == 1;
    if deleted && let Some(file) = photo_file {
        let candidate = meals_dir.join(file);
        if candidate.parent() == Some(meals_dir) {
            let _ = fs::remove_file(candidate);
        }
    }
    Ok(deleted)
}

fn parse_clock_minutes(timestamp: &str) -> Option<i64> {
    let trimmed = timestamp.trim();
    let time_part = trimmed
        .split_once('T')
        .or_else(|| trimmed.split_once(' '))
        .map(|(_, t)| t)?;
    let mut parts = time_part.split(':');
    let h: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.get(0..2)?.parse().ok()?;
    if (0..24).contains(&h) && (0..60).contains(&m) {
        Some(h * 60 + m)
    } else {
        None
    }
}

fn format_clock_minutes(minutes: i64) -> String {
    let norm = minutes.rem_euclid(1440);
    format!("{:02}:{:02}", norm / 60, norm % 60)
}

fn circular_mean_minutes(values: &[i64]) -> Option<String> {
    if values.is_empty() {
        return None;
    }
    let mut sum_sin = 0.0_f64;
    let mut sum_cos = 0.0_f64;
    for &m in values {
        let angle = (m as f64 / 1440.0) * std::f64::consts::TAU;
        sum_sin += angle.sin();
        sum_cos += angle.cos();
    }
    if sum_sin.abs() < 1e-9 && sum_cos.abs() < 1e-9 {
        return Some(format_clock_minutes(values[0]));
    }
    let mut angle = sum_sin.atan2(sum_cos);
    if angle < 0.0 {
        angle += std::f64::consts::TAU;
    }
    let mins = ((angle / std::f64::consts::TAU) * 1440.0).round() as i64;
    Some(format_clock_minutes(mins))
}

pub fn compute_sleep_schedule(sessions: &[Value]) -> Value {
    let mut bedtimes = Vec::new();
    let mut wakes = Vec::new();
    let mut durations = Vec::new();
    let mut bpms = Vec::new();

    for s in sessions {
        let dur = s["duration_minutes"].as_i64().unwrap_or(0);
        if dur < 60 {
            continue;
        }
        if let Some(start) = s["started_at"].as_str().and_then(parse_clock_minutes) {
            bedtimes.push(start);
        }
        if let Some(end) = s["ended_at"].as_str().and_then(parse_clock_minutes) {
            wakes.push(end);
        }
        durations.push(dur);
        if let Some(bpm) = s["avg_breathing_bpm"].as_f64() {
            bpms.push(bpm);
        }
    }

    let avg_duration = if durations.is_empty() {
        Value::Null
    } else {
        json!(durations.iter().sum::<i64>() / durations.len() as i64)
    };
    let avg_bpm = if bpms.is_empty() {
        Value::Null
    } else {
        let mean = bpms.iter().sum::<f64>() / bpms.len() as f64;
        json!((mean * 10.0).round() / 10.0)
    };

    json!({
        "sample_count": durations.len(),
        "typical_bedtime": circular_mean_minutes(&bedtimes),
        "typical_wake_time": circular_mean_minutes(&wakes),
        "avg_duration_minutes": avg_duration,
        "avg_breathing_bpm": avg_bpm,
    })
}

pub fn build_health_summary(db: &mut Connection, vision_provider: Option<&str>) -> Result<Value> {
    ensure_schema(db)?;
    let day: String = db.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
    let sleep_sessions = store::rows(
        db,
        "SELECT id, external_id, started_at, ended_at, duration_minutes, mode, breathing_enabled,
                avg_breathing_bpm, min_breathing_bpm, max_breathing_bpm, breathing_regularity,
                disturbance_count, pause_event_count, ambient_db_avg, confidence, notes, created_at
         FROM sleep_session
         ORDER BY ended_at DESC, id DESC
         LIMIT 30",
        [],
    )?;
    let recent_for_schedule = store::rows(
        db,
        "SELECT started_at, ended_at, duration_minutes, avg_breathing_bpm
         FROM sleep_session
         WHERE date(substr(ended_at,1,10)) >= date('now','localtime','-14 days')
         ORDER BY ended_at DESC
         LIMIT 30",
        [],
    )?;
    let sleep_schedule = compute_sleep_schedule(&recent_for_schedule);

    let raw_meals = store::rows(
        db,
        "SELECT id, external_id, eaten_at, mime_type, note, status, provider, summary, items_json,
                calories_kcal, protein_g, carbs_g, fat_g, fiber_g, confidence, error, created_at, analyzed_at
         FROM meal_entry
         ORDER BY eaten_at DESC, id DESC
         LIMIT 50",
        [],
    )?;
    let meals: Vec<Value> = raw_meals
        .into_iter()
        .map(|mut m| {
            let items: Value = m["items_json"]
                .as_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_else(|| json!([]));
            if let Some(obj) = m.as_object_mut() {
                obj.remove("items_json");
                obj.insert("items".into(), items);
            }
            m
        })
        .collect();

    let today_totals = db.query_row(
        "SELECT
            count(*),
            coalesce(sum(calories_kcal), 0),
            coalesce(sum(protein_g), 0.0),
            coalesce(sum(carbs_g), 0.0),
            coalesce(sum(fat_g), 0.0),
            coalesce(sum(fiber_g), 0.0)
         FROM meal_entry
         WHERE substr(eaten_at, 1, 10) = ?",
        [&day],
        |r| {
            Ok(json!({
                "day": day,
                "meal_count": r.get::<_, i64>(0)?,
                "calories_kcal": r.get::<_, i64>(1)?,
                "protein_g": (r.get::<_, f64>(2)? * 10.0).round() / 10.0,
                "carbs_g": (r.get::<_, f64>(3)? * 10.0).round() / 10.0,
                "fat_g": (r.get::<_, f64>(4)? * 10.0).round() / 10.0,
                "fiber_g": (r.get::<_, f64>(5)? * 10.0).round() / 10.0,
            }))
        },
    )?;

    Ok(json!({
        "day": day,
        "sleep_schedule": sleep_schedule,
        "sleep_sessions": sleep_sessions,
        "meals": meals,
        "today_nutrition": today_totals,
        "vision_provider": vision_provider,
    }))
}

pub fn build_mobile_calendar(db: &mut Connection, start: i64, end: i64) -> Result<Value> {
    ensure!(end > start && end - start <= 32 * 86400, "Invalid range");
    ensure_schema(db)?;
    let cal = crate::calendar::handle(db, crate::calendar::Request::Read { start, end })?;

    let hist_start = start - 14 * 86400;
    let history_entries = store::rows(
        db,
        "SELECT id, start_ts, end_ts, category, title, project, notes, source, external_id
         FROM calendar_entry
         WHERE end_ts > ?1 AND start_ts < ?2
         ORDER BY start_ts, id
         LIMIT 500",
        params![hist_start, end],
    )?;

    let hist_min_start = hist_start.div_euclid(60);
    let hist_min_end = (end + 59).div_euclid(60);
    let mut stmt = db.prepare(
        "SELECT DISTINCT minute FROM browser_sample
         WHERE minute >= ?1 AND minute < ?2
         ORDER BY minute
         LIMIT 20000",
    )?;
    let history_browser_minutes: Vec<i64> = stmt
        .query_map(params![hist_min_start, hist_min_end], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;

    let sleep_sessions = store::rows(
        db,
        "SELECT id, external_id, started_at, ended_at, duration_minutes, mode, breathing_enabled,
                avg_breathing_bpm, min_breathing_bpm, max_breathing_bpm, breathing_regularity,
                disturbance_count, pause_event_count, ambient_db_avg, confidence, notes, created_at
         FROM sleep_session
         ORDER BY ended_at DESC, id DESC
         LIMIT 60",
        [],
    )?;
    let recent_for_schedule = store::rows(
        db,
        "SELECT started_at, ended_at, duration_minutes, avg_breathing_bpm
         FROM sleep_session
         WHERE date(substr(ended_at,1,10)) >= date('now','localtime','-14 days')
         ORDER BY ended_at DESC
         LIMIT 30",
        [],
    )?;
    let sleep_schedule = compute_sleep_schedule(&recent_for_schedule);

    let raw_meals = store::rows(
        db,
        "SELECT id, external_id, eaten_at, mime_type, note, status, provider, summary, items_json,
                calories_kcal, protein_g, carbs_g, fat_g, fiber_g, confidence, error, created_at, analyzed_at
         FROM meal_entry
         ORDER BY eaten_at DESC, id DESC
         LIMIT 120",
        [],
    )?;
    let meals: Vec<Value> = raw_meals
        .into_iter()
        .map(|mut m| {
            let items: Value = m["items_json"]
                .as_str()
                .and_then(|s| serde_json::from_str(s).ok())
                .unwrap_or_else(|| json!([]));
            if let Some(obj) = m.as_object_mut() {
                obj.remove("items_json");
                obj.insert("items".into(), items);
            }
            m
        })
        .collect();

    Ok(json!({
        "entries": cal["entries"],
        "browser_samples": cal["browser_samples"],
        "active_focus": cal["active_focus"],
        "history_entries": history_entries,
        "history_browser_minutes": history_browser_minutes,
        "sleep_schedule": sleep_schedule,
        "sleep_sessions": sleep_sessions,
        "meals": meals,
    }))
}

#[cfg(feature = "server")]
pub fn current_vision_provider_name() -> Option<&'static str> {
    VisionConfig::from_env().map(|c| c.provider.as_str())
}

#[cfg(not(feature = "server"))]
pub fn current_vision_provider_name() -> Option<&'static str> {
    None
}

impl Workspace {
    pub fn health_records(&self) -> Result<Value> {
        build_health_summary(&mut store::open(&self.db)?, current_vision_provider_name())
    }

    pub fn health_summary(&self) -> Result<Value> {
        let mut summary = self.health_records()?;
        let key_path = self.data_dir().join("mobile.key");
        let key = mobile_token(self).ok();
        let active_port = ACTIVE_MOBILE_PORT.load(Ordering::Relaxed);
        let port = if active_port != 0 {
            active_port
        } else {
            std::env::var("GOTHAM_MOBILE_PORT")
                .ok()
                .and_then(|v| v.parse::<u16>().ok())
                .filter(|&p| p != 0)
                .unwrap_or(DEFAULT_MOBILE_PORT)
        };
        let lan_url = format!("http://{}:{}", detect_lan_ipv4(), port);
        if let Some(obj) = summary.as_object_mut() {
            obj.insert(
                "mobile_key_path".into(),
                json!(key_path.display().to_string()),
            );
            obj.insert("mobile_lan_url".into(), json!(lan_url));
            if let Some(token) = key {
                let pair_uri = build_pair_uri(&lan_url, &token);
                if let Ok(qr_svg) = render_qr_svg(&pair_uri) {
                    obj.insert("mobile_pair_qr_svg".into(), json!(qr_svg));
                }
                obj.insert("mobile_pair_uri".into(), json!(pair_uri));
                obj.insert("mobile_key".into(), json!(token));
            }
        }
        Ok(summary)
    }

    pub fn meal_photo_bytes(&self, id: i64) -> Result<(Vec<u8>, String)> {
        let db = store::open(&self.db)?;
        ensure_schema(&db)?;
        let (photo_file, mime_type): (String, String) = db
            .query_row(
                "SELECT photo_file, mime_type FROM meal_entry WHERE id=?",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .context("Meal not found")?;
        let meals_dir = self.meals_dir();
        let path = meals_dir.join(&photo_file);
        ensure!(
            path.parent() == Some(meals_dir.as_path()),
            "Invalid photo path"
        );
        let bytes = fs::read(path).context("Meal photo unavailable")?;
        Ok((bytes, mime_type))
    }

    pub fn meal_photo_data_url(&self, id: i64) -> Result<Value> {
        let (bytes, mime_type) = self.meal_photo_bytes(id)?;
        let data_url = format!("data:{mime_type};base64,{}", STANDARD.encode(bytes));
        Ok(json!({ "mime_type": mime_type, "data_url": data_url }))
    }

    pub fn delete_meal(&self, id: i64) -> Result<bool> {
        let mut db = store::open(&self.db)?;
        delete_meal_row(&mut db, &self.meals_dir(), id)
    }

    pub fn delete_sleep(&self, id: i64) -> Result<bool> {
        let mut db = store::open(&self.db)?;
        delete_sleep_row(&mut db, id)
    }

    pub fn reset_meal_for_analysis(&self, id: i64) -> Result<Value> {
        let mut db = store::open(&self.db)?;
        reset_meal_pending(&mut db, id)
    }
}

#[cfg(feature = "server")]
pub fn spawn_meal_analysis(workspace: Workspace, meal_id: i64) {
    let Some(config) = VisionConfig::from_env() else {
        return;
    };
    tokio::spawn(async move {
        let workspace_for_read = workspace.clone();
        let loaded =
            tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, String, String, String)> {
                let db = store::open(&workspace_for_read.db)?;
                ensure_schema(&db)?;
                let (photo_file, mime_type, note, eaten_at): (String, String, String, String) = db
                    .query_row(
                        "SELECT photo_file, mime_type, note, eaten_at FROM meal_entry WHERE id=?",
                        [meal_id],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )?;
                let path = workspace_for_read.meals_dir().join(photo_file);
                let bytes = fs::read(path)?;
                Ok((bytes, mime_type, note, eaten_at))
            })
            .await;

        let Ok(Ok((bytes, mime_type, note, eaten_at))) = loaded else {
            return;
        };

        let provider_label = format!("{}:{}", config.provider.as_str(), config.model);
        let result = vision::analyze_meal(&config, &bytes, &mime_type, &note, &eaten_at).await;
        let _ = tokio::task::spawn_blocking(move || -> Result<()> {
            let mut db = store::open(&workspace.db)?;
            match result {
                Ok(est) => {
                    apply_nutrition_estimate(&mut db, meal_id, &provider_label, &est)?;
                }
                Err(err) => {
                    mark_meal_failed(&mut db, meal_id, &provider_label, &err.to_string())?;
                }
            }
            Ok(())
        })
        .await;
    });
}

#[cfg(feature = "server")]
pub fn handle_local_health(workspace: &Workspace, cmd: LocalHealthCommand) -> Result<Value> {
    match cmd {
        LocalHealthCommand::Read => workspace.health_summary(),
        LocalHealthCommand::DeleteMeal { id } => {
            workspace.delete_meal(id)?;
            workspace.health_summary()
        }
        LocalHealthCommand::DeleteSleep { id } => {
            workspace.delete_sleep(id)?;
            workspace.health_summary()
        }
        LocalHealthCommand::ReanalyzeMeal { id } => {
            workspace.reset_meal_for_analysis(id)?;
            spawn_meal_analysis(workspace.clone(), id);
            workspace.health_summary()
        }
    }
}

#[cfg(feature = "server")]
#[derive(Clone)]
struct MobileState {
    workspace: Workspace,
    authorization: String,
}

#[cfg(feature = "server")]
async fn mobile_auth(State(state): State<MobileState>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    if headers.get(header::ORIGIN).is_some()
        || headers
            .get(header::AUTHORIZATION)
            .is_none_or(|v| v != &state.authorization)
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    res
}

#[cfg(feature = "server")]
async fn mobile_ping() -> Json<Value> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Json(json!({
        "ok": true,
        "server_unix": now,
        "vision_provider": current_vision_provider_name(),
    }))
}

#[cfg(feature = "server")]
#[derive(Deserialize)]
struct MobileCalendarQuery {
    start: i64,
    end: i64,
}

#[cfg(feature = "server")]
async fn mobile_calendar(
    State(state): State<MobileState>,
    Query(query): Query<MobileCalendarQuery>,
) -> Result<Json<Value>, (StatusCode, String)> {
    tokio::task::spawn_blocking(move || {
        let mut db = store::open(&state.workspace.db)
            .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
        build_mobile_calendar(&mut db, query.start, query.end)
            .map(Json)
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
}

#[cfg(feature = "server")]
async fn mobile_summary(State(state): State<MobileState>) -> Result<Json<Value>, StatusCode> {
    tokio::task::spawn_blocking(move || {
        let mut db =
            store::open(&state.workspace.db).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        build_health_summary(&mut db, current_vision_provider_name())
            .map(Json)
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

#[cfg(feature = "server")]
async fn mobile_sleep_upsert(
    State(state): State<MobileState>,
    Json(payload): Json<SleepUpsert>,
) -> Result<Json<Value>, (StatusCode, String)> {
    tokio::task::spawn_blocking(move || {
        let mut db = store::open(&state.workspace.db)
            .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
        upsert_sleep_session(&mut db, payload)
            .map(|session| Json(json!({ "session": session })))
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
}

#[cfg(feature = "server")]
async fn mobile_sleep_delete(
    State(state): State<MobileState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, StatusCode> {
    tokio::task::spawn_blocking(move || {
        state
            .workspace
            .delete_sleep(id)
            .map(|deleted| Json(json!({ "deleted": deleted })))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

#[cfg(feature = "server")]
async fn mobile_meal_upload(
    State(state): State<MobileState>,
    Json(payload): Json<MealUpload>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let workspace = state.workspace.clone();
    let vision_configured = VisionConfig::from_env().is_some();
    let (meal, should_analyze) = tokio::task::spawn_blocking(move || {
        let mut db = store::open(&workspace.db)
            .map_err(|e| (StatusCode::SERVICE_UNAVAILABLE, e.to_string()))?;
        create_meal_entry(&mut db, &workspace.meals_dir(), payload, vision_configured)
            .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;

    if should_analyze && let Some(meal_id) = meal["id"].as_i64() {
        spawn_meal_analysis(state.workspace.clone(), meal_id);
    }

    Ok(Json(json!({
        "meal": meal,
        "vision_configured": vision_configured,
    })))
}

#[cfg(feature = "server")]
async fn mobile_meal_reanalyze(
    State(state): State<MobileState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, StatusCode> {
    let workspace = state.workspace.clone();
    let meal = tokio::task::spawn_blocking(move || {
        workspace
            .reset_meal_for_analysis(id)
            .map_err(|_| StatusCode::NOT_FOUND)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    let vision_configured = VisionConfig::from_env().is_some();
    if vision_configured {
        spawn_meal_analysis(state.workspace.clone(), id);
    }
    Ok(Json(json!({
        "meal": meal,
        "vision_configured": vision_configured,
    })))
}

#[cfg(feature = "server")]
async fn mobile_meal_delete(
    State(state): State<MobileState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Json<Value>, StatusCode> {
    tokio::task::spawn_blocking(move || {
        state
            .workspace
            .delete_meal(id)
            .map(|deleted| Json(json!({ "deleted": deleted })))
            .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

#[cfg(feature = "server")]
async fn mobile_meal_photo(
    State(state): State<MobileState>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Response, StatusCode> {
    let (bytes, mime_type) = tokio::task::spawn_blocking(move || {
        state
            .workspace
            .meal_photo_bytes(id)
            .map_err(|_| StatusCode::NOT_FOUND)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    let mut headers = HeaderMap::new();
    if let Ok(val) = mime_type.parse() {
        headers.insert(header::CONTENT_TYPE, val);
    }
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok((headers, Body::from(bytes)).into_response())
}

#[cfg(feature = "server")]
pub fn mobile_router(workspace: Workspace) -> Result<Router> {
    let authorization = format!("Bearer {}", mobile_token(&workspace)?);
    let state = MobileState {
        workspace,
        authorization,
    };
    let routes = Router::new()
        .route("/mobile/ping", get(mobile_ping))
        .route("/mobile/summary", get(mobile_summary))
        .route("/mobile/calendar", get(mobile_calendar))
        .route("/mobile/sleep", post(mobile_sleep_upsert))
        .route("/mobile/sleep/{id}", delete(mobile_sleep_delete))
        .route("/mobile/meals", post(mobile_meal_upload))
        .route("/mobile/meals/{id}/reanalyze", post(mobile_meal_reanalyze))
        .route("/mobile/meals/{id}", delete(mobile_meal_delete))
        .route("/mobile/meals/{id}/photo", get(mobile_meal_photo))
        .layer(DefaultBodyLimit::max(MAX_MOBILE_BODY_BYTES))
        .layer(middleware::from_fn_with_state(state.clone(), mobile_auth))
        .with_state(state);
    Ok(routes)
}

#[cfg(feature = "server")]
pub fn spawn_mobile_lan_server(workspace: Workspace) {
    let explicit_port = std::env::var("GOTHAM_MOBILE_PORT")
        .ok()
        .and_then(|v| v.parse::<u16>().ok());
    if explicit_port == Some(0) {
        return;
    }
    let requested = explicit_port.unwrap_or(DEFAULT_MOBILE_PORT);
    tokio::spawn(async move {
        let listener = match tokio::net::TcpListener::bind(("0.0.0.0", requested)).await {
            Ok(l) => l,
            Err(err) => {
                if explicit_port.is_some() {
                    eprintln!("Gotham mobile LAN listener failed on port {requested}: {err}");
                    return;
                }
                match tokio::net::TcpListener::bind(("0.0.0.0", 0)).await {
                    Ok(l) => l,
                    Err(fallback_err) => {
                        eprintln!("Gotham mobile LAN listener unavailable: {fallback_err}");
                        return;
                    }
                }
            }
        };
        let bound_port = listener.local_addr().map(|a| a.port()).unwrap_or(requested);
        ACTIVE_MOBILE_PORT.store(bound_port, Ordering::Relaxed);
        eprintln!(
            "Gotham mobile endpoint listening at http://{}:{}",
            detect_lan_ipv4(),
            bound_port
        );
        match mobile_router(workspace) {
            Ok(app) => {
                if let Err(err) = axum::serve(listener, app).await {
                    eprintln!("Gotham mobile LAN server stopped: {err}");
                }
            }
            Err(err) => {
                eprintln!("Gotham mobile LAN router error: {err}");
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_upsert_is_idempotent_and_schedule_wraps_midnight() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let s1 = SleepUpsert {
            external_id: "sleep-1".into(),
            started_at: "2026-12-12T23:30:00+01:00".into(),
            ended_at: "2026-12-13T07:30:00+01:00".into(),
            duration_minutes: 480,
            mode: "passive".into(),
            breathing_enabled: false,
            avg_breathing_bpm: None,
            min_breathing_bpm: None,
            max_breathing_bpm: None,
            breathing_regularity: None,
            disturbance_count: 0,
            pause_event_count: 0,
            ambient_db_avg: None,
            confidence: 0.7,
            notes: "".into(),
            samples: vec![],
        };
        let s2 = SleepUpsert {
            external_id: "sleep-2".into(),
            started_at: "2026-12-14T00:30:00+01:00".into(),
            ended_at: "2026-12-14T08:30:00+01:00".into(),
            duration_minutes: 480,
            mode: "audio_breathing".into(),
            breathing_enabled: true,
            avg_breathing_bpm: Some(14.5),
            min_breathing_bpm: Some(12.0),
            max_breathing_bpm: Some(17.0),
            breathing_regularity: Some(0.92),
            disturbance_count: 1,
            pause_event_count: 0,
            ambient_db_avg: Some(-52.3),
            confidence: 0.9,
            notes: "Quiet".into(),
            samples: vec![SleepSample {
                t: "2026-12-14T01:00:00+01:00".into(),
                bpm: Some(14.5),
                db: Some(-52.0),
                stillness: Some(0.95),
            }],
        };

        let first = upsert_sleep_session(&mut db, s1.clone())?;
        let updated = upsert_sleep_session(
            &mut db,
            SleepUpsert {
                notes: "Updated".into(),
                ..s1
            },
        )?;
        assert_eq!(first["id"], updated["id"]);
        assert_eq!(updated["notes"], "Updated");
        upsert_sleep_session(&mut db, s2)?;

        let count: i64 = db.query_row("SELECT count(*) FROM sleep_session", [], |r| r.get(0))?;
        assert_eq!(count, 2);

        let rows = store::rows(
            &db,
            "SELECT started_at, ended_at, duration_minutes, avg_breathing_bpm FROM sleep_session",
            [],
        )?;
        let sched = compute_sleep_schedule(&rows);
        assert_eq!(sched["typical_bedtime"], "00:00");
        assert_eq!(sched["typical_wake_time"], "08:00");
        assert_eq!(sched["avg_duration_minutes"], 480);
        assert_eq!(sched["avg_breathing_bpm"], 14.5);
        Ok(())
    }

    #[test]
    fn meal_entry_validates_image_and_deletes_photo() -> Result<()> {
        let tmp = std::env::temp_dir().join(format!("gotham-meal-test-{}", Uuid::new_v4()));
        let meals_dir = tmp.join("meals");
        fs::create_dir_all(&meals_dir)?;
        let mut db = store::open(":memory:".as_ref())?;

        let invalid = create_meal_entry(
            &mut db,
            &meals_dir,
            MealUpload {
                external_id: "m-bad".into(),
                eaten_at: "2026-12-14T12:30:00+01:00".into(),
                note: "not an image".into(),
                mime_type: "image/jpeg".into(),
                image_base64: STANDARD.encode(b"hello world"),
            },
            false,
        );
        assert!(invalid.is_err());

        // Minimal valid PNG header + IHDR bytes
        let png_bytes = [
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D,
        ];
        let (meal, _) = create_meal_entry(
            &mut db,
            &meals_dir,
            MealUpload {
                external_id: "m-1".into(),
                eaten_at: "2026-12-14T12:30:00+01:00".into(),
                note: "Lunch".into(),
                mime_type: "image/png".into(),
                image_base64: STANDARD.encode(png_bytes),
            },
            false,
        )?;
        assert_eq!(meal["status"], "pending");
        let photo_path = meals_dir.join(meal["photo_file"].as_str().unwrap());
        assert!(photo_path.exists());

        // Duplicate external_id is idempotent and does not leak extra files
        let (dup, _) = create_meal_entry(
            &mut db,
            &meals_dir,
            MealUpload {
                external_id: "m-1".into(),
                eaten_at: "2026-12-14T12:30:00+01:00".into(),
                note: "Lunch".into(),
                mime_type: "image/png".into(),
                image_base64: STANDARD.encode(png_bytes),
            },
            false,
        )?;
        assert_eq!(dup["id"], meal["id"]);

        let id = meal["id"].as_i64().unwrap();
        assert!(delete_meal_row(&mut db, &meals_dir, id)?);
        assert!(!photo_path.exists());
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }

    #[cfg(feature = "server")]
    #[tokio::test]
    async fn mobile_auth_requires_bearer_token_and_rejects_origin() -> Result<()> {
        let tmp = std::env::temp_dir().join(format!("gotham-auth-test-{}", Uuid::new_v4()));
        fs::create_dir_all(&tmp)?;
        let db = tmp.join("gotham.sqlite");
        store::open(&db)?;
        let ws = Workspace {
            home: tmp.clone(),
            db,
        };
        let token = mobile_token(&ws)?;
        let app = mobile_router(ws)?;
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let addr = listener.local_addr()?;
        let server = tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });

        let client = reqwest::Client::new();
        let url = format!("http://{addr}/mobile/ping");

        let unauth = client.get(&url).send().await?;
        assert_eq!(unauth.status(), reqwest::StatusCode::FORBIDDEN);

        let with_origin = client
            .get(&url)
            .bearer_auth(&token)
            .header("origin", "http://evil.example")
            .send()
            .await?;
        assert_eq!(with_origin.status(), reqwest::StatusCode::FORBIDDEN);

        let ok = client.get(&url).bearer_auth(&token).send().await?;
        assert_eq!(ok.status(), reqwest::StatusCode::OK);
        let parsed: Value = ok.json().await?;
        assert_eq!(parsed["ok"], true);

        server.abort();
        let _ = fs::remove_dir_all(&tmp);
        Ok(())
    }

    #[test]
    fn mobile_calendar_combines_entries_sleep_and_meals() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        ensure_schema(&db)?;
        let start = 1_765_700_000i64;
        let end = start + 86400;
        db.execute(
            "INSERT INTO calendar_entry(start_ts, end_ts, category, title, source)
             VALUES (?1, ?2, 'focus', 'Deep work', 'manual')",
            params![start + 3600, start + 7200],
        )?;
        db.execute(
            "INSERT INTO browser_sample(minute, host) VALUES (?1, 'github.com')",
            params![(start + 9000) / 60],
        )?;
        let payload = build_mobile_calendar(&mut db, start, end)?;
        assert_eq!(payload["entries"].as_array().unwrap().len(), 1);
        assert_eq!(payload["browser_samples"].as_array().unwrap().len(), 1);
        assert_eq!(payload["history_entries"].as_array().unwrap().len(), 1);
        assert_eq!(
            payload["history_browser_minutes"].as_array().unwrap().len(),
            1
        );
        assert!(payload["sleep_sessions"].is_array());
        assert!(payload["meals"].is_array());
        assert!(build_mobile_calendar(&mut db, end, start).is_err());
        Ok(())
    }

    #[test]
    fn pair_uri_and_qr_svg_render_cleanly() -> Result<()> {
        let uri = build_pair_uri("http://192.168.1.42:4784/", "abc-123");
        assert_eq!(
            uri,
            "gotham://pair?url=http%3A%2F%2F192.168.1.42%3A4784&key=abc-123"
        );
        let svg_out = render_qr_svg(&uri)?;
        assert!(svg_out.contains("<svg"));
        assert!(svg_out.contains("<path"));
        Ok(())
    }
}
