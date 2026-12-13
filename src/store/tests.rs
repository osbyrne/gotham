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
