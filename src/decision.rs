use crate::{bucket, calendar, ontology, store};
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DecisionInput {
    pub action_type: String,
    pub args: Value,
    pub rationale: String,
    #[serde(default)]
    pub evidence_event_ids: Vec<i64>,
    pub policy_version: Option<String>,
    pub actor: Option<String>,
    pub autonomy_tier: Option<i64>,
}

pub(crate) const ACTIONS: &[(&str, i64)] = &[
    ("upsert_entity", 0),
    ("link_entities", 0),
    ("link_event_entity", 0),
    ("record_commitment", 0),
    ("ingest_event", 0),
    ("create_task", 1),
    ("defer_task", 1),
    ("complete_task", 1),
    ("resolve_commitment", 1),
    ("log_calendar", 1),
    ("delete_task", 2),
    ("external_action", 2),
];

pub(crate) const STATUSES: &[&str] = &[
    "proposed", "approved", "executed", "rejected", "undone", "failed",
];
pub(crate) const SOURCE: &str = "gotham_decision";

pub fn min_tier(action_type: &str) -> Result<i64> {
    ACTIONS
        .iter()
        .find(|(name, _)| *name == action_type)
        .map(|(_, tier)| *tier)
        .context("Unknown action type")
}

#[derive(Deserialize)]
#[serde(
    tag = "action_type",
    content = "args",
    rename_all = "snake_case",
    deny_unknown_fields
)]
enum Action {
    UpsertEntity(ontology::EntityInput),
    LinkEntities(ontology::EdgeInput),
    LinkEventEntity(ontology::EventEntityLink),
    RecordCommitment(ontology::CommitmentInput),
    IngestEvent(bucket::EventInput),
    CreateTask {
        title: String,
        project: String,
        notes: Option<String>,
        minutes: Option<i64>,
        due: Option<String>,
        #[serde(default)]
        priority: bool,
        #[serde(default)]
        decision: bool,
    },
    DeferTask {
        id: i64,
        until: Option<String>,
    },
    CompleteTask {
        id: i64,
        answer: Option<String>,
    },
    ResolveCommitment {
        id: i64,
        status: String,
        notes: Option<String>,
    },
    LogCalendar(calendar::EntryInput),
    DeleteTask {
        id: i64,
    },
    #[serde(rename = "external_action")]
    External {
        target: String,
        summary: String,
        payload: Option<Value>,
    },
}

fn parse_action(name: &str, args: &Value) -> Result<Action> {
    ensure!(args.is_object(), "Expected action arguments object");
    let action: Action = serde_json::from_value(json!({"action_type":name,"args":args}))?;
    if let Action::External {
        target, summary, ..
    } = &action
    {
        ensure!(
            !target.trim().is_empty() && !summary.trim().is_empty(),
            "Expected target and summary"
        );
    }
    Ok(action)
}

fn decisions(db: &Connection, sql: &str, params: impl rusqlite::Params) -> Result<Vec<Value>> {
    let mut rows = store::rows(db, sql, params)?;
    for item in &mut rows {
        let row = item.as_object_mut().context("Expected decision row")?;
        for key in ["args", "evidence_event_ids", "result", "undo"] {
            let encoded = row
                .remove(&format!("{key}_json"))
                .context("Missing decision column")?;
            let value = match encoded.as_str() {
                Some(text) => serde_json::from_str(text)?,
                None => Value::Null,
            };
            row.insert(key.into(), value);
        }
    }
    Ok(rows)
}

pub fn get_decision(db: &Connection, id: i64) -> Result<Option<Value>> {
    Ok(decisions(db, "SELECT * FROM decision_action WHERE id=?", [id])?.pop())
}

pub fn list_decisions(db: &Connection, status: Option<&str>, limit: i64) -> Result<Vec<Value>> {
    if let Some(status) = status {
        ensure!(STATUSES.contains(&status), "Invalid decision status");
        decisions(
            db,
            "SELECT * FROM decision_action WHERE status=? ORDER BY created_at DESC,id DESC LIMIT ?",
            params![status, limit.max(0)],
        )
    } else {
        decisions(
            db,
            "SELECT * FROM decision_action ORDER BY created_at DESC,id DESC LIMIT ?",
            [limit.max(0)],
        )
    }
}

fn finish(tx: Transaction<'_>, id: i64) -> Result<Value> {
    let row = get_decision(&tx, id)?.context("Unknown decision")?;
    bucket::ingest_internal_event(
        &tx,
        &bucket::EventInput {
            source: SOURCE.into(),
            kind: row["status"].as_str().context("Missing status")?.into(),
            external_id: Some(format!("decision:{id}")),
            occurred_at: bucket::now(),
            title: row["action_type"]
                .as_str()
                .context("Missing action type")?
                .into(),
            body: row["rationale"]
                .as_str()
                .context("Missing rationale")?
                .into(),
            payload: json!({"decision_id":id,"actor":row["actor"],"autonomy_tier":row["autonomy_tier"],
            "policy_version":row["policy_version"],"evidence_event_ids":row["evidence_event_ids"],
            "feedback":row["feedback"]}),
        },
    )?;
    tx.commit()?;
    Ok(row)
}

