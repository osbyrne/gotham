use crate::{Workspace, bucket};
use anyhow::Result;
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
        limit: Option<i64>,
    },
    Brief {
        period_days: Option<i64>,
        persist: Option<bool>,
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
            "commitments": workspace.list_commitments(Some("open"), None, 25)?,
            "entities": workspace.list_entities(None, None, 25)?,
            "reports": workspace.list_reports(5)?,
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
            limit,
        } => {
            let events = workspace.search_bucket(&bucket::SearchQuery {
                query,
                source,
                kind,
                limit,
                ..Default::default()
            })?;
            Ok(json!({ "events": events }))
        }
        IntelCommand::Brief {
            period_days,
            persist,
        } => workspace.generate_brief(period_days.unwrap_or(7), persist.unwrap_or(true)),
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
}
