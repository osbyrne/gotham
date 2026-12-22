use crate::{Workspace, bucket, decision, ontology, store};
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum IntelCommand {
    Overview,
    Sync {
        source: Option<String>,
        bootstrap_ontology: Option<bool>,
    },
    Search {
        query: Option<String>,
        source: Option<String>,
        kind: Option<String>,
        start_ts: Option<i64>,
        end_ts: Option<i64>,
        limit: Option<i64>,
    },
    GetEvents {
        ids: Vec<i64>,
    },
    QuerySql {
        sql: String,
        limit: Option<i64>,
    },
    ListEntities {
        kind: Option<String>,
        query: Option<String>,
        limit: Option<i64>,
    },
    GetEntity {
        id_or_name: String,
    },
    UpsertEntity {
        kind: String,
        name: String,
        #[serde(default)]
        aliases: Vec<String>,
        summary: Option<String>,
        metadata: Option<Value>,
    },
    LinkEntities {
        from_entity_id: i64,
        to_entity_id: i64,
        relation: String,
        confidence: Option<f64>,
        evidence_event_id: Option<i64>,
        notes: Option<String>,
    },
    RecordCommitment {
        statement: String,
        direction: Option<String>,
        counterparty_entity_id: Option<i64>,
        project_entity_id: Option<i64>,
        due_at: Option<i64>,
        notes: Option<String>,
    },
    Brief {
        period_days: Option<i64>,
        persist: Option<bool>,
    },
    ProposeDecision {
        action_type: String,
        args: Value,
        rationale: String,
        #[serde(default)]
        evidence_event_ids: Vec<i64>,
        autonomy_tier: Option<i64>,
    },
    ApproveDecision {
        id: i64,
        feedback: Option<String>,
    },
    RejectDecision {
        id: i64,
        feedback: Option<String>,
    },
    UndoDecision {
        id: i64,
        feedback: Option<String>,
    },
    UpdateCommitment {
        id: i64,
        status: String,
        notes: Option<String>,
    },
}

