use anyhow::{Result, anyhow, bail};
use gotham::Workspace;
use rusqlite::{Connection, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Default, PartialEq, Debug, Deserialize)]
pub(super) struct Sample {
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub app: String,
    #[serde(default)]
    pub bundle: String,
    #[serde(default)]
    pub title: String,
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum Action {
    Status,
    Read {
        day: i64,
        until: i64,
    },
    Change {
        action: String,
    },
    Sample {
        #[serde(default)]
        event: i32,
        sample: Option<Sample>,
    },
}

pub(super) struct Recorder {
    db: Connection,
    last: Option<(i64, i64, Sample)>,
    sleeping: bool,
    away: bool,
    screen_off: bool,
    failed: bool,
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

impl Recorder {
    pub(super) fn open(path: &Path) -> rusqlite::Result<Self> {
        let db = Connection::open(path)?;
        db.execute_batch(
            "PRAGMA secure_delete=ON;
            CREATE TABLE IF NOT EXISTS settings(id INTEGER PRIMARY KEY CHECK(id=1),enabled INTEGER NOT NULL,titles INTEGER NOT NULL);
            INSERT OR IGNORE INTO settings VALUES(1,0,0);
            CREATE TABLE IF NOT EXISTS events(id INTEGER PRIMARY KEY AUTOINCREMENT,start INTEGER NOT NULL,end INTEGER NOT NULL,kind TEXT NOT NULL,app TEXT NOT NULL,bundle TEXT NOT NULL,title TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS events_end ON events(end);",
        )?;
        Ok(Self {
            db,
            last: None,
            sleeping: false,
            away: false,
            screen_off: false,
            failed: false,
        })
    }

    pub(super) fn open_workspace(workspace: &Workspace, start_capture: bool) -> Result<Self> {
        let mut recorder = Self::open(&workspace.activity_path())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(
                workspace.activity_path(),
                std::fs::Permissions::from_mode(0o600),
            )?;
        }
        if start_capture {
            recorder.change("start")?;
        }
        Ok(recorder)
    }

    pub(super) fn settings(&self) -> rusqlite::Result<(bool, bool)> {
        self.db
            .query_row("SELECT enabled,titles FROM settings", [], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })
    }

    pub(super) fn status(&self) -> rusqlite::Result<Value> {
        let (enabled, titles) = self.settings()?;
        Ok(json!({"enabled": enabled, "titles": titles, "failed": self.failed}))
    }

    fn record(&mut self, at: i64, mut sample: Sample) -> rusqlite::Result<()> {
        sample.title = sample.title.chars().take(300).collect();
        let tx = self.db.transaction()?;
        let mut extend = None;
        if let Some((id, prev, last)) = &self.last
            && (0..=15).contains(&(at - prev))
            && !matches!(last.kind.as_str(), "sleep" | "wake")
        {
            let changed = tx.execute(
                "UPDATE events SET end=? WHERE id=? AND end=?",
                params![at, id, prev],
            )?;
            if changed == 1 && last == &sample {
                extend = Some(*id);
            }
        }
        let id = if let Some(id) = extend {
            id
        } else {
            tx.execute(
                "INSERT INTO events(start,end,kind,app,bundle,title) VALUES(?,?,?,?,?,?)",
                params![at, at, sample.kind, sample.app, sample.bundle, sample.title],
            )?;
            tx.last_insert_rowid()
        };
        tx.commit()?;
        self.last = Some((id, at, sample));
        Ok(())
    }

    pub(super) fn tick(&mut self, event: i32, sample: Option<Sample>) -> rusqlite::Result<()> {
        let at = now();
        match event {
            1 => self.sleeping = true,
            2 => self.sleeping = false,
            3 => self.screen_off = true,
            4 => self.screen_off = false,
            5 => self.away = true,
            6 => self.away = false,
            _ => {}
        }
        let (enabled, titles) = self.settings()?;
        if !enabled {
            self.last = None;
            return Ok(());
        }
        if event == 1 || event == 2 {
            self.record(
                at,
                Sample {
                    kind: if event == 1 { "sleep" } else { "wake" }.into(),
                    ..Sample::default()
                },
            )?;
        }
        if self.sleeping {
            return Ok(());
        }
        let sample = if self.away || self.screen_off {
            Sample {
                kind: "locked".into(),
                ..Sample::default()
            }
        } else {
            let mut s = sample.unwrap_or_else(|| Sample {
                kind: "locked".into(),
                ..Sample::default()
            });
            if !titles {
                s.title.clear();
            }
            s
        };
        self.record(at, sample)
    }

