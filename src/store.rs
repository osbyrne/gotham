use anyhow::{Result, ensure};
use rusqlite::{Connection, OptionalExtension, Params, named_params, params, types::ValueRef};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

pub fn open(path: &Path) -> Result<Connection> {
    let mut db = Connection::open(path)?;
    db.execute_batch("PRAGMA foreign_keys=ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version == 0 {
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("metrics.sql"))?;
        tx.execute_batch(include_str!("schema.sql"))?;
        tx.commit()?;
    }
    if version < 2 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS calendar_entry (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                start_ts INTEGER NOT NULL,
                end_ts INTEGER NOT NULL CHECK(end_ts > start_ts),
                category TEXT NOT NULL CHECK(category IN (
                    'focus', 'work', 'communication', 'browsing',
                    'personal', 'health', 'rest', 'sleep', 'unknown'
                )),
                title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 300),
                project TEXT REFERENCES project(name) ON UPDATE CASCADE ON DELETE SET NULL,
                notes TEXT NOT NULL DEFAULT '',
                source TEXT NOT NULL DEFAULT 'manual'
                    CHECK(source IN ('manual', 'focus', 'sleep_import')),
                external_id TEXT UNIQUE
            ) STRICT;
            CREATE INDEX IF NOT EXISTS calendar_entry_range ON calendar_entry(end_ts, start_ts);
            CREATE TABLE IF NOT EXISTS browser_sample (
                minute INTEGER PRIMARY KEY,
                host TEXT NOT NULL
            ) STRICT;
            PRAGMA user_version=2;",
        )?;
        tx.commit()?;
    }
    if version < 3 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS event (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                source TEXT NOT NULL CHECK(length(trim(source)) BETWEEN 1 AND 64),
                kind TEXT NOT NULL CHECK(length(trim(kind)) BETWEEN 1 AND 64),
                external_id TEXT,
                occurred_at INTEGER NOT NULL,
                ingested_at INTEGER NOT NULL DEFAULT (unixepoch()),
                title TEXT NOT NULL DEFAULT '',
                body TEXT NOT NULL DEFAULT '',
                payload_json TEXT NOT NULL DEFAULT '{}',
                UNIQUE(source, external_id)
            ) STRICT;
            CREATE INDEX IF NOT EXISTS event_occurred ON event(occurred_at DESC, id DESC);
            CREATE INDEX IF NOT EXISTS event_source_kind ON event(source, kind, occurred_at DESC);
            CREATE VIRTUAL TABLE IF NOT EXISTS event_fts USING fts5(
                title, body, source, kind, content='event', content_rowid='id', tokenize='unicode61'
            );
            CREATE TRIGGER IF NOT EXISTS event_insert AFTER INSERT ON event BEGIN
                INSERT INTO event_fts(rowid, title, body, source, kind)
                VALUES(new.id, new.title, new.body, new.source, new.kind);
            END;
            CREATE TRIGGER IF NOT EXISTS event_delete AFTER DELETE ON event BEGIN
                INSERT INTO event_fts(event_fts, rowid, title, body, source, kind)
                VALUES('delete', old.id, old.title, old.body, old.source, old.kind);
            END;
            CREATE TRIGGER IF NOT EXISTS event_update AFTER UPDATE ON event BEGIN
                INSERT INTO event_fts(event_fts, rowid, title, body, source, kind)
                VALUES('delete', old.id, old.title, old.body, old.source, old.kind);
                INSERT INTO event_fts(rowid, title, body, source, kind)
                VALUES(new.id, new.title, new.body, new.source, new.kind);
            END;
            CREATE TABLE IF NOT EXISTS sync_state (
                source TEXT PRIMARY KEY CHECK(length(trim(source)) BETWEEN 1 AND 64),
                cursor TEXT,
                last_synced_at INTEGER NOT NULL,
                last_count INTEGER NOT NULL DEFAULT 0,
                last_error TEXT
            ) STRICT;
            PRAGMA user_version=3;",
        )?;
        tx.commit()?;
    }
    if version < 4 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS entity (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL CHECK(kind IN (
                    'person', 'project', 'organization', 'topic', 'place', 'account', 'tool', 'other'
                )),
                name TEXT NOT NULL CHECK(length(trim(name)) BETWEEN 1 AND 200),
                canonical_key TEXT NOT NULL UNIQUE,
                aliases_json TEXT NOT NULL DEFAULT '[]',
                summary TEXT NOT NULL DEFAULT '',
                metadata_json TEXT NOT NULL DEFAULT '{}',
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                updated_at INTEGER NOT NULL DEFAULT (unixepoch())
            ) STRICT;
            CREATE INDEX IF NOT EXISTS entity_kind_name ON entity(kind, name);
            CREATE TABLE IF NOT EXISTS entity_edge (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                from_entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
                to_entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
                relation TEXT NOT NULL CHECK(length(trim(relation)) BETWEEN 1 AND 80),
                confidence REAL NOT NULL DEFAULT 1.0 CHECK(confidence BETWEEN 0.0 AND 1.0),
                evidence_event_id INTEGER REFERENCES event(id) ON DELETE SET NULL,
                notes TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                UNIQUE(from_entity_id, to_entity_id, relation)
            ) STRICT;
            CREATE INDEX IF NOT EXISTS entity_edge_to ON entity_edge(to_entity_id);
            CREATE TABLE IF NOT EXISTS event_entity (
                event_id INTEGER NOT NULL REFERENCES event(id) ON DELETE CASCADE,
                entity_id INTEGER NOT NULL REFERENCES entity(id) ON DELETE CASCADE,
                role TEXT NOT NULL DEFAULT 'mentions' CHECK(length(trim(role)) BETWEEN 1 AND 64),
                confidence REAL NOT NULL DEFAULT 1.0 CHECK(confidence BETWEEN 0.0 AND 1.0),
                PRIMARY KEY (event_id, entity_id, role)
            ) STRICT;
            CREATE INDEX IF NOT EXISTS event_entity_by_entity ON event_entity(entity_id, event_id DESC);
            CREATE TABLE IF NOT EXISTS commitment (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                statement TEXT NOT NULL CHECK(length(trim(statement)) BETWEEN 1 AND 600),
                direction TEXT NOT NULL DEFAULT 'outbound' CHECK(direction IN ('outbound', 'inbound', 'mutual')),
                counterparty_entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
                project_entity_id INTEGER REFERENCES entity(id) ON DELETE SET NULL,
                due_at INTEGER,
                status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open', 'done', 'cancelled', 'expired')),
                confidence REAL NOT NULL DEFAULT 1.0 CHECK(confidence BETWEEN 0.0 AND 1.0),
                source_event_id INTEGER REFERENCES event(id) ON DELETE SET NULL,
                notes TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                updated_at INTEGER NOT NULL DEFAULT (unixepoch())
            ) STRICT;
            CREATE INDEX IF NOT EXISTS commitment_status_due ON commitment(status, due_at);
            PRAGMA user_version=4;",
        )?;
        tx.commit()?;
    }
    if version < 5 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS analysis_report (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                kind TEXT NOT NULL CHECK(length(trim(kind)) BETWEEN 1 AND 64),
                period_start INTEGER NOT NULL,
                period_end INTEGER NOT NULL CHECK(period_end >= period_start),
                title TEXT NOT NULL CHECK(length(trim(title)) BETWEEN 1 AND 300),
                summary_md TEXT NOT NULL,
                metrics_json TEXT NOT NULL DEFAULT '{}',
                model TEXT NOT NULL DEFAULT 'local',
                created_at INTEGER NOT NULL DEFAULT (unixepoch())
            ) STRICT;
            CREATE INDEX IF NOT EXISTS analysis_report_created ON analysis_report(created_at DESC, id DESC);
            PRAGMA user_version=5;",
        )?;
        tx.commit()?;
    }
    if version < 6 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS decision_action (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                action_type TEXT NOT NULL CHECK(length(trim(action_type)) BETWEEN 1 AND 80),
                args_json TEXT NOT NULL DEFAULT '{}',
                rationale TEXT NOT NULL CHECK(length(trim(rationale)) BETWEEN 1 AND 2000),
                evidence_event_ids_json TEXT NOT NULL DEFAULT '[]',
                policy_version TEXT NOT NULL DEFAULT 'v1' CHECK(length(trim(policy_version)) BETWEEN 1 AND 64),
                actor TEXT NOT NULL DEFAULT 'agent' CHECK(length(trim(actor)) BETWEEN 1 AND 64),
                autonomy_tier INTEGER NOT NULL CHECK(autonomy_tier IN (0, 1, 2)),
                status TEXT NOT NULL CHECK(status IN (
                    'proposed', 'approved', 'executed', 'rejected', 'undone', 'failed'
                )),
                result_json TEXT,
                undo_json TEXT,
                feedback TEXT NOT NULL DEFAULT '',
                created_at INTEGER NOT NULL DEFAULT (unixepoch()),
                decided_at INTEGER,
                executed_at INTEGER
            ) STRICT;
            CREATE INDEX IF NOT EXISTS decision_status_created ON decision_action(status, created_at DESC, id DESC);
            CREATE INDEX IF NOT EXISTS decision_action_type ON decision_action(action_type, policy_version);
            PRAGMA user_version=6;",
        )?;
        tx.commit()?;
    }
    if version < 7 {
        let tx = db.transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS oauth_connection (
                provider TEXT PRIMARY KEY CHECK(provider IN ('google', 'github', 'slack', 'notion', 'linear')),
                client_id TEXT NOT NULL DEFAULT '',
                client_secret TEXT NOT NULL DEFAULT '',
                access_token TEXT NOT NULL DEFAULT '',
                refresh_token TEXT NOT NULL DEFAULT '',
                token_type TEXT NOT NULL DEFAULT 'Bearer',
                scope TEXT NOT NULL DEFAULT '',
                expires_at INTEGER,
                account_id TEXT NOT NULL DEFAULT '',
                account_label TEXT NOT NULL DEFAULT '',
                metadata_json TEXT NOT NULL DEFAULT '{}',
                status TEXT NOT NULL DEFAULT 'disconnected' CHECK(status IN ('disconnected', 'pending', 'connected', 'error')),
                last_error TEXT,
                updated_at INTEGER NOT NULL DEFAULT (unixepoch())
            ) STRICT;
            PRAGMA user_version=7;",
        )?;
        tx.commit()?;
    }
    Ok(db)
}

