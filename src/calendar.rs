use crate::store;
use anyhow::{Result, ensure};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};

const CATEGORIES: &[&str] = &[
    "focus",
    "work",
    "communication",
    "browsing",
    "personal",
    "health",
    "rest",
    "sleep",
    "unknown",
];

#[derive(Deserialize)]
pub struct EntryInput {
    id: Option<i64>,
    start_ts: i64,
    end_ts: i64,
    category: String,
    title: String,
    project: Option<String>,
    notes: Option<String>,
}

#[derive(Deserialize)]
pub struct SleepImportEntry {
    start_ts: i64,
    end_ts: i64,
    title: Option<String>,
    notes: Option<String>,
    external_id: String,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Read { start: i64, end: i64 },
    Save { entry: EntryInput },
    Delete { id: i64 },
    ImportSleep { entries: Vec<SleepImportEntry> },
}

pub fn handle(db: &mut Connection, request: Request) -> Result<Value> {
    match request {
        Request::Read { start, end } => {
            ensure!(end > start && end - start <= 32 * 86400, "Invalid range");
            let entries = store::rows(
                db,
                "SELECT id, start_ts, end_ts, category, title, project, notes, source, external_id
                 FROM calendar_entry
                 WHERE end_ts > ?1 AND start_ts < ?2
                 ORDER BY start_ts, id",
                params![start, end],
            )?;
            let min_start = start.div_euclid(60);
            let min_end = (end + 59).div_euclid(60);
            let browser_samples = store::rows(
                db,
                "SELECT minute, host FROM browser_sample
                 WHERE minute >= ?1 AND minute < ?2
                 ORDER BY minute",
                params![min_start, min_end],
            )?;
            let active_focus = store::rows(
                db,
                "SELECT id, title, project, started FROM task WHERE started IS NOT NULL LIMIT 1",
                [],
            )?
            .into_iter()
            .next();
            Ok(json!({
                "entries": entries,
                "browser_samples": browser_samples,
                "active_focus": active_focus,
            }))
        }
        Request::Save { entry } => {
            let title = entry.title.trim();
            ensure!((1..=300).contains(&title.chars().count()), "Invalid title");
            let notes = entry.notes.unwrap_or_default();
            ensure!(notes.len() <= 12000, "Notes too long");
            ensure!(
                entry.end_ts > entry.start_ts && entry.end_ts - entry.start_ts <= 7 * 86400,
                "Invalid time range"
            );
            ensure!(
                CATEGORIES.contains(&entry.category.as_str()),
                "Invalid category"
            );
            let project = entry
                .project
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());

            let id = if let Some(id) = entry.id {
                let updated = db.execute(
                    "UPDATE calendar_entry
                     SET start_ts=?1, end_ts=?2, category=?3, title=?4, project=?5, notes=?6
                     WHERE id=?7",
                    params![
                        entry.start_ts,
                        entry.end_ts,
                        entry.category,
                        title,
                        project,
                        notes,
                        id
                    ],
                )?;
                ensure!(updated == 1, "Unknown calendar entry");
                id
            } else {
                db.execute(
                    "INSERT INTO calendar_entry(start_ts, end_ts, category, title, project, notes, source)
                     VALUES(?1, ?2, ?3, ?4, ?5, ?6, 'manual')",
                    params![
                        entry.start_ts,
                        entry.end_ts,
                        entry.category,
                        title,
                        project,
                        notes
                    ],
                )?;
                db.last_insert_rowid()
            };
            Ok(json!({ "id": id }))
        }
        Request::Delete { id } => {
            let deleted = db.execute("DELETE FROM calendar_entry WHERE id=?", [id])?;
            ensure!(deleted == 1, "Unknown calendar entry");
            Ok(json!({ "deleted": true }))
        }
        Request::ImportSleep { entries } => {
            let total = entries.len();
            ensure!(!entries.is_empty() && total <= 5000, "Invalid sleep import");
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let mut added = 0usize;
            for item in entries {
                ensure!(
                    item.end_ts > item.start_ts && item.end_ts - item.start_ts <= 48 * 3600,
                    "Invalid sleep interval"
                );
                let ext = item.external_id.trim();
                ensure!(
                    !ext.is_empty() && ext.len() <= 300,
                    "Invalid sleep identifier"
                );
                let title = item
                    .title
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("Sleep");
                ensure!(title.chars().count() <= 300, "Title too long");
                let notes = item.notes.unwrap_or_default();
                ensure!(notes.len() <= 12000, "Notes too long");
                added += tx.execute(
                    "INSERT INTO calendar_entry(start_ts, end_ts, category, title, project, notes, source, external_id)
                     VALUES(?1, ?2, 'sleep', ?3, NULL, ?4, 'sleep_import', ?5)
                     ON CONFLICT(external_id) DO NOTHING",
                    params![item.start_ts, item.end_ts, title, notes, ext],
                )?;
            }
            tx.commit()?;
            Ok(json!({ "added": added, "skipped": total - added }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn database() -> Connection {
        store::open(Path::new(":memory:")).unwrap()
    }

    fn run(db: &mut Connection, cmd: Value) -> Result<Value> {
        handle(db, serde_json::from_value(cmd)?)
    }

    #[test]
    fn read_returns_overlapping_entries_browser_samples_and_active_focus() -> Result<()> {
        let mut db = database();
        // Midnight-spanning sleep entry: 950..1050 overlaps [1000, 2000)
        run(
            &mut db,
            json!({
                "op": "save",
                "entry": {
                    "start_ts": 950,
                    "end_ts": 1050,
                    "category": "sleep",
                    "title": "Sleep"
                }
            }),
        )?;
        // Outside range
        run(
            &mut db,
            json!({
                "op": "save",
                "entry": {
                    "start_ts": 2000,
                    "end_ts": 2500,
                    "category": "personal",
                    "title": "Later"
                }
            }),
        )?;
        // Browser sample inside range (minute 20 = 1200s) and outside range
        db.execute(
            "INSERT INTO browser_sample(minute, host) VALUES (10, 'before.test'), (20, 'github.com'), (40, 'after.test')",
            [],
        )?;
        db.execute("UPDATE task SET started=1500 WHERE id=1", [])?;

        let res = run(&mut db, json!({"op": "read", "start": 1000, "end": 2000}))?;
        let entries = res["entries"].as_array().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0]["title"], "Sleep");

        let samples = res["browser_samples"].as_array().unwrap();
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0]["host"], "github.com");

        assert_eq!(res["active_focus"]["id"], 1);
        assert_eq!(res["active_focus"]["started"], 1500);
        Ok(())
    }

    #[test]
    fn save_validates_fields_updates_and_deletes() -> Result<()> {
        let mut db = database();
        assert!(
            run(
                &mut db,
                json!({"op":"save","entry":{"start_ts":200,"end_ts":100,"category":"work","title":"Bad"}})
            )
            .is_err()
        );
        assert!(
            run(
                &mut db,
                json!({"op":"save","entry":{"start_ts":100,"end_ts":200,"category":"invalid","title":"Bad"}})
            )
            .is_err()
        );
        assert!(
            run(
                &mut db,
                json!({"op":"save","entry":{"start_ts":100,"end_ts":200,"category":"work","title":"   "}})
            )
            .is_err()
        );
        assert!(
            run(
                &mut db,
                json!({"op":"save","entry":{"start_ts":100,"end_ts":200,"category":"work","title":"Unknown proj","project":"NoSuchProject"}})
            )
            .is_err()
        );

        let created = run(
            &mut db,
            json!({
                "op": "save",
                "entry": {
                    "start_ts": 1000,
                    "end_ts": 4600,
                    "category": "health",
                    "title": "Morning run",
                    "project": "",
                    "notes": "5km"
                }
            }),
        )?;
        let id = created["id"].as_i64().unwrap();

        run(
            &mut db,
            json!({
                "op": "save",
                "entry": {
                    "id": id,
                    "start_ts": 1000,
                    "end_ts": 5000,
                    "category": "health",
                    "title": "Morning run + stretch",
                    "project": "Personal",
                    "notes": "6km"
                }
            }),
        )?;
        let read = run(&mut db, json!({"op": "read", "start": 0, "end": 10000}))?;
        assert_eq!(read["entries"][0]["title"], "Morning run + stretch");
        assert_eq!(read["entries"][0]["project"], "Personal");

        run(&mut db, json!({"op": "delete", "id": id}))?;
        assert!(run(&mut db, json!({"op": "delete", "id": id})).is_err());
        let after = run(&mut db, json!({"op": "read", "start": 0, "end": 10000}))?;
        assert_eq!(after["entries"].as_array().unwrap().len(), 0);
        Ok(())
    }

    #[test]
    fn import_sleep_is_idempotent_and_atomic() -> Result<()> {
        let mut db = database();
        let invalid_batch = json!({
            "op": "import_sleep",
            "entries": [
                {"start_ts": 1000, "end_ts": 29800, "external_id": "sleep/1"},
                {"start_ts": 40000, "end_ts": 39000, "external_id": "sleep/bad"}
            ]
        });
        assert!(run(&mut db, invalid_batch).is_err());
        assert_eq!(
            db.query_row("SELECT count(*) FROM calendar_entry", [], |r| r.get::<_, i64>(0))?,
            0
        );

        let batch = json!({
            "op": "import_sleep",
            "entries": [
                {"start_ts": 1000, "end_ts": 29800, "title": "Night sleep", "notes": "8h", "external_id": "sleep/1"},
                {"start_ts": 1000, "end_ts": 29800, "external_id": "sleep/1"},
                {"start_ts": 87400, "end_ts": 116200, "external_id": "sleep/2"}
            ]
        });
        let first = run(&mut db, batch.clone())?;
        assert_eq!(first["added"], 2);
        assert_eq!(first["skipped"], 1);

        let second = run(&mut db, batch)?;
        assert_eq!(second["added"], 0);
        assert_eq!(second["skipped"], 3);
        Ok(())
    }
}
