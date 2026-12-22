use crate::{
    Workspace, bucket, decision,
    mcp::{self, Resolution, Tool},
    ontology, store,
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::io::{self, BufRead};

const HELP: &str = "Usage
  gotham [serve]
  gotham sync [source] [--no-ontology]
  gotham ingest --jsonl
  gotham ingest --source <s> --kind <k> [--title <t>] [--body <b>] [--external-id <id>] [--occurred-at <unix>] [--payload <json>]
  gotham search <query> [--source <s>] [--kind <k>] [--start <unix>] [--end <unix>] [--limit <n>]
  gotham timeline [--days <n> | --start <unix>] [--end <unix>] [--source <s>]... [--limit <n>]
  gotham stats
  gotham sql <query> [--limit <n>]
  gotham entity list [--kind <k>] [--query <q>] [--limit <n>]
  gotham entity get <id-or-name>
  gotham entity upsert --kind <k> --name <n> [--alias <a>]... [--summary <s>]
  gotham entity bootstrap
  gotham commitment list [--status <s>] [--entity <id>] [--limit <n>]
  gotham commitment add --statement <s> [--direction <d>] [--counterparty <id>] [--project <id>] [--due <unix>] [--notes <n>]
  gotham commitment status <id> <open|done|cancelled|expired> [--notes <n>]
  gotham decision list [--status <s>] [--limit <n>]
  gotham decision propose --action <type> --args <json> --rationale <text> [--tier <0|1|2>] [--evidence <id,id>] [--policy <v>] [--actor <a>]
  gotham decision approve <id> [--feedback <text>]
  gotham decision reject <id> [--feedback <text>]
  gotham decision undo <id> [--feedback <text>]
  gotham decision stats
  gotham brief [--days <1-365>] [--save] [--json]
  gotham mcp
  gotham help | -h | --help

Tier 0 and 1 actions run immediately. Tier 2 requires approval. External actions are logged only.
Times are Unix seconds. Search and timeline exclude the end time.
Timeline and brief default to seven days. SQL defaults to 100 rows, maximum 500.
Sync sources include all (default), tasks, calendar, browser, health, activity, library, github and all+github.";

struct Args(Vec<String>);

impl Args {
    fn positional(&mut self, label: &str) -> Result<String> {
        ensure!(
            self.0.first().is_some_and(|s| !s.starts_with("--")),
            "Expected {label}"
        );
        Ok(self.0.remove(0))
    }

    fn flag(&mut self, name: &str) -> bool {
        if let Some(i) = self.0.iter().position(|v| v == name) {
            self.0.remove(i);
            true
        } else {
            false
        }
    }

    fn option(&mut self, name: &str) -> Result<Option<String>> {
        let Some(i) = self.0.iter().position(|v| v == name) else {
            return Ok(None);
        };
        self.0.remove(i);
        ensure!(
            self.0.get(i).is_some_and(|s| !s.starts_with("--")),
            "Missing value for {name}"
        );
        Ok(Some(self.0.remove(i)))
    }

    fn required(&mut self, name: &str) -> Result<String> {
        self.option(name)?
            .with_context(|| format!("Missing {name}"))
    }

    fn number(&mut self, name: &str) -> Result<Option<i64>> {
        self.option(name)?
            .map(|s| s.parse())
            .transpose()
            .with_context(|| format!("Expected an integer for {name}"))
    }

    fn many(&mut self, name: &str) -> Result<Vec<String>> {
        let mut values = Vec::new();
        while let Some(value) = self.option(name)? {
            values.push(value);
        }
        Ok(values)
    }
}

enum Command {
    Tool(Tool),
    JsonLines,
    Bootstrap,
    Status(i64, String, Option<String>),
}

impl Command {
    fn execute(self, ws: &Workspace, reader: impl BufRead) -> Result<Value> {
        match self {
            Self::Tool(tool) => tool.run(ws),
            Self::JsonLines => {
                Ok(json!({"ingested":bucket::ingest_jsonl(&mut store::open(&ws.db)?,reader)?}))
            }
            Self::Bootstrap => Ok(json!(ws.bootstrap_ontology()?)),
            Self::Status(id, status, notes) => {
                ws.update_commitment_status(id, &status, notes.as_deref())
            }
        }
    }
}

fn parse(args: Vec<String>) -> Result<(Command, bool)> {
    let mut a = Args(args);
    let mut markdown = false;
    let cmd = match a.positional("command")?.as_str() {
        "stats" => Command::Tool(Tool::BucketStats {}),
        "sync" => {
            let skip = a.flag("--no-ontology");
            let source = if a.0.is_empty() {
                None
            } else {
                Some(a.positional("sync source")?)
            };
            Command::Tool(Tool::Sync {
                source,
                bootstrap_ontology: Some(!skip),
            })
        }
        "ingest" if a.flag("--jsonl") => Command::JsonLines,
        "ingest" => Command::Tool(Tool::IngestEvent(bucket::EventInput {
            source: a.required("--source")?,
            kind: a.required("--kind")?,
            title: a.option("--title")?.unwrap_or_default(),
            body: a.option("--body")?.unwrap_or_default(),
            external_id: a.option("--external-id")?,
            occurred_at: a.number("--occurred-at")?.unwrap_or_else(bucket::now),
            payload: a
                .option("--payload")?
                .map(|s| serde_json::from_str(&s))
                .transpose()
                .context("Invalid JSON payload")?
                .unwrap_or_else(|| json!({})),
        })),
        "search" => Command::Tool(Tool::SearchEvents(bucket::SearchQuery {
            query: Some(a.positional("search query")?),
            source: a.option("--source")?,
            kind: a.option("--kind")?,
            start_ts: a.number("--start")?,
            end_ts: a.number("--end")?,
            limit: a.number("--limit")?,
        })),
        "timeline" => {
            let end = a.number("--end")?.unwrap_or_else(|| bucket::now() + 1);
            let mut start = a.number("--start")?;
            if let Some(days) = a.number("--days")? {
                ensure!(start.is_none(), "Use either --days or --start");
                ensure!(days > 0, "Expected a positive number of days");
                start = Some(
                    days.checked_mul(86400)
                        .and_then(|seconds| end.checked_sub(seconds))
                        .context("Timeline range too large")?,
                );
            }
            Command::Tool(Tool::Timeline {
                start_ts: start,
                end_ts: Some(end),
                sources: a.many("--source")?,
                limit: a.number("--limit")?,
            })
        }
        "sql" => Command::Tool(Tool::QuerySql {
            sql: a.positional("SQL query")?,
            limit: a.number("--limit")?,
        }),
        "entity" => match a.positional("entity command")?.as_str() {
            "list" => Command::Tool(Tool::ListEntities {
                kind: a.option("--kind")?,
                query: a.option("--query")?,
                limit: a.number("--limit")?,
            }),
            "get" => Command::Tool(Tool::GetEntity {
                id_or_name: a.positional("entity ID or name")?,
            }),
            "upsert" => Command::Tool(Tool::UpsertEntity(ontology::EntityInput {
                kind: a.required("--kind")?,
                name: a.required("--name")?,
                aliases: a.many("--alias")?,
                summary: a.option("--summary")?,
                metadata: None,
            })),
            "bootstrap" => Command::Bootstrap,
            other => bail!("Unknown entity command {other}"),
        },
        "commitment" => match a.positional("commitment command")?.as_str() {
            "list" => Command::Tool(Tool::ListCommitments {
                status: a.option("--status")?,
                entity_id: a.number("--entity")?,
                limit: a.number("--limit")?,
            }),
            "add" => Command::Tool(Tool::RecordCommitment(ontology::CommitmentInput {
                statement: a.required("--statement")?,
                direction: a.option("--direction")?,
                counterparty_entity_id: a.number("--counterparty")?,
                project_entity_id: a.number("--project")?,
                due_at: a.number("--due")?,
                notes: a.option("--notes")?,
                ..Default::default()
            })),
            "status" => Command::Status(
                a.positional("commitment ID")?.parse()?,
                a.positional("status")?,
                a.option("--notes")?,
            ),
            other => bail!("Unknown commitment command {other}"),
        },
        "decision" => Command::Tool(match a.positional("decision command")?.as_str() {
            "list" => Tool::ListDecisions {
                status: a.option("--status")?,
                limit: a.number("--limit")?,
            },
            "stats" => Tool::DecisionStats {},
            "propose" => {
                let evidence_event_ids = a
                    .option("--evidence")?
                    .map(|s| {
                        s.split(',')
                            .map(|id| id.trim().parse())
                            .collect::<Result<Vec<i64>, _>>()
                    })
                    .transpose()
                    .context("Expected comma-separated evidence IDs")?
                    .unwrap_or_default();
                Tool::ProposeDecision(decision::DecisionInput {
                    action_type: a.required("--action")?,
                    args: serde_json::from_str(&a.required("--args")?)
                        .context("Invalid JSON arguments")?,
                    rationale: a.required("--rationale")?,
                    evidence_event_ids,
                    policy_version: a.option("--policy")?,
                    actor: a.option("--actor")?,
                    autonomy_tier: a.number("--tier")?,
                })
            }
            op @ ("approve" | "reject" | "undo") => Tool::ResolveDecision {
                id: a.positional("decision ID")?.parse()?,
                resolution: match op {
                    "approve" => Resolution::Approve,
                    "reject" => Resolution::Reject,
                    _ => Resolution::Undo,
                },
                feedback: a.option("--feedback")?,
            },
            other => bail!("Unknown decision command {other}"),
        }),
        "brief" => {
            markdown = !a.flag("--json");
            Command::Tool(Tool::GenerateBrief {
                period_days: a.number("--days")?,
                persist: Some(a.flag("--save")),
            })
        }
        other => bail!("Unknown command {other}. Run gotham help for usage."),
    };
    if let Some(extra) = a.0.first() {
        bail!("Unexpected or repeated argument {extra}");
    }
    Ok((cmd, markdown))
}

pub fn run(args: Vec<String>) -> Result<()> {
    match args.as_slice() {
        [cmd] if matches!(cmd.as_str(), "help" | "-h" | "--help") => println!("{HELP}"),
        [cmd] if cmd == "mcp" => return mcp::serve_stdio(&Workspace::open()?),
        _ => {
            let (command, markdown) = parse(args)?;
            let result = command.execute(&Workspace::open()?, io::stdin().lock())?;
            if markdown {
                print!(
                    "{}",
                    result["summary_md"].as_str().context("Missing brief")?
                );
            } else {
                println!("{result:#}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn reject_invalid_options_before_dispatch() {
        for line in [
            "stats --extra",
            "brief --days abc",
            "ingest --jsonl --kind event",
            "ingest --source log",
            "ingest --kind event --source log --payload oops",
            "search",
            "timeline --days 1 --start 2",
            "timeline --days 9223372036854775807",
            "entity upsert --kind person --name",
            "commitment list --limit 1 --limit 10",
            "sync tasks extra",
            "brief --save --save",
            "decision approve",
            "decision undo nope",
            "decision propose --action delete_task --args bad --rationale test",
            "decision propose --action delete_task --args {} --rationale test --evidence 1,",
            "decision execute 1",
        ] {
            assert!(parse(args(line)).is_err(), "{line}");
        }
        assert!(parse(args("brief")).unwrap().1);
        assert!(!parse(args("brief --json")).unwrap().1);
    }

    #[test]
    fn decision_commands() -> Result<()> {
        let ws = crate::test_workspace()?;
        let run = |line: &str| parse(args(line))?.0.execute(&ws, io::empty());
        run("ingest --kind note --source diary")?;
        run("ingest --kind note --source journal")?;
        let command = r#"decision propose --action defer_task --args {"id":1} --rationale Busy --tier 2 --policy test --actor me --evidence 1,2"#;
        let row = run(command)?;
        assert_eq!(row["evidence_event_ids"], json!([1, 2]));
        assert_eq!(row["actor"], "me");
        assert_eq!(row["policy_version"], "test");
        assert_eq!(run("decision list --status proposed --limit 1")?[0], row);
        assert_eq!(
            run("decision approve 1 --feedback Yes")?["status"],
            "executed"
        );
        assert_eq!(
            run("decision undo 1 --feedback Early")?["feedback"],
            "Early"
        );
        run(command)?;
        assert_eq!(
            run("decision reject 2 --feedback No")?["status"],
            "rejected"
        );
        assert_eq!(run("decision stats")?["summary"]["total"], 2);
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }

    #[test]
    fn commands_share_workspace_state() -> Result<()> {
        let ws = crate::test_workspace()?;
        let run = |line: &str| -> Result<Value> {
            let input = br#"{"source":"log","kind":"entry","occurred_at":123}"#;
            parse(args(line))?.0.execute(&ws, &input[..])
        };
        assert_eq!(run("ingest --jsonl")?["ingested"], 1);
        run("ingest --kind note --source diary --title Spot --occurred-at 124 --payload [1]")?;
        assert_eq!(run("stats")?["total"], 2);
        assert_eq!(
            run("search Spot --source diary --kind note --start 124 --end 125")?[0]["payload"],
            json!([1])
        );
        assert_eq!(
            run("timeline --end 125 --days 1 --source log --source diary")?
                .as_array()
                .unwrap()
                .len(),
            2
        );
        assert_eq!(
            parse(vec!["sql".into(), "SELECT count(*) FROM event".into()])?
                .0
                .execute(&ws, io::empty())?["rows"],
            json!([[2]])
        );
        run("entity upsert --kind person --name Ada --alias A --alias B --summary Writer")?;
        assert_eq!(run("entity get B")?["entity"]["name"], "Ada");
        assert_eq!(run("entity list --query Writer")?[0]["name"], "Ada");
        run("commitment add --statement Call --counterparty 1 --due 150")?;
        assert_eq!(
            run("commitment list --entity 1 --status open")?[0]["statement"],
            "Call"
        );
        assert_eq!(
            run("commitment status 1 done --notes Called")?["status"],
            "done"
        );
        assert!(run("sync tasks --no-ontology")?["ontology"].is_null());
        run("entity bootstrap")?;
        assert!(run("brief --days 2")?["report_id"].is_null());
        assert_eq!(run("brief --save --json")?["report_id"], 1);
        std::fs::remove_dir_all(ws.home)?;
        Ok(())
    }
}