pub fn rows(db: &Connection, sql: &str, args: impl Params) -> Result<Vec<Value>> {
    let mut stmt = db.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().map(String::from).collect();
    let results = stmt.query_map(args, |r| {
        let mut item = json!({});
        for (i, key) in names.iter().enumerate() {
            item[key] = match r.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                ValueRef::Blob(_) => Value::Null,
            }
        }
        Ok(item)
    })?;
    Ok(results.collect::<Result<_, _>>()?)
}

#[derive(Deserialize)]
pub struct Task {
    id: Option<i64>,
    title: String,
    project: String,
    notes: String,
    minutes: i64,
    due: Option<String>,
    #[serde(default)]
    priority: bool,
    #[serde(default)]
    decision: bool,
    external_id: Option<String>,
    source: Option<String>,
}
#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Command {
    Read,
    Save {
        task: Task,
    },
    Import {
        tasks: Vec<Task>,
    },
    Project {
        name: String,
        paused: bool,
        outcome: String,
        status: String,
        evidence: String,
    },
    Capacity {
        minutes: Option<i64>,
    },
    Decide {
        id: i64,
        answer: String,
    },
    Action {
        id: i64,
        action: String,
    },
    Rate {
        id: i64,
        review: String,
        problem: Option<String>,
    },
}
#[derive(Deserialize)]
pub struct Request {
    revision: Option<i64>,
    #[serde(flatten)]
    command: Command,
}