pub fn propose_or_execute(db: &mut Connection, input: &DecisionInput) -> Result<Value> {
    let name = input.action_type.as_str();
    let minimum = min_tier(name)?;
    let requested = input.autonomy_tier.unwrap_or(minimum);
    ensure!((0..=2).contains(&requested), "Invalid autonomy tier");
    let tier = minimum.max(requested);
    let rationale = ontology::checked_text("rationale", &input.rationale, 2000)?;
    let policy = ontology::checked_text(
        "policy version",
        input.policy_version.as_deref().unwrap_or("v1"),
        64,
    )?;
    let actor = ontology::checked_text("actor", input.actor.as_deref().unwrap_or("agent"), 64)?;
    let action = parse_action(name, &input.args)?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    for event_id in &input.evidence_event_ids {
        ensure!(
            tx.prepare_cached("SELECT 1 FROM event WHERE id=?")?
                .exists([event_id])?,
            "Unknown evidence event {event_id}"
        );
    }
    tx.execute(
        "INSERT INTO decision_action(action_type,args_json,rationale,evidence_event_ids_json,
                policy_version,actor,autonomy_tier,status) VALUES(?,?,?,?,?,?,?,'proposed')",
        params![
            name,
            input.args,
            rationale,
            serde_json::to_string(&input.evidence_event_ids)?,
            policy,
            actor,
            tier
        ],
    )?;
    let id = tx.last_insert_rowid();
    if tier < 2 {
        execute(&tx, id, action, "")?;
    }
    finish(tx, id)
}

fn require_status(db: &Connection, id: i64, status: &str) -> Result<Value> {
    let row = get_decision(db, id)?.context("Unknown decision")?;
    ensure!(row["status"] == status, "Expected a {status} decision");
    Ok(row)
}

pub fn approve(db: &mut Connection, id: i64, feedback: Option<&str>) -> Result<Value> {
    let mut tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let row = require_status(&tx, id, "proposed")?;
    let feedback = feedback.unwrap_or_default();
    let action = parse_action(
        row["action_type"].as_str().context("Missing action type")?,
        &row["args"],
    )?;
    // Roll back partial writes while retaining the failure on the original proposal.
    let savepoint = tx.savepoint()?;
    match execute(&savepoint, id, action, feedback) {
        Ok(()) => savepoint.commit()?,
        Err(error) => {
            savepoint.finish()?;
            tx.execute("UPDATE decision_action SET status='failed',result_json=?,feedback=?,decided_at=unixepoch() WHERE id=?",
                params![json!({"error":error.to_string()}),feedback,id])?;
        }
    }
    finish(tx, id)
}

pub fn reject(db: &mut Connection, id: i64, feedback: Option<&str>) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    require_status(&tx, id, "proposed")?;
    tx.execute(
        "UPDATE decision_action SET status='rejected',feedback=?,decided_at=unixepoch() WHERE id=?",
        params![feedback.unwrap_or_default(), id],
    )?;
    finish(tx, id)
}

fn snapshot(db: &Connection, table: &str, id: i64) -> Result<Value> {
    store::rows(db, &format!("SELECT * FROM {table} WHERE id=?"), [id])?
        .pop()
        .with_context(|| format!("Unknown {table} {id}"))
}

fn bump_revision(db: &Connection) -> Result<()> {
    ensure!(
        db.execute("UPDATE plan SET revision=revision+1", [])? == 1,
        "Missing plan"
    );
    Ok(())
}

