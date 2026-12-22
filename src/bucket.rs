use crate::{Workspace, library, store};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OpenFlags, OptionalExtension, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::BufRead,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

fn empty_payload() -> Value {
    json!({})
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventInput {
    pub source: String,
    pub kind: String,
    #[serde(default)]
    pub external_id: Option<String>,
    #[serde(default = "now")]
    pub occurred_at: i64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default = "empty_payload")]
    pub payload: Value,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct SearchQuery {
    pub query: Option<String>,
    pub source: Option<String>,
    pub kind: Option<String>,
    pub start_ts: Option<i64>,
    pub end_ts: Option<i64>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SyncSummary {
    pub source: String,
    pub ingested: usize,
    pub skipped: usize,
    pub error: Option<String>,
}

fn write_event(db: &Connection, input: &EventInput, skip_unchanged: bool) -> Result<Option<i64>> {
    for (name, value) in [("source", &input.source), ("kind", &input.kind)] {
        ensure!(
            !value.trim().is_empty() && value.chars().count() <= 64 && !value.contains('\0'),
            "Invalid {name}"
        );
    }
    let args = params![
        input.source,
        input.kind,
        input.external_id,
        input.occurred_at,
        input.title,
        input.body,
        serde_json::to_string(&input.payload)?,
        skip_unchanged
    ];
    if input.external_id.is_none() {
        db.prepare_cached(
            "INSERT INTO event(source, kind, external_id, occurred_at, title, body, payload_json)
            VALUES(?,?,?,?,?,?,?)",
        )?
        .execute(&args[..7])?;
        return Ok(Some(db.last_insert_rowid()));
    }
    let mut statement = db.prepare_cached(
        "INSERT INTO event(source, kind, external_id, occurred_at, title, body, payload_json)
         VALUES(?,?,?,?,?,?,?)
         ON CONFLICT(source, external_id) DO UPDATE SET
            kind=excluded.kind, occurred_at=excluded.occurred_at, ingested_at=unixepoch(),
            title=excluded.title, body=excluded.body, payload_json=excluded.payload_json
         WHERE NOT ?8 OR (kind, occurred_at, title, body, payload_json) IS NOT
            (excluded.kind, excluded.occurred_at, excluded.title, excluded.body, excluded.payload_json)
         RETURNING id",
    )?;
    Ok(statement.query_row(args, |row| row.get(0)).optional()?)
}

pub fn ingest_event(db: &Connection, input: &EventInput) -> Result<i64> {
    ensure!(
        input.source != crate::decision::SOURCE,
        "Reserved event source"
    );
    ingest_internal_event(db, input)
}

pub(crate) fn ingest_internal_event(db: &Connection, input: &EventInput) -> Result<i64> {
    write_event(db, input, false)?.context("Event was not written")
}

pub fn ingest_batch(db: &mut Connection, items: &[EventInput]) -> Result<usize> {
    let tx = db.transaction()?;
    for input in items {
        ingest_event(&tx, input)?;
    }
    tx.commit()?;
    Ok(items.len())
}

pub fn ingest_jsonl(db: &mut Connection, reader: impl BufRead) -> Result<usize> {
    let tx = db.transaction()?;
    let mut count = 0;
    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let input = serde_json::from_str(&line)
            .with_context(|| format!("Invalid event on line {}", index + 1))?;
        ingest_event(&tx, &input)
            .with_context(|| format!("Could not ingest line {}", index + 1))?;
        count += 1;
    }
    tx.commit()?;
    Ok(count)
}