fn log_running_focus(
    tx: &Connection,
    task_id: Option<i64>,
    project_name: Option<&str>,
) -> Result<()> {
    tx.execute(
        "INSERT INTO calendar_entry(start_ts, end_ts, category, title, project, notes, source)
         SELECT started, unixepoch(), 'focus', title, project, '', 'focus'
         FROM task
         WHERE started IS NOT NULL
           AND unixepoch() > started
           AND (?1 IS NULL OR id = ?1)
           AND (?2 IS NULL OR project = ?2)",
        params![task_id, project_name],
    )?;
    Ok(())
}

fn save(db: &Connection, t: Task, import: bool) -> Result<usize> {
    ensure!(t.notes.len() <= 50000, "Notes too long");
    if let Some(id) = t.id {
        ensure!(!import, "Invalid import");
        if db
            .query_row(
                "SELECT paused FROM project WHERE name=?",
                [&t.project],
                |r| r.get::<_, bool>(0),
            )
            .optional()?
            == Some(true)
        {
            log_running_focus(db, Some(id), None)?;
        }
        return Ok(db.execute(
            "UPDATE task SET title=?1,project=?2,notes=?3,minutes=?4,due=?5,priority=?6,
                source=CASE WHEN source='Suggestion' THEN 'Local' ELSE source END,
                decision=CASE WHEN done IS NULL THEN ?7 ELSE decision END,
                started=CASE WHEN (SELECT paused FROM project WHERE name=?2) THEN NULL ELSE started END
             WHERE id=?8",
            params![t.title.trim(),t.project,t.notes,t.minutes,t.due,t.priority,t.decision,id],
        )?);
    }
    let source = if import {
        "Google Tasks"
    } else {
        t.source.as_deref().unwrap_or("Local")
    };
    ensure!(
        !import || t.external_id.as_ref().is_some_and(|s| !s.is_empty()),
        "Missing task identifier"
    );
    Ok(db.execute("INSERT INTO task(title,project,notes,minutes,due,priority,decision,source,external_id) VALUES(?,?,?,?,?,?,?,?,?) ON CONFLICT(external_id) DO NOTHING",
        params![t.title.trim(),t.project,t.notes,t.minutes,t.due,t.priority,t.decision,source,if import {t.external_id} else {None}])?)
}

