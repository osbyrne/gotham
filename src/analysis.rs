use crate::{bucket, store};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rusqlite::{Connection, OpenFlags, TransactionBehavior, params, types::ValueRef};
use serde_json::{Value, json};
use std::{fmt::Write, path::Path};

pub fn generate_brief(db: &mut Connection, period_days: i64, persist: bool) -> Result<Value> {
    ensure!((1..=365).contains(&period_days), "Expected 1 to 365 days");
    let tx = db.transaction_with_behavior(if persist {
        TransactionBehavior::Immediate
    } else {
        TransactionBehavior::Deferred
    })?;
    let end = bucket::now();
    let start = end - period_days * 86400;
    let metrics = collect_metrics(&tx, start, end)?;
    let period: String = tx.query_row(
        "SELECT datetime(?1,'unixepoch','localtime') || ' to ' || datetime(?2,'unixepoch','localtime')",
        [start, end], |r| r.get(0),
    )?;
    let title = format!(
        "Gotham brief · {period_days} day{}",
        if period_days == 1 { "" } else { "s" }
    );
    let summary = markdown(&title, &period, &metrics)?;
    let report_id = if persist {
        tx.execute(
            "INSERT INTO analysis_report(kind,period_start,period_end,title,summary_md,metrics_json)
             VALUES('brief',?,?,?,?,?)",
            params![start, end, title, summary, metrics],
        )?;
        let id = tx.last_insert_rowid();
        bucket::ingest_event(
            &tx,
            &bucket::EventInput {
                source: "gotham_analysis".into(),
                kind: "brief".into(),
                external_id: Some(format!("report:{id}")),
                occurred_at: end,
                title: title.clone(),
                body: summary.clone(),
                payload: json!({"report_id":id, "period_start":start, "period_end":end, "metrics":metrics}),
            },
        )?;
        Some(id)
    } else {
        None
    };
    tx.commit()?;
    Ok(
        json!({"report_id":report_id, "kind":"brief", "period_start":start, "period_end":end,
              "title":title, "summary_md":summary, "metrics":metrics}),
    )
}