pub(crate) fn event_rows(
    db: &Connection,
    sql: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<Value>> {
    let mut events = store::rows(db, sql, args)?;
    for item in &mut events {
        let encoded = item
            .as_object_mut()
            .and_then(|row| row.remove("payload_json"))
            .context("Missing payload")?;
        item["payload"] = serde_json::from_value::<String>(encoded)?.parse()?;
    }
    Ok(events)
}

pub fn search_events(db: &Connection, q: &SearchQuery) -> Result<Vec<Value>> {
    let query = q.query.as_deref().unwrap_or_default().trim();
    let (from, order) = if query.is_empty() {
        ("event e WHERE 1", "e.occurred_at DESC, e.id DESC")
    } else {
        (
            "event_fts JOIN event e ON e.id=event_fts.rowid WHERE event_fts MATCH ?1",
            "bm25(event_fts), e.occurred_at DESC, e.id DESC",
        )
    };
    // Quote each term so operators, column filters and punctuation are always literal.
    let terms = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(" ");
    if !query.is_empty() && terms.is_empty() {
        return Ok(Vec::new());
    }
    event_rows(
        db,
        &format!(
            "SELECT e.* FROM {from}
        AND (?2 IS NULL OR e.source=?2) AND (?3 IS NULL OR e.kind=?3)
        AND (?4 IS NULL OR e.occurred_at>=?4) AND (?5 IS NULL OR e.occurred_at<?5)
        ORDER BY {order} LIMIT ?6"
        ),
        params![
            terms,
            q.source,
            q.kind,
            q.start_ts,
            q.end_ts,
            q.limit.unwrap_or(50).clamp(1, 500)
        ],
    )
}

pub fn timeline(
    db: &Connection,
    start_ts: i64,
    end_ts: i64,
    sources: &[String],
    limit: i64,
) -> Result<Vec<Value>> {
    event_rows(
        db,
        "SELECT * FROM event WHERE occurred_at>=?1 AND occurred_at<?2
        AND (?3='[]' OR source IN (SELECT value FROM json_each(?3)))
        ORDER BY occurred_at, id LIMIT ?4",
        params![
            start_ts,
            end_ts,
            serde_json::to_string(sources)?,
            limit.max(0)
        ],
    )
}

pub fn stats(db: &Connection) -> Result<Value> {
    let mut result = db.query_row(
        "SELECT count(*), min(occurred_at), max(occurred_at) FROM event",
        [],
        |row| {
            Ok(json!({
                "total": row.get::<_, i64>(0)?,
                "earliest": row.get::<_, Option<i64>>(1)?,
                "latest": row.get::<_, Option<i64>>(2)?,
            }))
        },
    )?;
    result["counts"] = json!(store::rows(
        db,
        "SELECT source, kind, count(*) AS count FROM event GROUP BY source, kind ORDER BY source, kind",
        []
    )?);
    result["sync_state"] = json!(store::rows(
        db,
        "SELECT * FROM sync_state ORDER BY source",
        []
    )?);
    Ok(result)
}

impl SyncSummary {
    fn mirror(&mut self, db: &Connection, event: EventInput) -> Result<()> {
        if write_event(db, &event, true)?.is_some() {
            self.ingested += 1;
        } else {
            self.skipped += 1;
        }
        Ok(())
    }

    fn record(&self, db: &Connection) -> Result<()> {
        db.execute(
            "INSERT INTO sync_state(source,last_synced_at,last_count,last_error)
             VALUES(?,unixepoch(),?,?) ON CONFLICT(source) DO UPDATE SET
             last_synced_at=excluded.last_synced_at, last_count=excluded.last_count, last_error=excluded.last_error",
            params![self.source, i64::try_from(self.ingested)?, self.error],
        )?;
        Ok(())
    }
}

fn sync(
    db: &mut Connection,
    source: &str,
    run: impl FnOnce(&Connection, &mut SyncSummary) -> Result<()>,
) -> Result<SyncSummary> {
    let mut summary = SyncSummary {
        source: source.into(),
        ingested: 0,
        skipped: 0,
        error: None,
    };
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    match run(&tx, &mut summary) {
        Ok(()) => {
            summary.record(&tx)?;
            tx.commit()?;
        }
        Err(error) => {
            tx.rollback()?;
            summary.ingested = 0;
            summary.error = Some(format!("{error:#}"));
            summary.record(db)?;
        }
    }
    Ok(summary)
}

pub fn sync_tasks(db: &mut Connection) -> Result<SyncSummary> {
    sync(db, "tasks", |tx, summary| {
        // Tasks have no creation time. Keep the first observation until a start or completion is known.
        let tasks = store::rows(
            tx,
            "SELECT t.*, coalesce(unixepoch(t.done,'utc'), t.started, e.occurred_at, unixepoch()) AS occurred_at,
             CASE WHEN t.done IS NOT NULL THEN 'done' WHEN t.started IS NOT NULL THEN 'started'
                  WHEN t.deferred IS NOT NULL THEN 'deferred' ELSE 'open' END AS status
             FROM task t LEFT JOIN event e ON e.source='gotham_task' AND e.external_id='task:'||t.id",
            [],
        )?;
        for task in tasks {
            summary.mirror(
                tx,
                EventInput {
                    source: "gotham_task".into(),
                    kind: if task["decision"] == 1 {
                        "decision"
                    } else {
                        "task"
                    }
                    .into(),
                    external_id: Some(format!("task:{}", task["id"])),
                    occurred_at: task["occurred_at"]
                        .as_i64()
                        .context("Missing task timestamp")?,
                    title: text(&task, "title").into(),
                    body: ["notes", "answer", "project", "status"]
                        .map(|key| text(&task, key))
                        .join("\n"),
                    payload: task,
                },
            )?;
        }
        Ok(())
    })
}

fn text<'a>(item: &'a Value, key: &str) -> &'a str {
    item[key].as_str().unwrap_or_default()
}