fn record(
    db: &Connection,
    day: &str,
    id: i64,
    review: Option<&str>,
    problem: Option<&str>,
    response: Option<&str>,
) -> Result<()> {
    let count=db.execute("INSERT INTO interaction(id,day,project,policy,role,kind,prompt,rationale,delivery,review,problem,response)
        SELECT ?1,?2,project,'v1','chief_of_staff',CASE WHEN decision THEN 'decision' ELSE 'action' END,title,?3,'requested',?4,?5,?6 FROM task WHERE id=?7
        ON CONFLICT(id) DO UPDATE SET review=coalesce(excluded.review,review), problem=CASE WHEN excluded.review IS NULL THEN problem ELSE excluded.problem END,response=coalesce(excluded.response,response)",
        params![format!("{day}/{id}"),day,reason_for(db,day,id)?,review,problem,response,id])?;
    ensure!(count == 1, "Unknown task");
    Ok(())
}

pub(crate) fn queue(db: &Connection, day: &str) -> Result<Vec<Value>> {
    let cap: Option<i64> = db
        .query_row("SELECT capacity FROM plan WHERE checked=?", [day], |r| {
            r.get(0)
        })
        .optional()?
        .flatten();
    rows(
        db,
        include_str!("queue.sql"),
        named_params! {":today":day,":capacity":cap},
    )
}

fn reason_for(db: &Connection, day: &str, id: i64) -> Result<String> {
    Ok(queue(db, day)?
        .iter()
        .find(|t| t["id"] == id)
        .and_then(|t| t["reason"].as_str())
        .unwrap_or_default()
        .into())
}

#[derive(Debug)]
pub struct RevisionConflict;

impl std::fmt::Display for RevisionConflict {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Plan has changed")
    }
}

impl std::error::Error for RevisionConflict {}