pub fn handle(workspace: &Workspace, cmd: IntelCommand) -> Result<Value> {
    match cmd {
        IntelCommand::Overview => Ok(json!({
            "stats": workspace.bucket_stats()?,
            "proposed": workspace.list_decisions(Some("proposed"), 50)?,
            "recent_decisions": workspace.list_decisions(None, 30)?,
            "decision_stats": workspace.decision_stats()?,
            "commitments": workspace.list_commitments(Some("open"), None, 50)?,
            "entities": workspace.list_entities(None, None, 100)?,
            "reports": workspace.list_reports(10)?,
        })),
        IntelCommand::Sync {
            source,
            bootstrap_ontology,
        } => {
            let sync = workspace.sync_bucket(source.as_deref().unwrap_or("all"))?;
            let ontology = (bootstrap_ontology != Some(false))
                .then(|| workspace.bootstrap_ontology())
                .transpose()?;
            Ok(json!({ "sync": sync, "ontology": ontology }))
        }
        IntelCommand::Search {
            query,
            source,
            kind,
            start_ts,
            end_ts,
            limit,
        } => {
            let events = workspace.search_bucket(&bucket::SearchQuery {
                query,
                source,
                kind,
                start_ts,
                end_ts,
                limit,
            })?;
            Ok(json!({ "events": events }))
        }
        IntelCommand::GetEvents { ids } => {
            if ids.is_empty() {
                return Ok(json!({ "events": [] }));
            }
            let db = store::open(&workspace.db)?;
            let ids_json = serde_json::to_string(&ids)?;
            let events = bucket::event_rows(
                &db,
                "SELECT * FROM event WHERE id IN (SELECT value FROM json_each(?1)) ORDER BY occurred_at DESC, id DESC",
                [ids_json],
            )?;
            Ok(json!({ "events": events }))
        }
        IntelCommand::QuerySql { sql, limit } => {
            workspace.query_readonly_sql(&sql, limit.unwrap_or(100))
        }
        IntelCommand::ListEntities { kind, query, limit } => Ok(json!({
            "entities": workspace.list_entities(kind.as_deref(), query.as_deref(), limit.unwrap_or(100))?
        })),
        IntelCommand::GetEntity { id_or_name } => workspace
            .get_entity(&id_or_name)?
            .context("Unknown entity"),
        IntelCommand::UpsertEntity {
            kind,
            name,
            aliases,
            summary,
            metadata,
        } => {
            let id = workspace.upsert_entity(&ontology::EntityInput {
                kind,
                name,
                aliases,
                summary,
                metadata,
            })?;
            workspace
                .get_entity(&id.to_string())?
                .context("Entity not found after upsert")
        }
        IntelCommand::LinkEntities {
            from_entity_id,
            to_entity_id,
            relation,
            confidence,
            evidence_event_id,
            notes,
        } => {
            let edge_id = workspace.link_entities(&ontology::EdgeInput {
                from_entity_id,
                to_entity_id,
                relation,
                confidence,
                evidence_event_id,
                notes,
            })?;
            Ok(json!({
                "edge_id": edge_id,
                "dossier": workspace.get_entity(&from_entity_id.to_string())?,
            }))
        }
        IntelCommand::RecordCommitment {
            statement,
            direction,
            counterparty_entity_id,
            project_entity_id,
            due_at,
            notes,
        } => {
            let id = workspace.record_commitment(&ontology::CommitmentInput {
                statement,
                direction,
                counterparty_entity_id,
                project_entity_id,
                due_at,
                notes,
                ..Default::default()
            })?;
            Ok(json!({ "commitment_id": id }))
        }
        IntelCommand::Brief {
            period_days,
            persist,
        } => workspace.generate_brief(period_days.unwrap_or(7), persist.unwrap_or(true)),
        IntelCommand::ProposeDecision {
            action_type,
            args,
            rationale,
            evidence_event_ids,
            autonomy_tier,
        } => workspace.propose_decision(&decision::DecisionInput {
            action_type,
            args,
            rationale,
            evidence_event_ids,
            autonomy_tier,
            actor: Some("user".into()),
            policy_version: Some("v1".into()),
        }),
        IntelCommand::ApproveDecision { id, feedback } => {
            workspace.approve_decision(id, feedback.as_deref())
        }
        IntelCommand::RejectDecision { id, feedback } => {
            workspace.reject_decision(id, feedback.as_deref())
        }
        IntelCommand::UndoDecision { id, feedback } => {
            workspace.undo_decision(id, feedback.as_deref())
        }
        IntelCommand::UpdateCommitment { id, status, notes } => {
            workspace.update_commitment_status(id, &status, notes.as_deref())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decision::DecisionInput, ontology::CommitmentInput};

    fn run(workspace: &Workspace, input: Value) -> Result<Value> {
        handle(workspace, serde_json::from_value(input)?)
    }

    #[test]
    fn sync_bootstraps_ontology_by_default_and_search_filters_events() -> Result<()> {
        let ws = crate::test_workspace()?;
        let sync = run(
            &ws,
            json!({"op":"sync","source":"tasks","bootstrap_ontology":false}),
        )?;
        assert_eq!(sync["sync"][0]["source"], "tasks");
        assert!(sync["sync"][0]["error"].is_null());
        assert!(sync["ontology"].is_null());
        assert!(ws.list_entities(None, None, 25)?.is_empty());

        let sync = run(&ws, json!({"op":"sync"}))?;
        assert_eq!(sync["sync"].as_array().unwrap().len(), 6);
        assert!(sync["ontology"]["entities_upserted"].as_u64().unwrap() > 0);

        for source in ["journal", "notes"] {
            ws.ingest_bucket_event(&serde_json::from_value(
                json!({"source":source,"kind":"note","title":"Research","body":"Read the draft"}),
            )?)?;
        }
        let events = run(
            &ws,
            json!({"op":"search","query":"draft","source":"journal","kind":"note","limit":1}),
        )?;
        assert_eq!(events["events"].as_array().unwrap().len(), 1);
        assert_eq!(events["events"][0]["title"], "Research");
        assert_eq!(events["events"][0]["source"], "journal");
        assert_eq!(
            run(&ws, json!({"op":"search","query":"draft","kind":"meeting"}))?["events"],
            json!([])
        );
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn overview_includes_open_commitments_and_persisted_briefs() -> Result<()> {
        let ws = crate::test_workspace()?;
        ws.bootstrap_ontology()?;
        let open = ws.record_commitment(&CommitmentInput {
            statement: "Send notes".into(),
            ..Default::default()
        })?;
        let closed = ws.record_commitment(&CommitmentInput {
            statement: "Review draft".into(),
            ..Default::default()
        })?;
        let updated = run(
            &ws,
            json!({"op":"update_commitment","id":closed,"status":"done","notes":"Reviewed"}),
        )?;
        assert_eq!(updated["status"], "done");
        assert_eq!(updated["notes"], "Reviewed");

        let preview = run(&ws, json!({"op":"brief","period_days":2,"persist":false}))?;
        assert_eq!(preview["title"], "Gotham brief · 2 days");
        assert!(preview["report_id"].is_null());
        assert!(ws.list_reports(5)?.is_empty());
        let brief = run(&ws, json!({"op":"brief"}))?;
        assert_eq!(brief["title"], "Gotham brief · 7 days");

        let overview = run(&ws, json!({"op":"overview"}))?;
        assert_eq!(overview["stats"]["total"], 1);
        assert_eq!(overview["proposed"], json!([]));
        assert_eq!(overview["recent_decisions"], json!([]));
        assert_eq!(overview["decision_stats"]["summary"]["total"], 0);
        assert_eq!(overview["commitments"].as_array().unwrap().len(), 1);
        assert_eq!(overview["commitments"][0]["id"], open);
        assert!(!overview["entities"].as_array().unwrap().is_empty());
        assert_eq!(overview["reports"].as_array().unwrap().len(), 1);
        assert_eq!(overview["reports"][0]["id"], brief["report_id"]);
        assert_eq!(overview["reports"][0]["summary_md"], brief["summary_md"]);
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn approve_undo_and_reject_share_plan_and_audit_state() -> Result<()> {
        let ws = crate::test_workspace()?;
        let plan = || {
            ws.plan(serde_json::from_value(json!({"op":"read"})).unwrap())
                .unwrap()
        };
        let before = plan();
        let proposal = DecisionInput {
            action_type: "create_task".into(),
            args: json!({"title":"Send the agenda","project":"Personal","minutes":15}),
            rationale: "Prepare for the meeting".into(),
            autonomy_tier: Some(2),
            ..Default::default()
        };
        let approved_id = ws.propose_decision(&proposal)?["id"].clone();
        let rejected_id = ws.propose_decision(&proposal)?["id"].clone();
        let overview = run(&ws, json!({"op":"overview"}))?;
        assert_eq!(overview["proposed"].as_array().unwrap().len(), 2);

        let approved = run(
            &ws,
            json!({"op":"approve_decision","id":approved_id,"feedback":"Go ahead"}),
        )?;
        assert_eq!(approved["status"], "executed");
        assert_eq!(approved["feedback"], "Go ahead");
        assert!(
            plan()["tasks"]
                .as_array()
                .unwrap()
                .iter()
                .any(|task| task["id"] == approved["result"]["task_id"]
                    && task["title"] == "Send the agenda")
        );
        let undone = run(&ws, json!({"op":"undo_decision","id":approved_id}))?;
        assert_eq!(undone["status"], "undone");
        let rejected = run(
            &ws,
            json!({"op":"reject_decision","id":rejected_id,"feedback":"Already sent"}),
        )?;
        assert_eq!(rejected["status"], "rejected");
        assert_eq!(rejected["feedback"], "Already sent");
        assert_eq!(plan()["tasks"], before["tasks"]);
        assert!(run(&ws, json!({"op":"approve_decision","id":rejected_id})).is_err());

        let overview = run(&ws, json!({"op":"overview"}))?;
        assert_eq!(overview["proposed"], json!([]));
        assert_eq!(overview["recent_decisions"], json!([rejected, undone]));
        assert_eq!(overview["decision_stats"]["summary"]["undone"], 1);
        assert_eq!(overview["decision_stats"]["summary"]["rejected"], 1);
        assert_eq!(
            plan()["plan"]["revision"],
            before["plan"]["revision"].as_i64().unwrap() + 2
        );
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn ontology_dossier_sql_and_event_lookup_work_through_intel() -> Result<()> {
        let ws = crate::test_workspace()?;
        let ev1 = ws.ingest_bucket_event(&serde_json::from_value(
            json!({"source":"gmail","kind":"email","title":"Contract review","body":"Alice approved"}),
        )?)?;
        let alice = run(
            &ws,
            json!({"op":"upsert_entity","kind":"person","name":"Alice","aliases":["alice@acme.io"],"summary":"VP Ops"}),
        )?;
        let alice_id = alice["entity"]["id"].as_i64().unwrap();
        let acme = run(
            &ws,
            json!({"op":"upsert_entity","kind":"organization","name":"Acme"}),
        )?;
        let acme_id = acme["entity"]["id"].as_i64().unwrap();
        let linked = run(
            &ws,
            json!({"op":"link_entities","from_entity_id":alice_id,"to_entity_id":acme_id,"relation":"works_at","evidence_event_id":ev1}),
        )?;
        assert_eq!(linked["dossier"]["outgoing_edges"][0]["to_name"], "Acme");

        let events = run(&ws, json!({"op":"get_events","ids":[ev1]}))?;
        assert_eq!(events["events"].as_array().unwrap().len(), 1);
        assert_eq!(events["events"][0]["title"], "Contract review");

        let sql = run(
            &ws,
            json!({"op":"query_sql","sql":"SELECT count(*) AS n FROM entity"}),
        )?;
        assert_eq!(sql["rows"][0][0], 2);

        let comm = run(
            &ws,
            json!({"op":"record_commitment","statement":"Send countersigned PDF","direction":"outbound","counterparty_entity_id":alice_id}),
        )?;
        assert!(comm["commitment_id"].as_i64().is_some());

        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }
}