pub fn sync_calendar(db: &mut Connection) -> Result<SyncSummary> {
    sync(db, "calendar", |tx, summary| {
        for entry in store::rows(tx, "SELECT * FROM calendar_entry", [])? {
            summary.mirror(
                tx,
                EventInput {
                    source: "gotham_calendar".into(),
                    kind: text(&entry, "category").into(),
                    external_id: Some(format!("cal:{}", entry["id"])),
                    occurred_at: entry["start_ts"]
                        .as_i64()
                        .context("Missing calendar start")?,
                    title: text(&entry, "title").into(),
                    body: format!("{}\n{}", text(&entry, "notes"), text(&entry, "project")),
                    payload: entry,
                },
            )?;
        }
        Ok(())
    })
}

pub fn sync_browser(db: &mut Connection) -> Result<SyncSummary> {
    sync(db, "browser", |tx, summary| {
        let mut stmt = tx.prepare(
            "SELECT minute/60 AS hour, host, count(*) FROM browser_sample GROUP BY hour, host",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let hour: i64 = row.get(0)?;
            let host: String = row.get(1)?;
            let samples: i64 = row.get(2)?;
            summary.mirror(
                tx,
                EventInput {
                    source: "chrome".into(),
                    kind: "browsing_hour".into(),
                    external_id: Some(format!("chrome:{hour}:{host}")),
                    occurred_at: hour * 3600,
                    body: format!("{samples} min on {host}"),
                    payload: json!({"host": host, "samples": samples, "hour": hour}),
                    title: host,
                },
            )?;
        }
        Ok(())
    })
}

pub fn sync_health(db: &mut Connection) -> Result<SyncSummary> {
    sync(db, "health", |tx, summary| {
        for (kind, table, time) in [
            ("sleep", "sleep_session", "started_at"),
            ("meal", "meal_entry", "eaten_at"),
        ] {
            if !tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?)",
                [table],
                |r| r.get::<_, bool>(0),
            )? {
                continue;
            }
            for item in store::rows(
                tx,
                &format!("SELECT *, unixepoch({time}) AS occurred_at FROM {table}"),
                [],
            )? {
                let Some(occurred_at) = item["occurred_at"].as_i64() else {
                    summary.skipped += 1;
                    continue;
                };
                let (title, body) = if kind == "sleep" {
                    (
                        format!("Sleep · {} min", item["duration_minutes"]),
                        text(&item, "notes"),
                    )
                } else {
                    (
                        format!("Meal · {}", text(&item, "summary")),
                        text(&item, "note"),
                    )
                };
                // Sleep and meals have independent external ID namespaces.
                summary.mirror(
                    tx,
                    EventInput {
                        source: "health".into(),
                        kind: kind.into(),
                        external_id: Some(format!("{kind}:{}", text(&item, "external_id"))),
                        occurred_at,
                        title,
                        body: body.into(),
                        payload: item,
                    },
                )?;
            }
        }
        Ok(())
    })
}

