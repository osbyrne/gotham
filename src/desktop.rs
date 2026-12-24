//! Private, newline-delimited transport for the Blood window. No network listener.
use anyhow::{Result, anyhow};
use gotham::{Workspace, calendar, connectors, intel, store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

#[cfg(target_os = "macos")]
mod updates;

#[derive(Deserialize)]
#[serde(tag = "api", content = "input", rename_all = "snake_case")]
enum Request {
    Intel(intel::IntelCommand),
    Plan(store::Request),
    Calendar(calendar::Request),
    Health,
    #[cfg(target_os = "macos")]
    Updates(updates::Action),
    Connectors(connectors::ConnectorCommand),
}

async fn dispatch(ws: &Workspace, line: &str) -> Result<Value> {
    match serde_json::from_str(line)? {
        Request::Intel(input) => intel::handle(ws, input),
        Request::Plan(input) => ws.plan(input).map_err(|e| anyhow!(e.message())),
        Request::Calendar(input) => ws.calendar(input).map_err(|e| anyhow!(e.message())),
        // Do not generate or transmit mobile pairing material to the window.
        Request::Health => ws.health_records(),
        #[cfg(target_os = "macos")]
        Request::Updates(action) => updates::handle(action),
        Request::Connectors(input) => match input {
            connectors::ConnectorCommand::List | connectors::ConnectorCommand::Sync { .. } => {
                connectors::handle(ws, input).await
            }
            _ => Err(anyhow!(
                "Use connector settings in Gotham to manage credentials."
            )),
        },
    }
}

#[tokio::main(flavor = "current_thread")]
pub async fn run() -> Result<()> {
    let ws = Workspace::open()?;
    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply = match dispatch(&ws, &line?).await {
            Ok(data) => json!({"data":data}),
            Err(error) => json!({"error":error.to_string()}),
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
