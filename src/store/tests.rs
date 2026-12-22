use super::*;

fn database() -> Connection {
    open(Path::new(":memory:")).unwrap()
}

fn run(db: &mut Connection, mut command: Value) -> Result<Value> {
    command["revision"] = db
        .query_row("SELECT revision FROM plan", [], |r| r.get::<_, i64>(0))?
        .into();
    handle(db, serde_json::from_value(command)?)
}

fn task(title: &str) -> Value {
    json!({"title":title,"minutes":20,"notes":"","project":"Essor"})
}

#[test]
fn ranking_respects_capacity_priority_deadlines_and_focus() -> Result<()> {
    let mut db = database();
    let state = run(&mut db, json!({"op":"capacity","minutes":15}))?;
    assert_eq!(state["tasks"][0]["project"], "Helion");
    let mut entry = task("Record evidence");
    entry["priority"] = true.into();
    let state = run(&mut db, json!({"op":"save","task":entry}))?;
    assert_eq!(state["tasks"][0]["title"], "Record evidence");
    let mut urgent = task("Call back");
    urgent["due"] = state["day"].clone();
    let state = run(&mut db, json!({"op":"save","task":urgent}))?;
    assert_eq!(state["tasks"][0]["title"], "Call back");
    let state = run(&mut db, json!({"op":"action","action":"start","id":2}))?;
    assert_eq!(state["tasks"][0]["id"], 2);
    let state = run(&mut db, json!({"op":"action","action":"later","id":2}))?;
    assert_eq!(state["tasks"][0]["title"], "Call back");
    assert_eq!(
        state["tasks"].as_array().unwrap().last().unwrap()["later"],
        1
    );
    Ok(())
}

#[test]
fn imports_are_atomic_and_repeated_ids_preserve_local_edits() -> Result<()> {
    let mut t = task("External");
    t["external_id"] = "google/demo".into();
    let mut db = database();
    assert!(
        run(
            &mut db,
            json!({"op":"import","tasks":[t,task("Missing id")]})
        )
        .is_err()
    );
    let result = run(&mut db, json!({"op":"import","tasks":[t,t]}))?;
    assert_eq!(result["added"], 1);
    let mut edited = task("Edited");
    edited["id"] = result["tasks"][0]["id"].clone();
    run(&mut db, json!({"op":"save","task":edited}))?;
    let result = run(&mut db, json!({"op":"import","tasks":[t]}))?;
    assert_eq!(result["added"], 0);
    assert_eq!(result["tasks"][0]["title"], "Edited");
    Ok(())
}

#[test]
fn outcome_requires_evidence_and_pausing_stops_focus() -> Result<()> {
    let mut db = database();
    let mut project = json!({"op":"project","name":"Helion","outcome":"Workload","status":"advanced","evidence":"","paused":false});
    assert!(run(&mut db, project.clone()).is_err());
    project["evidence"] = "Sample received".into();
    let state = run(&mut db, project.clone())?;
    assert_eq!(state["progress"][0]["moving"], 1);
    run(&mut db, json!({"op":"action","id":2,"action":"start"}))?;
    project["paused"] = true.into();
    let state = run(&mut db, project)?;
    assert_eq!(state["progress"][0]["active"], 0);
    assert!(
        state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t["started"].is_null())
    );
    assert!(run(&mut db, json!({"op":"action","id":2,"action":"start"})).is_err());
    Ok(())
}

#[test]
fn feedback_does_not_follow_acceptance_and_can_be_corrected() -> Result<()> {
    let mut db = database();
    run(
        &mut db,
        json!({"op":"rate","id":1,"review":"unhelpful","problem":"timing"}),
    )?;
    let state = run(&mut db, json!({"op":"action","id":1,"action":"start"}))?;
    assert_eq!(state["reviews"][0]["unhelpful"], 1);
    assert_eq!(state["reviews"][0]["responses"], 1);
    let state = run(&mut db, json!({"op":"rate","id":1,"review":"helpful"}))?;
    assert_eq!(state["reviews"][0]["reviewed"], 1);
    assert_eq!(state["reviews"][0]["helpful"], 1);
    assert!(state["ratings"][0]["problem"].is_null());
    Ok(())
}