pub fn sync_activity(db: &mut Connection, activity_db_path: &Path) -> Result<SyncSummary> {
    sync(db, "activity", |tx, summary| {
        if !activity_db_path.try_exists()? {
            return Ok(());
        }
        let activity =
            Connection::open_with_flags(activity_db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let mut stmt = activity.prepare("SELECT id,start,end,kind,app,bundle,title FROM events")?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            let id: i64 = row.get("id")?;
            let start: i64 = row.get("start")?;
            let end: i64 = row.get("end")?;
            let kind: String = row.get("kind")?;
            let app: String = row.get("app")?;
            let bundle: String = row.get("bundle")?;
            let title: String = row.get("title")?;
            let payload = json!({
                "id": id, "start": start, "end": end, "kind": kind,
                "app": app, "bundle": bundle, "title": title,
            });
            summary.mirror(
                tx,
                EventInput {
                    source: "mac_activity".into(),
                    external_id: Some(format!("mac:{id}")),
                    occurred_at: start,
                    payload,
                    title: if app.is_empty() { kind.clone() } else { app },
                    kind,
                    body: title,
                },
            )?;
        }
        Ok(())
    })
}

fn sync_items(db: &mut Connection, name: &str, result: Result<Value>) -> Result<SyncSummary> {
    sync(db, name, |tx, summary| {
        let mut data = result?;
        let items = data["items"]
            .as_array_mut()
            .context("Missing library items")?;
        let mut timestamp = tx.prepare(
            "SELECT coalesce(unixepoch(?1), (SELECT occurred_at FROM event WHERE source=?2 AND external_id=?3), unixepoch())")?;
        for item in items.drain(..) {
            let provider = text(&item, "source");
            let (source, kind) = match provider {
                "Git" => ("git", "repo"),
                "GitHub" => ("github", "repo"),
                _ => ("agent_session", "session"),
            };
            let path = text(&item, "path");
            let title = text(&item, "title");
            let external_id = json!([provider, path, title]).to_string();
            let occurred_at = timestamp
                .query_row(params![text(&item, "day"), source, external_id], |r| {
                    r.get(0)
                })?;
            summary.mirror(
                tx,
                EventInput {
                    source: source.into(),
                    kind: kind.into(),
                    external_id: Some(external_id),
                    occurred_at,
                    title: title.into(),
                    body: format!("{provider}\n{path}\n{}", text(&item, "branches")),
                    payload: item,
                },
            )?;
        }
        Ok(())
    })
}

pub fn sync_library(db: &mut Connection, home: &Path) -> Result<SyncSummary> {
    sync_items(db, "library", Ok(library::local(home)))
}

pub fn sync_github(db: &mut Connection) -> Result<SyncSummary> {
    sync_items(db, "github", library::github())
}