pub fn handle(db: &mut Connection, request: Request) -> Result<Value> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let (day,week,revision):(String,String,i64)=tx.query_row("SELECT date('now','localtime'),date('now','localtime','-6 days','weekday 1'),revision FROM plan",[],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?)))?;
    let mut added = 0;
    if !matches!(request.command, Command::Read) {
        ensure!(request.revision == Some(revision), RevisionConflict);
        tx.execute("UPDATE plan SET revision=revision+1", [])?;
    }
    match request.command {
        Command::Read => (),
        Command::Save { task } => {
            ensure!(save(&tx, task, false)? == 1, "Unknown task");
        }
        Command::Import { tasks } => {
            for t in tasks {
                added += save(&tx, t, true)?;
            }
        }
        Command::Project {
            name,
            paused,
            outcome,
            status,
            evidence,
        } => {
            ensure!(name == name.trim(), "Invalid name");
            tx.execute("INSERT INTO project(name,paused) VALUES(?,?) ON CONFLICT(name) DO UPDATE SET paused=excluded.paused",params![name,paused])?;
            let name: String =
                tx.query_row("SELECT name FROM project WHERE name=?", [name], |r| {
                    r.get(0)
                })?;
            if paused {
                log_running_focus(&tx, None, Some(&name))?;
                tx.execute("UPDATE task SET started=NULL WHERE project=?", [&name])?;
            }
            if outcome.trim().is_empty() {
                tx.execute(
                    "DELETE FROM goal WHERE week=? AND project=?",
                    params![week, name],
                )?;
            } else {
                tx.execute(
                    "INSERT OR REPLACE INTO goal VALUES(?,?,?,?,?)",
                    params![
                        week,
                        name,
                        outcome,
                        if paused { "paused" } else { &status },
                        evidence
                    ],
                )?;
            }
        }
        Command::Capacity { minutes } => {
            ensure!(
                minutes.is_none_or(|m| (1..=1440).contains(&m)),
                "Invalid time"
            );
            tx.execute(
                "UPDATE plan SET capacity=?,checked=?",
                params![minutes, day],
            )?;
        }
        Command::Rate {
            id,
            review,
            problem,
        } => {
            record(&tx, &day, id, Some(&review), problem.as_deref(), None)?;
        }
        Command::Decide { id, answer } => {
            ensure!(!answer.trim().is_empty(), "Decision required");
            log_running_focus(&tx, Some(id), None)?;
            let updated=tx.execute("UPDATE task SET answer=?,done=datetime('now','localtime'),started=NULL,deferred=NULL WHERE id=? AND decision AND done IS NULL",params![answer.trim(),id])?;
            ensure!(updated == 1, "Decision unavailable");
        }
        Command::Action { id, action } => {
            let sql = match action.as_str() {
                "start" => {
                    record(&tx, &day, id, None, None, Some("accepted"))?;
                    log_running_focus(&tx, None, None)?;
                    tx.execute("UPDATE task SET started=NULL WHERE started IS NOT NULL", [])?;
                    "UPDATE task SET started=unixepoch(),deferred=NULL WHERE id=? AND done IS NULL AND project IN (SELECT name FROM project WHERE NOT paused)"
                }
                "pause" => {
                    log_running_focus(&tx, Some(id), None)?;
                    "UPDATE task SET started=NULL WHERE id=?"
                }
                "later" => {
                    record(&tx, &day, id, None, None, Some("deferred"))?;
                    log_running_focus(&tx, Some(id), None)?;
                    "UPDATE task SET deferred=date('now','localtime','+1 day'),started=NULL WHERE id=? AND done IS NULL"
                }
                "restore" => "UPDATE task SET deferred=NULL,done=NULL WHERE id=?",
                "done" => {
                    log_running_focus(&tx, Some(id), None)?;
                    "UPDATE task SET done=datetime('now','localtime'),started=NULL,deferred=NULL WHERE id=? AND done IS NULL AND NOT decision"
                }
                "delete" => {
                    log_running_focus(&tx, Some(id), None)?;
                    "DELETE FROM task WHERE id=?"
                }
                _ => anyhow::bail!("Unknown action"),
            };
            ensure!(tx.execute(sql, [id])? == 1, "Task unavailable");
        }
    }
    let state = json!({
        "added":added,"day":day,"week":week,
        "plan":rows(&tx,"SELECT * FROM plan",[])?[0],
        "projects":rows(&tx,"SELECT p.*,g.outcome,g.status,g.evidence FROM project p LEFT JOIN goal g ON g.project=p.name AND g.week=? ORDER BY p.rowid",[&week])?,
        "tasks":queue(&tx,&day)?,
        "ratings":rows(&tx,"SELECT id,review,problem FROM interaction WHERE day=?",[&day])?,
        "reviews":rows(&tx,"SELECT * FROM manager_review ORDER BY week DESC LIMIT 12",[])?,
        "progress":rows(&tx,"SELECT * FROM weekly_progress ORDER BY week DESC LIMIT 12",[])?,
        "proposals":rows(&tx,"SELECT * FROM proposed_change WHERE week=?",[&week])?
    });
    tx.commit()?;
    Ok(state)
}

#[cfg(test)]
mod tests;
