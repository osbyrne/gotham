use crate::{Workspace, bucket, decision, ontology};
use anyhow::{Context, Result, ensure};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};
use std::sync::LazyLock;

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Resolution {
    Approve,
    Reject,
    Undo,
}

#[derive(Deserialize)]
#[serde(tag = "name", content = "arguments", rename_all = "snake_case")]
pub(crate) enum Tool {
    BucketStats {},
    SearchEvents(bucket::SearchQuery),
    Timeline {
        start_ts: Option<i64>,
        end_ts: Option<i64>,
        #[serde(default)]
        sources: Vec<String>,
        limit: Option<i64>,
    },
    IngestEvent(bucket::EventInput),
    Sync {
        source: Option<String>,
        bootstrap_ontology: Option<bool>,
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
    UpsertEntity(ontology::EntityInput),
    LinkEntities(ontology::EdgeInput),
    ListCommitments {
        status: Option<String>,
        entity_id: Option<i64>,
        limit: Option<i64>,
    },
    RecordCommitment(ontology::CommitmentInput),
    ProposeDecision(decision::DecisionInput),
    ListDecisions {
        status: Option<String>,
        limit: Option<i64>,
    },
    ResolveDecision {
        id: i64,
        resolution: Resolution,
        feedback: Option<String>,
    },
    DecisionStats {},
    GenerateBrief {
        period_days: Option<i64>,
        persist: Option<bool>,
    },
}

impl Tool {
    pub(crate) fn run(self, ws: &Workspace) -> Result<Value> {
        let limit = |n: Option<i64>| n.unwrap_or(100).clamp(1, 500);
        match self {
            Self::BucketStats {} => ws.bucket_stats(),
            Self::SearchEvents(q) => Ok(json!(ws.search_bucket(&q)?)),
            Self::Timeline {
                start_ts,
                end_ts,
                sources,
                limit: n,
            } => {
                let end = end_ts.unwrap_or_else(|| bucket::now() + 1);
                let start = start_ts.unwrap_or_else(|| end.saturating_sub(7 * 86400));
                ensure!(start < end, "Timeline start must precede end");
                Ok(json!(ws.bucket_timeline(start, end, &sources, limit(n))?))
            }
            Self::IngestEvent(input) => Ok(json!({"event_id":ws.ingest_bucket_event(&input)?})),
            Self::Sync {
                source,
                bootstrap_ontology,
            } => {
                let sync = ws.sync_bucket(source.as_deref().unwrap_or("all"))?;
                let ontology = bootstrap_ontology
                    .unwrap_or(true)
                    .then(|| ws.bootstrap_ontology())
                    .transpose()?;
                Ok(json!({"sync":sync,"ontology":ontology}))
            }
            Self::QuerySql { sql, limit: n } => ws.query_readonly_sql(&sql, limit(n)),
            Self::ListEntities {
                kind,
                query,
                limit: n,
            } => Ok(json!(ws.list_entities(
                kind.as_deref(),
                query.as_deref(),
                limit(n)
            )?)),
            Self::GetEntity { id_or_name } => ws.get_entity(&id_or_name)?.context("Unknown entity"),
            Self::UpsertEntity(input) => Ok(json!({"entity_id":ws.upsert_entity(&input)?})),
            Self::LinkEntities(input) => Ok(json!({"edge_id":ws.link_entities(&input)?})),
            Self::ListCommitments {
                status,
                entity_id,
                limit: n,
            } => Ok(json!(ws.list_commitments(
                status.as_deref(),
                entity_id,
                limit(n)
            )?)),
            Self::RecordCommitment(input) => {
                Ok(json!({"commitment_id":ws.record_commitment(&input)?}))
            }
            Self::ProposeDecision(input) => ws.propose_decision(&input),
            Self::ListDecisions { status, limit: n } => {
                Ok(json!(ws.list_decisions(status.as_deref(), limit(n))?))
            }
            Self::ResolveDecision {
                id,
                resolution,
                feedback,
            } => match resolution {
                Resolution::Approve => ws.approve_decision(id, feedback.as_deref()),
                Resolution::Reject => ws.reject_decision(id, feedback.as_deref()),
                Resolution::Undo => ws.undo_decision(id, feedback.as_deref()),
            },
            Self::DecisionStats {} => ws.decision_stats(),
            Self::GenerateBrief {
                period_days,
                persist,
            } => ws.generate_brief(period_days.unwrap_or(7), persist.unwrap_or(false)),
        }
    }
}

static TOOLS: LazyLock<Vec<Value>> = LazyLock::new(|| {
    let string = json!({"type":"string"});
    let integer = json!({"type":"integer"});
    let strings = json!({"type":"array","items":string});
    let timestamp = json!({"type":"integer","description":"Unix seconds"});
    let limit = json!({"type":"integer","minimum":1,"maximum":500});
    let confidence = json!({"type":"number","minimum":0,"maximum":1});
    let kind = json!({"type":"string","enum":["person","project","organization","topic","place","account","tool","other"]});
    let tool = |name: &str, description: &str, properties: Value, required: &[&str]| {
        json!({
            "name":format!("gotham_{name}"),"description":description,
            "inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false}
        })
    };
    vec![
        tool(
            "bucket_stats",
            "Count local events by source and kind and show their time range.",
            json!({}),
            &[],
        ),
        tool(
            "search_events",
            "Search event text with optional filters. The end time is exclusive.",
            json!({
                "query":string,"source":string,"kind":string,"start_ts":timestamp,"end_ts":timestamp,"limit":limit
            }),
            &[],
        ),
        tool(
            "timeline",
            "List events in chronological order, excluding the end time. Defaults to the past seven days.",
            json!({
                "start_ts":timestamp,"end_ts":timestamp,"sources":strings,"limit":limit
            }),
            &[],
        ),
        tool(
            "ingest_event",
            "Store an event, updating a matching source and external ID if supplied.",
            json!({
                "source":string,"kind":string,"external_id":string,"occurred_at":timestamp,"title":string,"body":string,"payload":{}
            }),
            &["source", "kind"],
        ),
        tool(
            "sync",
            "Import source data into local events and optionally build entity links. GitHub requires an explicit selection.",
            json!({
                "source":{"type":"string","enum":["all","all+github","tasks","calendar","browser","health","activity","library","github"],"default":"all"},
                "bootstrap_ontology":{"type":"boolean","default":true}
            }),
            &[],
        ),
        tool(
            "query_sql",
            "Run one read-only SQLite SELECT, WITH or VALUES query. Returns ordered columns and row arrays, up to 500 rows.",
            json!({
                "sql":string,"limit":limit
            }),
            &["sql"],
        ),
        tool(
            "list_entities",
            "Find entities by kind or text in names, aliases and summaries.",
            json!({
                "kind":kind,"query":string,"limit":limit
            }),
            &[],
        ),
        tool(
            "get_entity",
            "Look up one entity by ID, name or alias.",
            json!({"id_or_name":string}),
            &["id_or_name"],
        ),
        tool(
            "upsert_entity",
            "Create or update an entity and its aliases.",
            json!({
                "kind":kind,"name":string,"aliases":strings,"summary":string,"metadata":{"type":"object"}
            }),
            &["kind", "name"],
        ),
        tool(
            "link_entities",
            "Record a directed relationship with optional supporting evidence.",
            json!({
                "from_entity_id":integer,"to_entity_id":integer,"relation":string,"confidence":confidence,
                "evidence_event_id":integer,"notes":string
            }),
            &["from_entity_id", "to_entity_id", "relation"],
        ),
        tool(
            "list_commitments",
            "List commitments by status, counterparty or project, earliest due first.",
            json!({
                "status":{"type":"string","enum":["open","done","cancelled","expired"]},"entity_id":integer,"limit":limit
            }),
            &[],
        ),
        tool(
            "record_commitment",
            "Record an open commitment with optional due date, parties and source event.",
            json!({
                "statement":string,"direction":{"type":"string","enum":["outbound","inbound","mutual"],"default":"outbound"},
                "counterparty_entity_id":integer,"project_entity_id":integer,"due_at":timestamp,"confidence":confidence,
                "source_event_id":integer,"notes":string
            }),
            &["statement"],
        ),
        tool(
            "propose_decision",
            "Run internal and reversible actions immediately. Tier 2, delete_task and external_action require approval. External actions are logged only.",
            json!({
                "action_type":{"type":"string","enum":decision::ACTIONS.iter().map(|(name,_)| name).collect::<Vec<_>>()},
                "args":{"type":"object"},"rationale":{"type":"string","minLength":1,"maxLength":2000},
                "evidence_event_ids":{"type":"array","items":integer},
                "policy_version":string,"actor":string,
                "autonomy_tier":{"type":"integer","enum":[0,1,2],"description":"Can raise the minimum tier. Set 2 to require approval."}
            }),
            &["action_type", "args", "rationale"],
        ),
        tool(
            "list_decisions",
            "List recent decisions with their results and available undo information.",
            json!({"status":{"type":"string","enum":decision::STATUSES},"limit":limit}),
            &[],
        ),
        tool(
            "resolve_decision",
            "Approve and execute a proposal, reject it, or undo a reversible execution. Check status for execution failures.",
            json!({"id":integer,"resolution":{"type":"string","enum":["approve","reject","undo"]},"feedback":string}),
            &["id", "resolution"],
        ),
        tool(
            "decision_stats",
            "Show approval rates for reviewed proposals, undo rates for executions, and recent feedback by policy.",
            json!({}),
            &[],
        ),
        tool(
            "generate_brief",
            "Summarize local activity, work, rest and commitments. Persist to save a searchable report.",
            json!({
                "period_days":{"type":"integer","minimum":1,"maximum":365,"default":7},"persist":{"type":"boolean","default":false}
            }),
            &[],
        ),
    ]
});

fn parse_call(params: &Value) -> Result<Tool> {
    let name = params["name"].as_str().context("Expected tool name")?;
    let definition = TOOLS
        .iter()
        .find(|t| t["name"] == name)
        .context("Unknown tool")?;
    let args = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));
    let properties = &definition["inputSchema"]["properties"];
    for (key, value) in args.as_object().context("Expected arguments object")? {
        let schema = properties
            .get(key)
            .with_context(|| format!("Unknown argument {key}"))?;
        let valid = match schema["type"].as_str() {
            Some("object") => value.is_object(),
            Some(_) => !value.is_null(),
            None => true,
        };
        ensure!(valid, "Invalid argument {key}");
        if let Some(choices) = schema["enum"].as_array() {
            ensure!(choices.contains(value), "Invalid argument {key}");
        }
    }
    Ok(serde_json::from_value(
        json!({"name":name.trim_start_matches("gotham_"),"arguments":args}),
    )?)
}