fn collect_metrics(db: &Connection, start: i64, end: i64) -> Result<Value> {
    let range = [start, end];
    let groups = store::rows(
        db,
        "SELECT source, kind, count(*) AS count FROM event WHERE occurred_at BETWEEN ? AND ?
         GROUP BY source, kind ORDER BY count DESC, source, kind",
        range,
    )?;
    let total: i64 = groups.iter().filter_map(|row| row["count"].as_i64()).sum();
    let entities = store::rows(db,
        "SELECT e.id, e.kind, e.name, count(DISTINCT v.id) AS events
         FROM event v JOIN event_entity l ON l.event_id=v.id JOIN entity e ON e.id=l.entity_id
         WHERE v.occurred_at BETWEEN ? AND ? GROUP BY e.id ORDER BY events DESC, e.name, e.id LIMIT 10", range)?;
    let (open, overdue): (i64, i64) = db.query_row(
        "SELECT count(*), count(*) FILTER (WHERE due_at < ?) FROM commitment WHERE status='open'",
        [end],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let tasks = store::rows(db,
        "SELECT count(*) FILTER (WHERE done IS NULL) AS open,
                count(*) FILTER (WHERE done IS NULL AND due < date(?2,'unixepoch','localtime')) AS overdue,
                count(*) FILTER (WHERE unixepoch(done,'utc') BETWEEN ?1 AND ?2) AS completed
         FROM task", range)?.pop().context("Missing task counts")?;
    let projects = store::rows(
        db,
        "SELECT p.name, CASE WHEN p.paused THEN 'paused' ELSE g.status END AS status
         FROM project p LEFT JOIN goal g ON g.project=p.name
           AND g.week=date(?,'unixepoch','localtime','-6 days','weekday 1')
         WHERE p.paused OR g.status IN ('stalled','paused') ORDER BY p.name",
        [end],
    )?;
    let (focus, sleep): (i64, i64) = db.query_row(
        "SELECT coalesce(sum(min(end_ts,?2)-max(start_ts,?1)) FILTER (WHERE category='focus'),0),
                coalesce(sum(min(end_ts,?2)-max(start_ts,?1)) FILTER (WHERE category='sleep'),0)
         FROM calendar_entry WHERE start_ts < ?2 AND end_ts > ?1",
        range,
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // Imported calendar entries can mirror health sessions. Use one source per period.
    let sleep_minutes = if sleep == 0 && db.table_exists(None, "sleep_session")? {
        db.query_row(
            "SELECT coalesce(sum(min(duration_minutes*60, min(unixepoch(ended_at),?2)
                     - max(unixepoch(started_at),?1))),0)/60 FROM sleep_session
             WHERE unixepoch(started_at) < ?2 AND unixepoch(ended_at) > ?1 AND unixepoch(ended_at)>unixepoch(started_at)",
            range, |r| r.get(0))?
    } else {
        sleep / 60
    };
    let hosts = store::rows(
        db,
        "SELECT host, count(*) AS minutes FROM browser_sample WHERE minute BETWEEN ? AND ?
         GROUP BY host ORDER BY minutes DESC, host LIMIT 10",
        [start / 60, end / 60],
    )?;
    let mac = store::rows(db,
        "SELECT kind, title AS app, count(*) AS events,
            sum(max(0, min(coalesce(json_extract(payload_json,'$.end'),occurred_at),?2)-occurred_at)) AS seconds
         FROM event WHERE source='mac_activity' AND occurred_at BETWEEN ?1 AND ?2
         GROUP BY kind, title ORDER BY seconds DESC, events DESC, kind, title LIMIT 10",range)?;
    Ok(json!({
        "total_events":total, "event_counts":groups, "top_entities":entities,
        "commitments":{"open":open, "overdue":overdue}, "tasks":tasks,
        "paused_or_stalled_projects":projects, "focus_seconds":focus, "sleep_minutes":sleep_minutes,
        "top_chrome_hosts":hosts, "mac_activity":mac
    }))
}

fn markdown(title: &str, period: &str, m: &Value) -> Result<String> {
    let tasks = &m["tasks"];
    let commitments = &m["commitments"];
    let mut text = format!(
        "# {title}\n\n{period} (local time)\n\n## Work and rest\n\n\
         - Tasks open now — {} ({} overdue), {} completed during the period\n\
         - Commitments open now — {} ({} overdue)\n\
         - Focus — {} min\n- Sleep — {} min\n",
        tasks["open"],
        tasks["overdue"],
        tasks["completed"],
        commitments["open"],
        commitments["overdue"],
        m["focus_seconds"].as_i64().unwrap_or_default() / 60,
        m["sleep_minutes"]
    );
    let label = |v: &Value| v.as_str().unwrap_or_default().replace(['\n', '\r'], " ");
    for p in m["paused_or_stalled_projects"].as_array().unwrap() {
        writeln!(text, "- {} — {}", label(&p["name"]), label(&p["status"]))?;
    }
    writeln!(
        text,
        "\n## Activity\n\nTotal events — {}\n",
        m["total_events"]
    )?;
    for g in m["event_counts"].as_array().unwrap().iter().take(10) {
        writeln!(
            text,
            "- {} / {} — {}",
            label(&g["source"]),
            label(&g["kind"]),
            g["count"]
        )?;
    }
    writeln!(text, "\n## Most active entities\n")?;
    let entities = m["top_entities"].as_array().unwrap();
    if entities.is_empty() {
        writeln!(text, "No linked entities in this period.")?;
    }
    for e in entities {
        writeln!(
            text,
            "- {} ({}) — {} linked event{}",
            label(&e["name"]),
            label(&e["kind"]),
            e["events"],
            if e["events"] == 1 { "" } else { "s" }
        )?;
    }
    if let Some(host) = m["top_chrome_hosts"].get(0) {
        writeln!(
            text,
            "\n## Chrome\n\nMost visited host — {} ({} min)",
            label(&host["host"]),
            host["minutes"]
        )?;
    }
    if let Some(app) = m["mac_activity"].get(0) {
        writeln!(
            text,
            "\n## Mac activity\n\nMost recorded time — {} ({}, {} s)",
            label(&app["app"]),
            label(&app["kind"]),
            app["seconds"]
        )?;
    }
    Ok(text)
}

pub fn list_reports(db: &Connection, limit: i64) -> Result<Vec<Value>> {
    store::rows(
        db,
        "SELECT * FROM analysis_report ORDER BY created_at DESC, id DESC LIMIT ?",
        [limit.clamp(1, 100)],
    )
}

pub fn run_readonly_sql(db_path: &Path, sql: &str, limit: i64) -> Result<Value> {
    let db = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    db.execute_batch("PRAGMA query_only=ON; PRAGMA busy_timeout=3000;")?;
    query(&db, sql, limit)
}

pub fn run_readonly_sql_conn(db: &Connection, sql: &str, limit: i64) -> Result<Value> {
    let already_set: bool = db.query_row("PRAGMA query_only", [], |r| r.get(0))?;
    if already_set {
        return query(db, sql, limit);
    }
    db.execute_batch("PRAGMA query_only=ON")?;
    let result = query(db, sql, limit);
    db.execute_batch("PRAGMA query_only=OFF")?;
    result
}

// Some PRAGMAs change connection settings during prepare, and ATTACH is classified
// as readonly by SQLite. Only prepare a single result query, including in memory.
fn skip_comments(mut sql: &str) -> &str {
    loop {
        sql = sql.trim_start();
        if let Some(line) = sql.strip_prefix("--") {
            sql = line.split_once('\n').map_or("", |(_, tail)| tail);
        } else if let Some(block) = sql.strip_prefix("/*") {
            sql = block.split_once("*/").map_or("", |(_, tail)| tail);
        } else {
            return sql;
        }
    }
}

fn validate_query(sql: &str) -> Result<()> {
    let mut rest = skip_comments(sql);
    let keyword = rest
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or_default();
    ensure!(
        ["select", "with", "values"]
            .iter()
            .any(|k| keyword.eq_ignore_ascii_case(k)),
        "Expected a SELECT, WITH or VALUES query"
    );
    ensure!(!sql.contains('\0'), "Unexpected NUL in SQL");
    while let Some(i) = rest.find([';', '\'', '"', '`', '[', '-', '/']) {
        rest = &rest[i..];
        let first = rest.as_bytes()[0] as char;
        if first == ';' {
            ensure!(
                skip_comments(&rest[1..]).is_empty(),
                "Expected a single SQL query"
            );
            break;
        }
        if rest.starts_with("--") || rest.starts_with("/*") {
            rest = skip_comments(rest);
        } else if matches!(first, '-' | '/') {
            rest = &rest[1..];
        } else {
            // Doubled quote escapes are equivalent to adjacent quoted strings here.
            let close = if first == '[' { ']' } else { first };
            rest = rest[1..].split_once(close).context("Unclosed SQL quote")?.1;
        }
    }
    Ok(())
}

fn query(db: &Connection, sql: &str, limit: i64) -> Result<Value> {
    validate_query(sql)?;
    let mut stmt = db.prepare(sql)?;
    ensure!(
        stmt.readonly() && stmt.column_count() > 0,
        "Expected a read-only SQL query"
    );
    let columns: Vec<String> = stmt.column_names().map(String::from).collect();
    let mut cursor = stmt.query([])?;
    let mut rows = Vec::new();
    let mut truncated = false;
    while let Some(row) = cursor.next()? {
        if rows.len() == limit.clamp(1, 500) as usize {
            truncated = true;
            break;
        }
        let mut values = Vec::with_capacity(columns.len());
        for i in 0..columns.len() {
            values.push(match row.get_ref(i)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(n) => json!(n),
                ValueRef::Real(n) => json!(n),
                ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                ValueRef::Blob(b) => json!({"base64":STANDARD.encode(b)}),
            });
        }
        rows.push(values);
    }
    Ok(json!({"columns":columns,"rows":rows,"count":rows.len(),"truncated":truncated}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brief_reports_live_data_and_mirrors_atomically() -> Result<()> {
        let mut db = store::open(Path::new(":memory:"))?;
        db.execute_batch(
            "DELETE FROM task;
             INSERT INTO event(source,kind,title,occurred_at,payload_json) VALUES
                ('mac_activity','active','Editor',unixepoch()-60,json_object('end',unixepoch()-10)),
                ('journal','note','Update',unixepoch(),'{}'),
                ('journal','note','Old',unixepoch()-90000,'{}');
             INSERT INTO entity(kind,name,canonical_key) VALUES('person','Ada','person:ada');
             INSERT INTO event_entity(event_id,entity_id,role) VALUES(1,1,'mentions'),(1,1,'author'),(3,1,'mentions');
             INSERT INTO commitment(statement,due_at,status) VALUES
                ('Call',unixepoch()-20,'open'),('Plan',NULL,'open'),('Email',1,'done');
             INSERT INTO task(title,project,notes,minutes,source,due,done) VALUES
                ('Plan','Personal','',30,'manual','2000-01-01',NULL),
                ('Walk','Personal','',10,'manual',NULL,datetime('now','localtime'));
             UPDATE project SET paused=1 WHERE name='Essor';
             INSERT INTO goal(week,project,outcome,status)
               VALUES(date('now','localtime','-6 days','weekday 1'),'Personal','Write','stalled');
             INSERT INTO calendar_entry(category,title,start_ts,end_ts) VALUES
                ('focus','Writing',unixepoch()-1200,unixepoch()-600),
                ('sleep','Nap',unixepoch()-3600,unixepoch()-1800);
             INSERT INTO browser_sample(minute,host) VALUES(unixepoch()/60,'example.org');")?;
        for days in [-1, 0, 366] {
            assert!(generate_brief(&mut db, days, true).is_err());
        }
        let preview = generate_brief(&mut db, 1, false)?;
        assert!(preview["report_id"].is_null());
        assert!(list_reports(&db, 10)?.is_empty());
        let brief = generate_brief(&mut db, 1, true)?;
        let m = &brief["metrics"];
        assert_eq!(m["total_events"], 2);
        assert_eq!(m["event_counts"][0]["count"], 1);
        assert_eq!(m["top_entities"][0]["events"], 1);
        assert_eq!(m["commitments"], json!({"open":2,"overdue":1}));
        assert_eq!(m["tasks"], json!({"open":1,"overdue":1,"completed":1}));
        assert_eq!(m["paused_or_stalled_projects"].as_array().unwrap().len(), 2);
        assert_eq!(m["focus_seconds"], 600);
        assert_eq!(m["sleep_minutes"], 30);
        assert_eq!(m["top_chrome_hosts"][0]["host"], "example.org");
        assert_eq!(m["mac_activity"][0]["seconds"], 50);
        assert!(brief["summary_md"].as_str().unwrap().contains("Ada"));
        let saved = list_reports(&db, 0)?;
        assert_eq!(saved[0]["id"], brief["report_id"]);
        assert_eq!(saved[0]["metrics_json"], m.to_string());
        assert_eq!(
            db.query_row(
                "SELECT body FROM event WHERE source='gotham_analysis'
           AND kind='brief' AND external_id='report:1'",
                [],
                |r| r.get::<_, String>(0)
            )?,
            brief["summary_md"]
        );
        db.execute_batch(
            "CREATE TRIGGER fail BEFORE INSERT ON event BEGIN SELECT raise(ABORT,'fail'); END;",
        )?;
        assert!(generate_brief(&mut db, 1, true).is_err());
        assert_eq!(list_reports(&db, 10)?.len(), 1);
        Ok(())
    }

    #[test]
    fn time_totals_clip_to_period_and_do_not_duplicate_imported_sleep() -> Result<()> {
        let db = store::open(Path::new(":memory:"))?;
        crate::health::ensure_schema(&db)?;
        db.execute_batch(
            "INSERT INTO calendar_entry(category,title,start_ts,end_ts) VALUES
                ('focus','Writing',500,1200),('focus','Review',1900,2500);
             INSERT INTO sleep_session(external_id,started_at,ended_at,duration_minutes,mode)
             VALUES('nap',datetime(880,'unixepoch'),datetime(1600,'unixepoch'),12,'manual');",
        )?;
        let m = collect_metrics(&db, 1000, 2000)?;
        assert_eq!(m["focus_seconds"], 300);
        assert_eq!(m["sleep_minutes"], 10);
        db.execute(
            "INSERT INTO calendar_entry(category,title,start_ts,end_ts,source)
                    VALUES('sleep','Nap',880,1600,'sleep_import')",
            [],
        )?;
        assert_eq!(collect_metrics(&db, 1000, 2000)?["sleep_minutes"], 10);
        Ok(())
    }

    #[test]
    fn readonly_sql_limits_and_rejects_writes() -> Result<()> {
        let path = std::env::temp_dir().join(format!("gotham-sql-{}", uuid::Uuid::new_v4()));
        let db = store::open(&path)?;
        let rows = run_readonly_sql(&path, "WITH t(v) AS (VALUES(1),(2)) SELECT v FROM t;", 1)?;
        assert_eq!(
            rows,
            json!({"columns":["v"],"rows":[[1]],"count":1,"truncated":true})
        );
        assert_eq!(
            run_readonly_sql(&path, "-- hello\nSELECT 'a;b',NULL; /* end */", 1)?["truncated"],
            false
        );
        let many = "WITH RECURSIVE n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<501) SELECT i FROM n";
        for (limit, count) in [(0, 1), (999, 500)] {
            let result = run_readonly_sql(&path, many, limit)?;
            assert_eq!(result["count"], count);
            assert_eq!(result["truncated"], true);
        }
        for sql in [
            "",
            "-- empty",
            "INSERT INTO project(name) VALUES('X')",
            "UPDATE project SET paused=1",
            "DELETE FROM task",
            "DROP TABLE task",
            "PRAGMA user_version = 99",
            "SELECT 1; SELECT 2",
            "SELECT 1; /* x */ PRAGMA foreign_keys=OFF",
            "WITH x AS (SELECT 1) DELETE FROM task RETURNING id",
            "ATTACH ':memory:' AS other",
            "BEGIN",
            "PRAGMA query_only=OFF",
        ] {
            assert!(run_readonly_sql(&path, sql, 10).is_err(), "{sql}");
            assert!(run_readonly_sql_conn(&db, sql, 10).is_err(), "{sql}");
        }
        assert!(db.query_row("PRAGMA foreign_keys", [], |r| r.get::<_, bool>(0))?);
        db.execute("INSERT INTO project(name) VALUES('X')", [])?;
        drop(db);
        std::fs::remove_file(path)?;
        let db = Connection::open_in_memory()?;
        db.execute_batch("PRAGMA query_only=ON")?;
        assert_eq!(
            run_readonly_sql_conn(&db, "SELECT 1", 5)?["rows"],
            json!([[1]])
        );
        assert!(db.query_row("PRAGMA query_only", [], |r| r.get::<_, bool>(0))?);
        Ok(())
    }
}