    pub(super) fn change(&mut self, action: &str) -> rusqlite::Result<()> {
        match action {
            "start" | "pause" => {
                self.db
                    .execute("UPDATE settings SET enabled=?", [action == "start"])?;
            }
            "titles-on" | "titles-off" => {
                self.db
                    .execute("UPDATE settings SET titles=?", [action == "titles-on"])?;
            }
            _ => return Err(rusqlite::Error::InvalidQuery),
        }
        self.reset_continuity();
        Ok(())
    }

    fn reset_continuity(&mut self) {
        self.last = None;
        self.failed = false;
    }

    fn report(&self, day: i64, until: i64) -> rusqlite::Result<Value> {
        let (enabled, titles) = self.settings()?;
        let mut query = self.db.prepare(
            "SELECT start,end,kind,app,bundle,title FROM events WHERE end>=? AND start<? ORDER BY id DESC",
        )?;
        let events = query
            .query_map([day, until], |r| {
                Ok(json!({
                    "start": r.get::<_, i64>(0)?,
                    "end": r.get::<_, i64>(1)?,
                    "kind": r.get::<_, String>(2)?,
                    "app": r.get::<_, String>(3)?,
                    "bundle": r.get::<_, String>(4)?,
                    "title": r.get::<_, String>(5)?
                }))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(json!({"enabled": enabled, "titles": titles, "events": events, "failed": self.failed}))
    }

    pub(super) fn handle(&mut self, workspace: &Workspace, action: Action) -> Result<Value> {
        match action {
            Action::Status => Ok(self.status()?),
            Action::Read { day, until } => {
                if !(1..=691200).contains(&until.saturating_sub(day)) {
                    bail!("Invalid date");
                }
                Ok(self.report(day, until)?)
            }
            Action::Change { action } => {
                if action == "clear" {
                    workspace
                        .clear_activity_history()
                        .map_err(|_| anyhow!("Activity storage unavailable"))?;
                    self.reset_continuity();
                } else {
                    self.change(&action)
                        .map_err(|_| anyhow!("Invalid activity action"))?;
                }
                Ok(self.status()?)
            }
            Action::Sample { event, sample } => {
                self.failed = self.tick(event, sample).is_err();
                Ok(self.status()?)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(kind: &str) -> Sample {
        Sample {
            kind: kind.into(),
            ..Default::default()
        }
    }

    #[test]
    fn splits_on_transition_gap_and_clock_reversal() -> rusqlite::Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        for (t, k) in [
            (10, "active"),
            (15, "active"),
            (17, "idle"),
            (22, "idle"),
            (200, "idle"),
            (190, "idle"),
        ] {
            r.record(t, sample(k))?;
        }
        let data = r.report(0, 250)?;
        let rows = data["events"].as_array().unwrap();
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[3]["end"], 17);
        assert_eq!(rows[2]["end"], 22);
        assert_eq!(rows[1]["end"], 200);
        assert_eq!(r.report(23, 180)?["events"], json!([]));
        Ok(())
    }

    #[test]
    fn pause_breaks_continuity() -> rusqlite::Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        assert_eq!(r.settings()?, (false, false));
        r.change("start")?;
        let at = now();
        r.record(at, sample("active"))?;
        r.change("pause")?;
        r.tick(1, None)?;
        r.tick(2, None)?;
        assert_eq!(r.settings()?, (false, false));
        r.change("start")?;
        r.record(at + 5, sample("active"))?;
        assert_eq!(r.report(at, at + 20)?["events"][1]["end"], at);
        Ok(())
    }

    #[test]
    fn retains_old_rows_and_suppresses_samples_during_sleep() -> rusqlite::Result<()> {
        let mut r = Recorder::open(Path::new(":memory:"))?;
        r.change("start")?;
        r.record(1, sample("active"))?;
        r.tick(1, None)?;
        r.tick(0, Some(sample("active")))?;
        let report = r.report(0, now() + 1)?;
        let events = report["events"].as_array().unwrap();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["kind"], "sleep");
        assert_eq!(events[1]["start"], 1);
        assert_eq!(r.last.unwrap().2.kind, "sleep");
        Ok(())
    }
}