fn error(id: Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

pub fn handle_message(workspace: &Workspace, msg: Value) -> Option<Value> {
    if msg["jsonrpc"] != "2.0"
        || !msg["method"].is_string()
        || !matches!(msg["id"], Value::Null | Value::Number(_) | Value::String(_))
    {
        return Some(error(Value::Null, -32600, "Invalid request"));
    }
    // Notifications never invoke tools or produce responses.
    let id = msg.get("id")?.clone();
    let params = &msg["params"];
    if msg.get("params").is_some() && !params.is_object() {
        return Some(error(id, -32602, "Expected params object"));
    }
    let result = match msg["method"].as_str()? {
        "initialize" => {
            let version = match params["protocolVersion"].as_str() {
                Some("2025-03-26") => "2025-03-26",
                _ => "2024-11-05",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{}},
                "serverInfo":{"name":"gotham","version":env!("CARGO_PKG_VERSION")}})
        }
        "notifications/initialized" => return None,
        "ping" => json!({}),
        "tools/list" => json!({"tools":&*TOOLS}),
        "tools/call" => {
            let tool = match parse_call(params) {
                Ok(tool) => tool,
                Err(e) => return Some(error(id, -32602, &e.to_string())),
            };
            let (is_error, text) = match tool.run(workspace) {
                Ok(value) => (false, format!("{value:#}")),
                Err(e) => (true, format!("{e:#}")),
            };
            json!({"content":[{"type":"text","text":text}],"isError":is_error})
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn serve(workspace: &Workspace, reader: impl BufRead, mut writer: impl Write) -> Result<()> {
    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let response = match serde_json::from_str(&line) {
            Ok(msg) => handle_message(workspace, msg),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        };
        if let Some(response) = response {
            writeln!(writer, "{response}")?;
            writer.flush()?;
        }
    }
    Ok(())
}

pub fn serve_stdio(workspace: &Workspace) -> Result<()> {
    serve(workspace, io::stdin().lock(), io::stdout().lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(ws: &Workspace, method: &str, params: Value) -> Value {
        let reply = handle_message(
            ws,
            json!({"jsonrpc":"2.0","id":"abc","method":method,"params":params}),
        )
        .unwrap();
        assert_eq!(reply["id"], "abc");
        assert_eq!(reply["jsonrpc"], "2.0");
        reply
    }

    fn call(ws: &Workspace, name: &str, args: Value) -> Value {
        let reply = request(
            ws,
            "tools/call",
            json!({"name":format!("gotham_{name}"),"arguments":args}),
        );
        assert_eq!(reply["result"]["isError"], false, "{reply}");
        let content = &reply["result"]["content"][0];
        assert_eq!(content["type"], "text");
        serde_json::from_str(content["text"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn handshake_and_all_tools() -> Result<()> {
        let ws = crate::test_workspace()?;
        for version in ["2024-11-05", "2025-03-26"] {
            let init = request(&ws, "initialize", json!({"protocolVersion":version}));
            assert_eq!(init["result"]["protocolVersion"], version);
            assert_eq!(init["result"]["serverInfo"]["name"], "gotham");
            assert_eq!(init["result"]["capabilities"], json!({"tools":{}}));
        }
        assert!(
            handle_message(
                &ws,
                json!({"jsonrpc":"2.0","method":"notifications/initialized"})
            )
            .is_none()
        );
        let reply = request(&ws, "tools/list", json!({}));
        let tools = reply["result"]["tools"].as_array().unwrap();
        assert_eq!(tools.len(), 17);
        assert!(
            tools.iter().all(|t| t["inputSchema"]["type"] == "object"
                && t["inputSchema"]["properties"].is_object())
        );
        let event = call(
            &ws,
            "ingest_event",
            json!({"source":"journal","kind":"note","title":"Meeting with Ada"}),
        );
        assert_eq!(
            call(&ws, "search_events", json!({"query":"Ada"}))[0]["id"],
            event["event_id"]
        );
        assert_eq!(
            call(&ws, "timeline", json!({"sources":["journal"]}))[0]["id"],
            event["event_id"]
        );
        let person = call(&ws, "upsert_entity", json!({"kind":"person","name":"Ada"}));
        let project = call(
            &ws,
            "upsert_entity",
            json!({"kind":"project","name":"Notes"}),
        );
        assert_eq!(
            call(&ws, "list_entities", json!({"kind":"person"}))[0]["name"],
            "Ada"
        );
        call(
            &ws,
            "link_entities",
            json!({"from_entity_id":person["entity_id"],"to_entity_id":project["entity_id"],"relation":"owns"}),
        );
        let detail = call(&ws, "get_entity", json!({"id_or_name":"Ada"}));
        assert_eq!(detail["outgoing_edges"][0]["to_name"], "Notes");
        let commitment = call(
            &ws,
            "record_commitment",
            json!({"statement":"Send notes","counterparty_entity_id":person["entity_id"]}),
        );
        assert_eq!(
            call(&ws, "list_commitments", json!({"status":"open"}))[0]["id"],
            commitment["commitment_id"]
        );
        assert_eq!(
            call(
                &ws,
                "query_sql",
                json!({"sql":"SELECT count(*) FROM event"})
            )["rows"],
            json!([[1]])
        );
        let denied = request(
            &ws,
            "tools/call",
            json!({"name":"gotham_query_sql","arguments":{"sql":"DELETE FROM event"}}),
        );
        assert_eq!(denied["result"]["isError"], true);
        assert_eq!(call(&ws, "bucket_stats", json!({}))["total"], 1);
        assert_eq!(
            call(&ws, "generate_brief", json!({"persist":true}))["metrics"]["total_events"],
            1
        );
        assert!(call(&ws, "sync", json!({"source":"tasks"}))["ontology"].is_object());
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn decision_tools_share_proposals_and_feedback() -> Result<()> {
        let ws = crate::test_workspace()?;
        let proposal = json!({"action_type":"delete_task","args":{"id":1},"rationale":"Duplicate",
            "autonomy_tier":0,"policy_version":"pilot","actor":"tester","evidence_event_ids":[]});
        let row = call(&ws, "propose_decision", proposal.clone());
        assert_eq!(row["autonomy_tier"], 2);
        assert_eq!(
            call(
                &ws,
                "list_decisions",
                json!({"status":"proposed","limit":1})
            )[0],
            row
        );
        for (resolution, status) in [("approve", "executed"), ("undo", "undone")] {
            assert_eq!(
                call(
                    &ws,
                    "resolve_decision",
                    json!({"id":row["id"],"resolution":resolution})
                )["status"],
                status
            );
        }
        let row = call(&ws, "propose_decision", proposal);
        assert_eq!(
            call(
                &ws,
                "resolve_decision",
                json!({"id":row["id"],"resolution":"reject","feedback":"Keep"})
            )["feedback"],
            "Keep"
        );
        let stats = call(&ws, "decision_stats", json!({}));
        assert_eq!(stats["by_policy"][0]["policy_version"], "pilot");
        assert_eq!(stats["summary"]["approval_rate"], 0.5);
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn errors_and_stdio_framing() -> Result<()> {
        let ws = crate::test_workspace()?;
        for p in [
            json!({"name":"unknown"}),
            json!({"name":"gotham_propose_decision","arguments":{"action_type":"delete_task","args":{"id":1},"rationale":"test","autonomy_tier":-1}}),
            json!({"name":"gotham_resolve_decision","arguments":{"id":1,"resolution":"execute"}}),
            json!({"name":"gotham_ingest_event","arguments":{}}),
            json!({"name":"gotham_query_sql","arguments":{"sql":1}}),
            json!({"name":"gotham_sync","arguments":{"typo":1}}),
        ] {
            assert_eq!(request(&ws, "tools/call", p)["error"]["code"], -32602);
        }
        let input = br#"
bad json
{"jsonrpc":"2.0","method":"notifications/initialized"}
{"jsonrpc":"2.0","method":"ping","id":0}
{"jsonrpc":"2.0","method":"tools/call","params":{"name":"gotham_bucket_stats"},"id":1}
"#;
        let mut output = Vec::new();
        serve(&ws, &input[..], &mut output)?;
        let responses = String::from_utf8(output)?
            .lines()
            .map(serde_json::from_str::<Value>)
            .collect::<Result<Vec<_>, _>>()?;
        assert_eq!(responses.len(), 3);
        assert_eq!(responses[0]["error"]["code"], -32700);
        assert_eq!(responses[1]["result"], json!({}));
        assert_eq!(responses[2]["result"]["isError"], false);
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }
}