#[test]
fn decisions_require_a_record_and_stale_tabs_cannot_overwrite_it() -> Result<()> {
    let mut db = database();
    let mut t = task("Which design?");
    t["decision"] = true.into();
    let result = run(&mut db, json!({"op":"save","task":t}))?;
    let id = &result["tasks"][0]["id"];
    assert!(run(&mut db, json!({"op":"action","action":"done","id":id})).is_err());
    let state = run(
        &mut db,
        json!({"op":"decide","answer":"A, clearer on mobile","id":id}),
    )?;
    assert!(
        state["tasks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|t| t["answer"] == "A, clearer on mobile" && t["done"].is_string())
    );
    let old =
        serde_json::from_value(json!({"op":"action","action":"delete","id":id,"revision":1}))?;
    assert!(handle(&mut db, old).unwrap_err().is::<RevisionConflict>());
    Ok(())
}

#[test]
fn migrates_v1_database_and_logs_focus_sessions() -> Result<()> {
    let dir = std::env::temp_dir().join(format!("gotham-migrate-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir)?;
    let db_path = dir.join("gotham.sqlite");
    {
        let db = Connection::open(&db_path)?;
        db.execute_batch("PRAGMA foreign_keys=ON;")?;
        db.execute_batch(include_str!("../metrics.sql"))?;
        db.execute_batch(include_str!("../schema.sql"))?;
        assert_eq!(
            db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
            1
        );
    }
    let mut db = open(&db_path)?;
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
        7
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name IN (
                'calendar_entry','browser_sample','event','event_fts','sync_state',
                'entity','entity_edge','event_entity','commitment','analysis_report','decision_action','oauth_connection'
            )",
            [],
            |r| r.get::<_, i64>(0)
        )?,
        12
    );

    let backdate = |db: &Connection, id: i64| -> Result<()> {
        db.execute(
            "UPDATE task SET started=unixepoch()-600 WHERE id=?",
            [id],
        )?;
        Ok(())
    };

    // Pause logs focus
    run(&mut db, json!({"op":"action","action":"start","id":1}))?;
    backdate(&db, 1)?;
    run(&mut db, json!({"op":"action","action":"pause","id":1}))?;

    // Switching focus logs previous task
    run(&mut db, json!({"op":"action","action":"start","id":1}))?;
    backdate(&db, 1)?;
    run(&mut db, json!({"op":"action","action":"start","id":2}))?;

    // Completing logs focus
    backdate(&db, 2)?;
    run(&mut db, json!({"op":"action","action":"done","id":2}))?;

    // Deferring logs focus
    run(&mut db, json!({"op":"action","action":"start","id":3}))?;
    backdate(&db, 3)?;
    run(&mut db, json!({"op":"action","action":"later","id":3}))?;

    // Deciding logs focus
    let mut dec = task("Decide now");
    dec["decision"] = true.into();
    let state = run(&mut db, json!({"op":"save","task":dec}))?;
    let dec_id = state["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["title"] == "Decide now")
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    run(&mut db, json!({"op":"action","action":"start","id":dec_id}))?;
    backdate(&db, dec_id)?;
    run(
        &mut db,
        json!({"op":"decide","id":dec_id,"answer":"Proceed"}),
    )?;

    // Project pause logs focus
    run(&mut db, json!({"op":"action","action":"start","id":4}))?;
    backdate(&db, 4)?;
    run(
        &mut db,
        json!({"op":"project","name":"UTXOwear","paused":true,"outcome":"","status":"unknown","evidence":""}),
    )?;

    // Deleting a running focus task logs focus
    run(&mut db, json!({"op":"action","action":"start","id":1}))?;
    backdate(&db, 1)?;
    run(&mut db, json!({"op":"action","action":"delete","id":1}))?;

    let logged: Vec<(String, String)> = db
        .prepare("SELECT category, source FROM calendar_entry ORDER BY id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<std::result::Result<_, _>>()?;
    assert_eq!(logged.len(), 7);
    assert!(logged.iter().all(|(c, s)| c == "focus" && s == "focus"));

    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