pub fn sync_source(workspace: &Workspace, source: &str) -> Result<Vec<SyncSummary>> {
    let mut db = store::open(&workspace.db)?;
    let sources: &[&str] = match source {
        "all" => &[
            "tasks", "calendar", "browser", "health", "activity", "library",
        ],
        "all+github" => &[
            "tasks", "calendar", "browser", "health", "activity", "library", "github",
        ],
        _ => std::slice::from_ref(&source),
    };
    sources
        .iter()
        .map(|name| match *name {
            "tasks" => sync_tasks(&mut db),
            "calendar" => sync_calendar(&mut db),
            "browser" => sync_browser(&mut db),
            "health" => sync_health(&mut db),
            "activity" => sync_activity(&mut db, &workspace.activity_path()),
            "library" => sync_library(&mut db, &workspace.home),
            "github" => sync_github(&mut db),
            _ => bail!("Unknown source: {name}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn event(source: &str, time: i64) -> EventInput {
        EventInput {
            source: source.into(),
            kind: "note".into(),
            external_id: None,
            occurred_at: time,
            title: "Café".into(),
            body: "first-draft".into(),
            payload: json!({"tags":["one"]}),
        }
    }

    fn query(text: &str) -> SearchQuery {
        SearchQuery {
            query: Some(text.into()),
            ..Default::default()
        }
    }

    #[test]
    fn upsert_preserves_identity_and_fts_tracks_edits_and_deletes() -> Result<()> {
        let db = store::open(Path::new(":memory:"))?;
        let mut input = event("journal", 12);
        input.external_id = Some("shared".into());
        let id = ingest_event(&db, &input)?;
        assert_eq!(
            search_events(&db, &query("cafe first-draft"))?[0]["payload"],
            input.payload
        );
        input.kind = "decision".into();
        input.title = "Approved".into();
        input.body = "follow-up".into();
        input.occurred_at = 15;
        input.payload = json!(false);
        assert_eq!(ingest_event(&db, &input)?, id);
        assert!(search_events(&db, &query("draft"))?.is_empty());
        let hits = search_events(&db, &query("journal decision \"approved\" follow-up"))?;
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0]["id"], id);
        assert_eq!(hits[0]["payload"], false);
        assert_eq!(hits[0]["occurred_at"], 15);
        for term in [
            "*-",
            "\0",
            "OR NOT :()",
            "a\"b--c",
            "title:(\\",
            "💡",
            "C++ #",
        ] {
            search_events(&db, &query(term))?;
        }
        input.source = "another".into();
        assert_ne!(ingest_event(&db, &input)?, id);
        db.execute("DELETE FROM event WHERE id=?", [id])?;
        assert_eq!(search_events(&db, &query("approved"))?.len(), 1);
        db.execute(
            "INSERT INTO event_fts(event_fts,rank) VALUES('integrity-check',1)",
            [],
        )?;
        Ok(())
    }

    #[test]
    fn anonymous_events_append_and_invalid_batches_roll_back() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        let input = event("journal", 10);
        assert_ne!(ingest_event(&db, &input)?, ingest_event(&db, &input)?);
        for invalid in [" \t".to_owned(), "x".repeat(65)] {
            let mut item = event("journal", 11);
            item.kind = invalid.clone();
            assert!(ingest_batch(&mut db, &[input.clone(), item]).is_err());
            assert!(ingest_event(&db, &event(&invalid, 11)).is_err());
        }
        assert_eq!(stats(&db)?["total"], 2);
        Ok(())
    }

    #[test]
    fn jsonl_defaults_and_atomic_rollback() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        let before = now();
        let data = br#"{"source":"log","kind":"entry"}

            {"source":"log","kind":"entry","occurred_at":0,"title":"Midnight"}"#;
        assert_eq!(ingest_jsonl(&mut db, &data[..])?, 2);
        let rows = search_events(&db, &SearchQuery::default())?;
        assert!((before..=now()).contains(&rows[0]["occurred_at"].as_i64().unwrap()));
        assert!(rows[0]["external_id"].is_null());
        assert_eq!(rows[0]["title"], "");
        assert_eq!(rows[0]["body"], "");
        assert_eq!(rows[0]["payload"], json!({}));
        assert_eq!(rows[1]["occurred_at"], 0);
        let invalid = br#"{"source":"log","kind":"entry"}
            {invalid"#;
        assert!(ingest_jsonl(&mut db, &invalid[..]).is_err());
        assert_eq!(stats(&db)?["total"], 2);
        Ok(())
    }

    #[test]
    fn search_filters_and_timeline_use_half_open_ranges_and_stable_ordering() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        assert!(stats(&db)?["earliest"].is_null());
        assert_eq!(
            ingest_batch(
                &mut db,
                &[
                    event("b", 20),
                    event("a", 10),
                    event("b", 10),
                    event("a", 30)
                ]
            )?,
            4
        );
        let ids = |rows: Vec<Value>| {
            rows.iter()
                .map(|r| r["id"].as_i64().unwrap())
                .collect::<Vec<_>>()
        };
        assert_eq!(ids(timeline(&db, 10, 30, &[], 10)?), [2, 3, 1]);
        assert_eq!(ids(timeline(&db, 10, 30, &["b".into()], 1)?), [3]);
        assert_eq!(
            ids(search_events(&db, &SearchQuery::default())?),
            [4, 1, 3, 2]
        );
        let mut q = SearchQuery {
            source: Some("b".into()),
            kind: Some("note".into()),
            start_ts: Some(10),
            end_ts: Some(20),
            ..query("draft")
        };
        assert_eq!(ids(search_events(&db, &q)?), [3]);
        q.kind = Some("missing".into());
        assert!(search_events(&db, &q)?.is_empty());
        let stats = stats(&db)?;
        assert_eq!(stats["total"], 4);
        assert_eq!(stats["earliest"], 10);
        assert_eq!(stats["latest"], 30);
        assert_eq!(
            stats["counts"],
            json!([{"source":"a","kind":"note","count":2},{"source":"b","kind":"note","count":2}])
        );
        ingest_batch(&mut db, &vec![event("a", 9); 501])?;
        for (limit, size) in [(None, 50), (Some(-1), 1), (Some(999), 500)] {
            assert_eq!(
                search_events(
                    &db,
                    &SearchQuery {
                        limit,
                        ..query("draft")
                    }
                )?
                .len(),
                size
            );
        }
        Ok(())
    }

    fn workspace() -> Result<Workspace> {
        let home = std::env::temp_dir().join(format!("gotham-bucket-{}", uuid::Uuid::new_v4()));
        fs::create_dir(&home)?;
        Ok(Workspace {
            db: home.join("gotham.sqlite"),
            home,
        })
    }

    #[test]
    fn local_sync_is_repeatable_and_keeps_each_source_distinct() -> Result<()> {
        let ws = workspace()?;
        let mut db = store::open(&ws.db)?;
        assert_eq!(sync_health(&mut db)?.ingested, 0);
        assert_eq!(sync_activity(&mut db, &ws.activity_path())?.ingested, 0);
        assert!(!ws.activity_path().exists());
        crate::health::ensure_schema(&db)?;
        db.execute_batch("DELETE FROM task;
            INSERT INTO task(title,project,notes,minutes,source,decision,answer,done)
            VALUES('Launch','Personal','checklist',30,'Local',1,'approved','2024-01-01 09:00:00');
            INSERT INTO calendar_entry(start_ts,end_ts,category,title,notes) VALUES(100,300,'work','Meeting','budget');
            INSERT INTO browser_sample VALUES(60,'a.org'),(61,'a.org'),(62,'b.org'),(120,'a.org');
            INSERT INTO sleep_session(external_id,started_at,ended_at,duration_minutes,mode,notes)
            VALUES('shared','1970-01-01T01:00:10+01:00','1970-01-01T01:10:10+01:00',10,'manual','nap');
            INSERT INTO meal_entry(external_id,eaten_at,photo_file,note,status)
            VALUES('shared','1970-01-01T00:00:20Z','meal.jpg','toast','pending');")?;
        let recorder = Connection::open(ws.activity_path())?;
        recorder.execute_batch("CREATE TABLE events(id INTEGER PRIMARY KEY,start,end,kind,app,bundle,title);
            INSERT INTO events VALUES(1,30,40,'active','Editor','dev.editor','Document'),(2,40,41,'sleep','','','');")?;
        let claude = ws.home.join(".claude/projects/demo");
        fs::create_dir_all(&claude)?;
        fs::write(claude.join("session.jsonl"), "")?;
        let first = ws.sync_bucket("all")?;
        assert_eq!(first.len(), 6);
        assert!(first.iter().all(|s| s.error.is_none()), "{first:?}");
        assert_eq!(
            first.iter().map(|s| s.ingested).collect::<Vec<_>>(),
            [1, 1, 3, 2, 2, 1]
        );
        let again = ws.sync_bucket("all")?;
        assert!(
            again.iter().all(|s| s.error.is_none() && s.ingested == 0),
            "{again:?}"
        );
        assert_eq!(again.iter().map(|s| s.skipped).sum::<usize>(), 10);
        let stats = ws.bucket_stats()?;
        assert_eq!(stats["total"], 10);
        assert_eq!(stats["sync_state"].as_array().unwrap().len(), 6);
        assert!(ws.sync_bucket("unknown").is_err());
        assert_eq!(
            ws.search_bucket(&query("checklist approved Personal done"))?[0]["kind"],
            "decision"
        );
        assert_eq!(
            ws.search_bucket(&query("budget"))?[0]["source"],
            "gotham_calendar"
        );
        let health = ws.bucket_timeline(0, 30, &["health".into()], 10)?;
        assert_eq!(health[0]["occurred_at"], 10);
        assert_eq!(health[1]["occurred_at"], 20);
        let sites = ws.bucket_timeline(3600, 7200, &["chrome".into()], 10)?;
        assert_eq!(sites.len(), 2);
        assert_eq!(
            sites[0]["payload"],
            json!({"host":"a.org","hour":1,"samples":2})
        );
        db.execute("INSERT INTO browser_sample VALUES(63,'a.org')", [])?;
        assert_eq!(ws.sync_bucket("browser")?[0].ingested, 1);
        assert_eq!(
            ws.search_bucket(&query("3 min"))?[0]["body"],
            "3 min on a.org"
        );
        let mac = ws.bucket_timeline(30, 50, &["mac_activity".into()], 10)?;
        assert_eq!(mac[0]["title"], "Editor");
        assert_eq!(mac[0]["body"], "Document");
        assert_eq!(mac[1]["title"], "sleep");
        ws.clear_activity_history()?;
        assert_eq!(
            recorder.query_row("SELECT count(*) FROM events", [], |r| r.get::<_, i64>(0))?,
            0
        );
        assert!(ws.search_bucket(&query("Document"))?.is_empty());
        assert_eq!(ws.bucket_stats()?["total"], 8);
        fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn library_keys_separate_providers_and_github_dates_update_in_place() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        let items = json!({"items": [
            {"source":"Git", "path":"/code/demo", "title":"demo", "branches":"main"},
            {"source":"Codex", "path":"/code/demo", "title":"demo"},
            {"source":"T3 Code", "path":"/code/demo", "title":"demo"},
            {"source":"OpenCode", "path":"/code/demo", "title":"demo"}
        ]});
        assert_eq!(
            sync_items(&mut db, "library", Ok(items.clone()))?.ingested,
            4
        );
        assert_eq!(sync_items(&mut db, "library", Ok(items))?.skipped, 4);
        assert_eq!(search_events(&db, &query("main"))?[0]["source"], "git");
        let repo = |day: &str| {
            Ok(json!({"items": [
                {"source":"GitHub", "path":"https://github.com/example/demo", "title":"example/demo","day":day}
            ]}))
        };
        sync_items(&mut db, "github", repo("1970-01-02"))?;
        sync_items(&mut db, "github", repo("1970-01-03"))?;
        let repos = timeline(&db, 0, 259200, &["github".into()], 10)?;
        assert_eq!(repos.len(), 1);
        assert_eq!(repos[0]["kind"], "repo");
        assert_eq!(repos[0]["occurred_at"], 172800);
        assert_eq!(stats(&db)?["total"], 5);
        Ok(())
    }

    #[test]
    fn connector_failure_rolls_back_and_recovery_clears_the_error() -> Result<()> {
        let ws = workspace()?;
        let activity = Connection::open(ws.activity_path())?;
        activity.execute_batch(
            "CREATE TABLE events(id INTEGER PRIMARY KEY,start,end,kind,app,bundle,title);
            INSERT INTO events VALUES(1,10,20,'active','Editor','',''),(2,20,30,'','','','');",
        )?;
        assert!(ws.sync_bucket("activity")?[0].error.is_some());
        let failed = ws.bucket_stats()?;
        assert_eq!(failed["total"], 0);
        assert!(failed["sync_state"][0]["last_error"].is_string());
        activity.execute("UPDATE events SET kind='idle' WHERE id=2", [])?;
        assert_eq!(ws.sync_bucket("activity")?[0].ingested, 2);
        let state = &ws.bucket_stats()?["sync_state"][0];
        assert!(state["last_error"].is_null());
        assert_eq!(state["last_count"], 2);
        fs::remove_dir_all(ws.home)?;
        Ok(())
    }
}