fn execute(db: &Connection, decision_id: i64, action: Action, feedback: &str) -> Result<()> {
    let (result, inverse) = match action {
        Action::UpsertEntity(input) => {
            let key = ontology::canonical_key(&input.kind, &input.name);
            let before =
                store::rows(db, "SELECT * FROM entity WHERE canonical_key=?", [key])?.pop();
            let id = ontology::write_entity(db, &input, false)?;
            (
                json!({"entity_id":id}),
                json!({"before":before,"after":snapshot(db,"entity",id)?}),
            )
        }
        Action::LinkEntities(input) => {
            let id = ontology::link_entities(db, &input)?;
            (json!({"edge_id":id}), Value::Null)
        }
        Action::LinkEventEntity(input) => {
            ontology::link_event_entity(db, &input)?;
            (
                json!({"event_id":input.event_id,"entity_id":input.entity_id}),
                Value::Null,
            )
        }
        Action::RecordCommitment(input) => {
            let id = ontology::record_commitment(db, &input)?;
            (
                json!({"commitment_id":id}),
                json!({"after":snapshot(db,"commitment",id)?}),
            )
        }
        Action::IngestEvent(input) => {
            let before = store::rows(
                db,
                "SELECT * FROM event WHERE source=? AND external_id=?",
                params![input.source, input.external_id],
            )?
            .pop();
            let id = bucket::ingest_event(db, &input)?;
            (
                json!({"event_id":id}),
                json!({"before":before,"after":snapshot(db,"event",id)?}),
            )
        }
        Action::CreateTask {
            title,
            project,
            notes,
            minutes,
            due,
            priority,
            decision,
        } => {
            let notes = notes.unwrap_or_default();
            ensure!(notes.len() <= 50000, "Notes too long");
            db.execute(
                "INSERT INTO task(title,project,notes,minutes,due,priority,decision,source)
                VALUES(?,?,?,?,?,?,?,'Gotham')",
                params![
                    title.trim(),
                    project,
                    notes,
                    minutes.unwrap_or(30),
                    due,
                    priority,
                    decision
                ],
            )?;
            let id = db.last_insert_rowid();
            bump_revision(db)?;
            (
                json!({"task_id":id}),
                json!({"after":snapshot(db,"task",id)?}),
            )
        }
        Action::DeferTask { id, until } => {
            let before = snapshot(db, "task", id)?;
            let changed = db.execute("UPDATE task SET deferred=coalesce(?1,date('now','localtime','+1 day')),started=NULL
                WHERE id=?2 AND (?1 IS NULL OR date(?1,'+0 days') IS ?1)", params![until,id])?;
            ensure!(changed == 1, "Invalid deferral date");
            bump_revision(db)?;
            let after = snapshot(db, "task", id)?;
            (
                json!({"task_id":id,"deferred":after["deferred"]}),
                json!({"before":before,"after":after}),
            )
        }
        Action::CompleteTask { id, answer } => {
            let before = snapshot(db, "task", id)?;
            db.execute("UPDATE task SET done=datetime('now','localtime'),answer=coalesce(?,answer),started=NULL WHERE id=?",
                params![answer,id])?;
            bump_revision(db)?;
            let after = snapshot(db, "task", id)?;
            (
                json!({"task_id":id,"done":after["done"]}),
                json!({"before":before,"after":after}),
            )
        }
        Action::ResolveCommitment { id, status, notes } => {
            let before = snapshot(db, "commitment", id)?;
            let after = ontology::update_commitment_status(db, id, &status, notes.as_deref())?;
            (
                json!({"commitment_id":id,"status":status}),
                json!({"before":before,"after":after}),
            )
        }
        Action::LogCalendar(input) => {
            let id = calendar::insert_entry(db, input)?;
            (
                json!({"calendar_entry_id":id}),
                json!({"after":snapshot(db,"calendar_entry",id)?}),
            )
        }
        Action::DeleteTask { id } => {
            let before = snapshot(db, "task", id)?;
            db.execute("DELETE FROM task WHERE id=?", [id])?;
            bump_revision(db)?;
            (json!({"task_id":id}), json!({"before":before}))
        }
        Action::External {
            target,
            summary,
            payload,
        } => {
            let metadata = json!({"decision_id":decision_id,"target":target,"approved":true,
                "dispatch":"logged_only","dispatched":false,"has_payload":payload.is_some()});
            let event_id = bucket::ingest_internal_event(
                db,
                &bucket::EventInput {
                    source: SOURCE.into(),
                    kind: "external_action".into(),
                    external_id: Some(format!("external_action:{decision_id}")),
                    occurred_at: bucket::now(),
                    title: summary,
                    body: target,
                    payload: metadata.clone(),
                },
            )?;
            let mut result = metadata;
            result["event_id"] = json!(event_id);
            (result, json!({"event_id":event_id}))
        }
    };
    db.execute(
        "UPDATE decision_action SET status='executed',result_json=?,undo_json=?,feedback=?,
        decided_at=unixepoch(),executed_at=unixepoch() WHERE id=?",
        params![result, inverse, feedback, decision_id],
    )?;
    Ok(())
}

fn unchanged(db: &Connection, table: &str, after: &Value) -> Result<i64> {
    let id = after["id"].as_i64().context("Missing undo target")?;
    ensure!(
        snapshot(db, table, id)? == *after,
        "Cannot undo: {table} has changed"
    );
    Ok(id)
}

pub fn undo(db: &mut Connection, id: i64, feedback: Option<&str>) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let row = require_status(&tx, id, "executed")?;
    let inverse = &row["undo"];
    ensure!(!inverse.is_null(), "Decision cannot be undone");
    let before = &inverse["before"];
    let after = &inverse["after"];
    let mut feedback = feedback.unwrap_or_default().to_owned();
    match row["action_type"].as_str().context("Missing action type")? {
        "create_task" => {
            let task = unchanged(&tx, "task", after)?;
            tx.execute("DELETE FROM task WHERE id=?", [task])?;
            bump_revision(&tx)?;
        }
        "defer_task" | "complete_task" => {
            let task = unchanged(&tx, "task", after)?;
            tx.execute(
                "UPDATE task SET deferred=?1->>'$.deferred', started=?1->>'$.started',
                done=?1->>'$.done', answer=?1->>'$.answer' WHERE id=?2",
                params![before, task],
            )?;
            bump_revision(&tx)?;
        }
        "delete_task" => {
            tx.execute(
                "INSERT INTO task(id,title,project,notes,minutes,due,priority,source,external_id,
                done,deferred,decision,answer,started) SELECT
                ?1->>'$.id',?1->>'$.title',?1->>'$.project',?1->>'$.notes',?1->>'$.minutes',
                ?1->>'$.due',?1->>'$.priority',?1->>'$.source',?1->>'$.external_id',?1->>'$.done',
                ?1->>'$.deferred',?1->>'$.decision',?1->>'$.answer',?1->>'$.started'",
                [before],
            )?;
            bump_revision(&tx)?;
        }
        "resolve_commitment" => {
            let commitment = unchanged(&tx, "commitment", after)?;
            tx.execute(
                "UPDATE commitment SET status=?1->>'$.status',notes=?1->>'$.notes',
                updated_at=?1->>'$.updated_at' WHERE id=?2",
                params![before, commitment],
            )?;
        }
        "record_commitment" => {
            let commitment = unchanged(&tx, "commitment", after)?;
            tx.execute("DELETE FROM commitment WHERE id=?", [commitment])?;
        }
        "log_calendar" => {
            let entry = unchanged(&tx, "calendar_entry", after)?;
            tx.execute("DELETE FROM calendar_entry WHERE id=?", [entry])?;
        }
        "upsert_entity" => {
            let entity = unchanged(&tx, "entity", after)?;
            if before.is_null() {
                let deleted = tx.execute("DELETE FROM entity WHERE id=?1
                    AND NOT EXISTS(SELECT 1 FROM entity_edge WHERE from_entity_id=?1 OR to_entity_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM event_entity WHERE entity_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM commitment WHERE counterparty_entity_id=?1 OR project_entity_id=?1)", [entity])?;
                ensure!(deleted == 1, "Entity is now referenced");
            } else {
                tx.execute("UPDATE entity SET aliases_json=?1->>'$.aliases_json',summary=?1->>'$.summary',
                    metadata_json=?1->>'$.metadata_json',updated_at=?1->>'$.updated_at' WHERE id=?2", params![before,entity])?;
            }
        }
        "ingest_event" => {
            let event = unchanged(&tx, "event", after)?;
            if before.is_null() {
                let deleted = tx.execute("DELETE FROM event WHERE id=?1
                    AND NOT EXISTS(SELECT 1 FROM entity_edge WHERE evidence_event_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM event_entity WHERE event_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM commitment WHERE source_event_id=?1)
                    AND NOT EXISTS(SELECT 1 FROM decision_action,json_each(evidence_event_ids_json) WHERE value=?1)", [event])?;
                ensure!(deleted == 1, "Event is now referenced");
            } else {
                tx.execute(
                    "UPDATE event SET kind=?1->>'$.kind',occurred_at=?1->>'$.occurred_at',
                    ingested_at=?1->>'$.ingested_at',title=?1->>'$.title',body=?1->>'$.body',
                    payload_json=?1->>'$.payload_json' WHERE id=?2",
                    params![before, event],
                )?;
            }
        }
        "external_action" => {
            let changed = tx.execute(
                "UPDATE event SET payload_json=json_set(payload_json,'$.dispatch','cancelled',
                '$.cancelled_at',unixepoch()) WHERE id=? AND source=? AND kind='external_action'",
                params![inverse["event_id"], SOURCE],
            )?;
            ensure!(changed == 1, "Missing external action log");
            if !feedback.is_empty() {
                feedback.push('\n');
            }
            feedback.push_str("External action logged as cancelled. No external request was sent.");
        }
        _ => bail!("Decision cannot be undone"),
    }
    tx.execute(
        "UPDATE decision_action SET status='undone',feedback=? WHERE id=?",
        params![feedback, id],
    )?;
    finish(tx, id)
}

// Approval measures explicit decisions, including approvals whose execution failed.
// Undo measures successful executions. A rate with no observations is null.
pub fn policy_stats(db: &Connection) -> Result<Value> {
    let counts = "count(*) AS total,
        count(*) FILTER(WHERE status='proposed') AS proposed,
        count(*) FILTER(WHERE status='executed') AS executed,
        count(*) FILTER(WHERE status='rejected') AS rejected,
        count(*) FILTER(WHERE status='undone') AS undone,
        count(*) FILTER(WHERE status='failed') AS failed,
        count(*) FILTER(WHERE autonomy_tier=2 AND status NOT IN ('proposed','rejected')) AS approved,
        avg(status!='rejected') FILTER(WHERE autonomy_tier=2 AND status!='proposed') AS approval_rate,
        avg(status='undone') FILTER(WHERE status IN ('executed','undone')) AS undo_rate";
    let summary = store::rows(db, &format!("SELECT {counts} FROM decision_action"), [])?
        .pop()
        .context("Missing totals")?;
    let policies = store::rows(
        db,
        &format!(
            "SELECT action_type,policy_version,{counts} FROM decision_action
        GROUP BY action_type,policy_version ORDER BY action_type,policy_version"
        ),
        [],
    )?;
    let feedback = store::rows(db,"SELECT d.id,d.action_type,d.policy_version,d.status,d.feedback,e.occurred_at
        FROM decision_action d LEFT JOIN event e ON e.source='gotham_decision' AND e.external_id='decision:'||d.id
        WHERE d.status IN ('rejected','undone') AND trim(d.feedback)!=''
        ORDER BY e.occurred_at DESC,d.id DESC LIMIT 20",[])?;
    Ok(json!({"summary":summary,"by_policy":policies,"recent_feedback":feedback}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn database() -> Result<Connection> {
        store::open(Path::new(":memory:"))
    }

    fn input(name: &str, args: Value) -> DecisionInput {
        DecisionInput {
            action_type: name.into(),
            args,
            rationale: "Follow up".into(),
            ..Default::default()
        }
    }

    fn number(db: &Connection, sql: &str) -> i64 {
        db.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn audit(db: &Connection, row: &Value) -> Result<()> {
        let event = bucket::event_rows(
            db,
            "SELECT * FROM event WHERE source='gotham_decision' AND external_id=?",
            [format!("decision:{}", row["id"])],
        )?;
        assert_eq!(event.len(), 1);
        assert_eq!(event[0]["kind"], row["status"]);
        assert_eq!(event[0]["payload"]["decision_id"], row["id"]);
        assert_eq!(event[0]["payload"]["feedback"], row["feedback"]);
        Ok(())
    }

    #[test]
    fn internal_actions_link_records_and_mirror_audits() -> Result<()> {
        let mut db = database()?;
        let person = propose_or_execute(
            &mut db,
            &input("upsert_entity", json!({"kind":"person","name":"Ada"})),
        )?;
        assert_eq!(person["autonomy_tier"], 0);
        assert_eq!(person["actor"], "agent");
        assert_eq!(person["policy_version"], "v1");
        assert_eq!(person["status"], "executed");
        assert_eq!(person["result"]["entity_id"], 1);
        audit(&db, &person)?;
        let event = propose_or_execute(
            &mut db,
            &input("ingest_event", json!({"source":"journal","kind":"note"})),
        )?;
        let event_id = &event["result"]["event_id"];
        let mut claim = input(
            "record_commitment",
            json!({"statement":"Send notes","counterparty_entity_id":1,"source_event_id":event_id}),
        );
        claim.evidence_event_ids.push(event_id.as_i64().unwrap());
        let row = propose_or_execute(&mut db, &claim)?;
        assert_eq!(row["status"], "executed");
        assert_eq!(row["result"]["commitment_id"], 1);
        assert_eq!(snapshot(&db, "commitment", 1)?["statement"], "Send notes");
        audit(&db, &row)?;
        assert!(undo(&mut db, 1, None).is_err());
        assert!(undo(&mut db, 2, None).is_err());
        undo(&mut db, 3, None)?;
        assert_eq!(number(&db, "SELECT count(*) FROM commitment"), 0);
        assert!(undo(&mut db, 2, None).is_err());
        propose_or_execute(
            &mut db,
            &input("upsert_entity", json!({"kind":"project","name":"Atlas"})),
        )?;
        propose_or_execute(
            &mut db,
            &input(
                "link_entities",
                json!({"from_entity_id":1,"to_entity_id":2,"relation":"owns"}),
            ),
        )?;
        let link = propose_or_execute(
            &mut db,
            &input(
                "link_event_entity",
                json!({"event_id":event_id,"entity_id":1}),
            ),
        )?;
        assert_eq!(number(&db, "SELECT count(*) FROM entity_edge"), 1);
        assert_eq!(number(&db, "SELECT count(*) FROM event_entity"), 1);
        assert!(link["undo"].is_null());
        assert!(undo(&mut db, link["id"].as_i64().unwrap(), None).is_err());
        Ok(())
    }

    #[test]
    fn public_ingestion_cannot_overwrite_a_decision_audit() -> Result<()> {
        let mut db = database()?;
        let row = propose_or_execute(&mut db, &input("delete_task", json!({"id":1})))?;
        let forged = json!({"source":SOURCE,"kind":"executed","external_id":"decision:1"});
        let event = serde_json::from_value(forged.clone())?;
        assert!(bucket::ingest_event(&db, &event).is_err());
        assert!(bucket::ingest_batch(&mut db, &[event]).is_err());
        assert!(bucket::ingest_jsonl(&mut db, forged.to_string().as_bytes()).is_err());
        assert!(propose_or_execute(&mut db, &input("ingest_event", forged)).is_err());
        audit(&db, &row)?;
        Ok(())
    }

    #[test]
    fn internal_upserts_restore_old_values_or_remove_new_rows() -> Result<()> {
        for (name, table, mut args) in [
            (
                "upsert_entity",
                "entity",
                json!({"kind":"person","name":"Ada","summary":"Old"}),
            ),
            (
                "ingest_event",
                "event",
                json!({"kind":"note","source":"journal","external_id":"a","title":"Old"}),
            ),
        ] {
            let mut db = database()?;
            propose_or_execute(&mut db, &input(name, args.clone()))?;
            let old = snapshot(&db, table, 1)?;
            args[if table == "entity" {
                "summary"
            } else {
                "title"
            }] = json!("New");
            propose_or_execute(&mut db, &input(name, args))?;
            assert_ne!(snapshot(&db, table, 1)?, old);
            undo(&mut db, 2, None)?;
            assert_eq!(snapshot(&db, table, 1)?, old);
            undo(&mut db, 1, None)?;
            assert!(snapshot(&db, table, 1).is_err());
        }
        Ok(())
    }

    #[test]
    fn task_actions_round_trip_every_field_and_bump_revisions() -> Result<()> {
        let mut db = database()?;
        let create = input(
            "create_task",
            json!({"title":"Plan","project":"Personal","notes":"Details",
            "minutes":45,"due":"2031-02-01","priority":true,"decision":true}),
        );
        let created = propose_or_execute(&mut db, &create)?;
        assert_eq!(created["autonomy_tier"], 1);
        let id = created["result"]["task_id"].as_i64().unwrap();
        let task = snapshot(&db, "task", id)?;
        assert_eq!(task["minutes"], 45);
        assert_eq!(task["decision"], 1);
        assert_eq!(task["priority"], 1);
        undo(&mut db, 1, None)?;
        assert!(snapshot(&db, "task", id).is_err());
        assert_eq!(number(&db, "SELECT revision FROM plan"), 2);
        db.execute(
            "UPDATE task SET started=42, deferred='2025-01-02', answer='Previous' WHERE id=1",
            [],
        )?;
        let original = snapshot(&db, "task", 1)?;
        for (name, args) in [
            ("defer_task", json!({"id":1})),
            ("defer_task", json!({"id":1,"until":"2030-01-01"})),
            ("complete_task", json!({"id":1,"answer":"Yes"})),
        ] {
            let row = propose_or_execute(&mut db, &input(name, args.clone()))?;
            assert_eq!(row["status"], "executed");
            let task = snapshot(&db, "task", 1)?;
            assert!(task["started"].is_null());
            if name == "defer_task" {
                let tomorrow: String =
                    db.query_row("SELECT date('now','localtime','+1 day')", [], |r| r.get(0))?;
                assert_eq!(
                    task["deferred"],
                    args["until"].as_str().unwrap_or(&tomorrow)
                );
            } else {
                assert!(task["done"].is_string());
                assert_eq!(task["answer"], "Yes");
            }
            let undone = undo(&mut db, row["id"].as_i64().unwrap(), Some("Wrong time"))?;
            audit(&db, &undone)?;
            assert_eq!(snapshot(&db, "task", 1)?, original);
        }
        assert_eq!(number(&db, "SELECT revision FROM plan"), 8);
        Ok(())
    }

    #[test]
    fn commitment_and_calendar_undo_restore_state() -> Result<()> {
        let mut db = database()?;
        propose_or_execute(
            &mut db,
            &input(
                "record_commitment",
                json!({"statement":"Call","notes":"Original"}),
            ),
        )?;
        db.execute("UPDATE commitment SET updated_at=100", [])?;
        let original = snapshot(&db, "commitment", 1)?;
        let row = propose_or_execute(
            &mut db,
            &input(
                "resolve_commitment",
                json!({"id":1,"status":"done","notes":"Called"}),
            ),
        )?;
        assert_eq!(row["autonomy_tier"], 1);
        assert_eq!(snapshot(&db, "commitment", 1)?["notes"], "Called");
        assert_eq!(snapshot(&db, "commitment", 1)?["status"], "done");
        undo(&mut db, 2, None)?;
        assert_eq!(snapshot(&db, "commitment", 1)?, original);
        let entry = propose_or_execute(
            &mut db,
            &input(
                "log_calendar",
                json!({
                    "start_ts":100,"end_ts":200,"category":"work","title":"Meeting","project":"Personal","notes":"Call"
                }),
            ),
        )?;
        assert_eq!(entry["status"], "executed");
        assert_eq!(snapshot(&db, "calendar_entry", 1)?["notes"], "Call");
        undo(&mut db, 3, None)?;
        assert_eq!(number(&db, "SELECT count(*) FROM calendar_entry"), 0);
        assert_eq!(number(&db, "SELECT revision FROM plan"), 0);
        Ok(())
    }

    #[test]
    fn deletion_cannot_be_downgraded_and_restores_exact_id() -> Result<()> {
        let mut db = database()?;
        db.execute(
            "UPDATE task SET external_id='import:1',started=42,decision=1,answer='yes',priority=1,
            due='2031-01-01',deferred='2030-12-01',done='2029-01-01' WHERE id=1",
            [],
        )?;
        let original = snapshot(&db, "task", 1)?;
        let mut delete = input("delete_task", json!({"id":1}));
        for tier in [0, 1] {
            delete.autonomy_tier = Some(tier);
            let row = propose_or_execute(&mut db, &delete)?;
            assert_eq!(row["autonomy_tier"], 2);
            assert_eq!(row["status"], "proposed");
            assert!(row["decided_at"].is_null());
            audit(&db, &row)?;
        }
        assert_eq!(snapshot(&db, "task", 1)?, original);
        assert!(undo(&mut db, 1, None).is_err());
        let rejected = reject(&mut db, 1, Some("Keep this"))?;
        assert_eq!(rejected["feedback"], "Keep this");
        audit(&db, &rejected)?;
        assert!(approve(&mut db, 1, None).is_err());
        assert_eq!(number(&db, "SELECT revision FROM plan"), 0);
        let row = approve(&mut db, 2, Some("Duplicate"))?;
        assert_eq!(row["undo"]["before"], original);
        assert_eq!(row["status"], "executed");
        assert!(row["executed_at"].is_i64());
        audit(&db, &row)?;
        assert!(snapshot(&db, "task", 1).is_err());
        assert_eq!(number(&db, "SELECT revision FROM plan"), 1);
        assert!(approve(&mut db, 2, None).is_err());
        assert!(reject(&mut db, 2, None).is_err());
        undo(&mut db, 2, None)?;
        assert_eq!(snapshot(&db, "task", 1)?, original);
        assert_eq!(number(&db, "SELECT revision FROM plan"), 2);
        assert!(undo(&mut db, 2, None).is_err());
        Ok(())
    }

    #[test]
    fn external_approval_and_cancellation_only_log_events() -> Result<()> {
        let mut db = database()?;
        let mut action = input(
            "external_action",
            json!({"target":"mail","summary":"Send follow-up","payload":{"body":"Hi"}}),
        );
        action.autonomy_tier = Some(0);
        let row = propose_or_execute(&mut db, &action)?;
        assert_eq!(row["status"], "proposed");
        assert_eq!(row["autonomy_tier"], 2);
        assert_eq!(
            number(
                &db,
                "SELECT count(*) FROM event WHERE kind='external_action'"
            ),
            0
        );
        let approved = approve(&mut db, 1, None)?;
        assert_eq!(approved["result"]["dispatched"], false);
        audit(&db, &approved)?;
        let undone = undo(&mut db, 1, Some("Too early"))?;
        assert!(undone["feedback"].as_str().unwrap().contains("cancelled"));
        audit(&db, &undone)?;
        assert_eq!(
            number(
                &db,
                "SELECT count(*) FROM event WHERE source='gotham_decision'
            AND kind='external_action' AND payload_json->>'$.dispatch'='cancelled'"
            ),
            1
        );
        propose_or_execute(&mut db, &action)?;
        assert_eq!(reject(&mut db, 2, Some("Skip"))?["status"], "rejected");
        assert_eq!(
            number(
                &db,
                "SELECT count(*) FROM event WHERE kind='external_action'"
            ),
            1
        );
        Ok(())
    }

    #[test]
    fn invalid_inputs_and_late_errors_roll_back_all_writes() -> Result<()> {
        let mut db = database()?;
        let base = input("defer_task", json!({"id":1}));
        for invalid in [
            input("unknown", json!({})),
            input("defer_task", json!({"id":1,"until":"2031-02-29"})),
            input("complete_task", json!({})),
            input("create_task", json!({"title":"X","project":"Missing"})),
            DecisionInput {
                autonomy_tier: Some(-1),
                ..base.clone()
            },
            DecisionInput {
                autonomy_tier: Some(3),
                ..base.clone()
            },
            DecisionInput {
                actor: Some(" ".into()),
                ..base.clone()
            },
            DecisionInput {
                policy_version: Some("a".repeat(65)),
                ..base.clone()
            },
            DecisionInput {
                rationale: " ".into(),
                ..base.clone()
            },
            DecisionInput {
                rationale: "é".repeat(2001),
                ..base.clone()
            },
            DecisionInput {
                evidence_event_ids: vec![999],
                ..base.clone()
            },
        ] {
            assert!(
                propose_or_execute(&mut db, &invalid).is_err(),
                "{invalid:?}"
            );
        }
        db.execute_batch("CREATE TRIGGER stop_revision BEFORE UPDATE ON plan BEGIN SELECT RAISE(ABORT,'revision error'); END;")?;
        assert!(propose_or_execute(&mut db, &base).is_err());
        assert_eq!(number(&db, "SELECT count(*) FROM event"), 0);
        assert_eq!(number(&db, "SELECT count(*) FROM decision_action"), 0);
        let escalated = DecisionInput {
            autonomy_tier: Some(2),
            ..base
        };
        propose_or_execute(&mut db, &escalated)?;
        let failed = approve(&mut db, 1, None)?;
        assert_eq!(failed["status"], "failed");
        assert!(
            failed["result"]["error"]
                .as_str()
                .unwrap()
                .contains("revision error")
        );
        assert!(snapshot(&db, "task", 1)?["deferred"].is_null());
        assert_eq!(number(&db, "SELECT revision FROM plan"), 0);
        audit(&db, &failed)?;
        Ok(())
    }

    #[test]
    fn policy_rates_distinguish_review_execution_and_undo() -> Result<()> {
        let mut db = database()?;
        assert_eq!(policy_stats(&db)?["summary"]["total"], 0);
        let mut action = input("defer_task", json!({"id":1}));
        action.autonomy_tier = Some(2);
        for _ in 0..4 {
            assert_eq!(propose_or_execute(&mut db, &action)?["status"], "proposed");
        }
        assert_eq!(number(&db, "SELECT revision FROM plan"), 0);
        approve(&mut db, 1, None)?;
        assert!(snapshot(&db, "task", 1)?["deferred"].is_string());
        undo(&mut db, 1, Some("Today"))?;
        reject(&mut db, 2, Some("Urgent"))?;
        db.execute("DELETE FROM task WHERE id=1", [])?;
        let failed = approve(&mut db, 3, Some("Ok"))?;
        assert_eq!(failed["status"], "failed");
        assert!(failed["executed_at"].is_null());
        assert!(failed["decided_at"].is_i64());
        assert_eq!(get_decision(&db, 3)?, Some(failed));
        assert!(approve(&mut db, 3, None).is_err());
        action.policy_version = Some("v2".into());
        action.autonomy_tier = None;
        action.args = json!({"id":2});
        propose_or_execute(&mut db, &action)?;
        let stats = policy_stats(&db)?;
        let summary = &stats["summary"];
        assert_eq!(
            summary,
            &json!({"total":5,"approved":2,"proposed":1,"executed":1,
            "rejected":1,"failed":1,"undone":1,"approval_rate":2.0/3.0,"undo_rate":0.5})
        );
        assert_eq!(stats["by_policy"][0]["undo_rate"], 1.0);
        assert_eq!(stats["by_policy"][1]["total"], 1);
        assert!(stats["by_policy"][1]["approval_rate"].is_null());
        assert_eq!(stats["recent_feedback"].as_array().unwrap().len(), 2);
        assert_eq!(list_decisions(&db, Some("proposed"), 1)?[0]["id"], 4);
        assert_eq!(list_decisions(&db, None, 1)?[0]["id"], 5);
        assert!(list_decisions(&db, Some("bad"), 1).is_err());
        Ok(())
    }

    #[test]
    fn undo_never_deletes_a_later_edit() -> Result<()> {
        let mut db = database()?;
        propose_or_execute(
            &mut db,
            &input("create_task", json!({"title":"New","project":"Personal"})),
        )?;
        db.execute("UPDATE task SET title='Edited' WHERE title='New'", [])?;
        assert!(undo(&mut db, 1, None).is_err());
        assert_eq!(
            number(&db, "SELECT count(*) FROM task WHERE title='Edited'"),
            1
        );
        assert_eq!(number(&db, "SELECT revision FROM plan"), 1);
        assert_eq!(get_decision(&db, 1)?.unwrap()["status"], "executed");
        Ok(())
    }
}
