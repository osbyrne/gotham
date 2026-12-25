//! Private, newline-delimited transport for the Blood window, plus optional local desktop services.
use anyhow::{Result, anyhow};
use gotham::{Workspace, calendar, connectors, intel, store};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

mod activity;
#[cfg(target_os = "macos")]
mod updates;

#[derive(Deserialize)]
#[serde(tag = "api", content = "input", rename_all = "snake_case")]
enum Request {
    Intel(intel::IntelCommand),
    Plan(store::Request),
    Calendar(calendar::Request),
    Health,
    Activity(activity::Action),
    #[cfg(target_os = "macos")]
    Updates(updates::Action),
    Connectors(connectors::ConnectorCommand),
}

async fn dispatch(
    ws: &Workspace,
    recorder: &mut Option<activity::Recorder>,
    line: &str,
) -> Result<Value> {
    match serde_json::from_str(line)? {
        Request::Intel(input) => intel::handle(ws, input),
        Request::Plan(input) => ws.plan(input).map_err(|e| anyhow!(e.message())),
        Request::Calendar(input) => ws.calendar(input).map_err(|e| anyhow!(e.message())),
        // Do not generate or transmit mobile pairing material unless requested via mobile services.
        Request::Health => ws.health_records(),
        Request::Activity(action) => {
            if recorder.is_none() {
                *recorder = Some(activity::Recorder::open_workspace(ws, false)?);
            }
            recorder
                .as_mut()
                .ok_or_else(|| anyhow!("Activity storage unavailable"))?
                .handle(ws, action)
        }
        #[cfg(target_os = "macos")]
        Request::Updates(action) => updates::handle(action),
        Request::Connectors(input) => {
            let result = connectors::handle(ws, input).await?;
            #[cfg(target_os = "macos")]
            if let Some(url) = result.get("authorize_url").and_then(Value::as_str) {
                let status = std::process::Command::new("/usr/bin/open")
                    .arg(url)
                    .status()
                    .map_err(|error| anyhow!("Could not open the browser: {error}"))?;
                if !status.success() {
                    return Err(anyhow!("Could not open the browser for authorization."));
                }
                let mut opened = result;
                opened["browser_opened"] = Value::Bool(true);
                return Ok(opened);
            }
            Ok(result)
        }
    }
}

#[tokio::main(flavor = "current_thread")]
pub async fn run(args: &[String]) -> Result<()> {
    let ws = Workspace::open()?;
    let services = args.iter().any(|a| a == "--services");
    let start_capture = args.iter().any(|a| a == "--capture");

    let _lock = if services {
        #[cfg(unix)]
        let lock_file = {
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::File::options()
                .create(true)
                .append(true)
                .mode(0o600)
                .open(ws.activity_path().with_extension("lock"))
                .ok()
        };
        #[cfg(not(unix))]
        let lock_file = std::fs::File::options()
            .create(true)
            .append(true)
            .open(ws.activity_path().with_extension("lock"))
            .ok();

        match lock_file {
            Some(file) if file.try_lock().is_ok() => {
                // Start the Chrome extension bridge (127.0.0.1:4782), mobile LAN endpoint (4784),
                // and local OAuth callback listener.
                gotham::browser::desktop(ws.clone());
                Some(file)
            }
            Some(_) => {
                eprintln!(
                    "Another Gotham instance already owns this workspace's extension bridge and recorder."
                );
                None
            }
            None => None,
        }
    } else {
        None
    };

    let mut recorder = if services || start_capture {
        activity::Recorder::open_workspace(&ws, start_capture).ok()
    } else {
        None
    };

    let mut out = io::stdout().lock();
    for line in io::stdin().lock().lines() {
        let reply = match dispatch(&ws, &mut recorder, &line?).await {
            Ok(data) => json!({"data": data}),
            Err(error) => json!({"error": error.to_string()}),
        };
        writeln!(out, "{reply}")?;
        out.flush()?;
    }
    Ok(())
}
