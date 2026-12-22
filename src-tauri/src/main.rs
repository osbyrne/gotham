use gotham::{Workspace, calendar as gotham_calendar, health as gotham_health, library, store};
use serde_json::Value;
use tauri::State;

#[tauri::command(async)]
fn plan(workspace: State<'_, Workspace>, input: store::Request) -> Result<Value, &'static str> {
    workspace.plan(input).map_err(|error| error.message())
}

#[tauri::command(async)]
fn health(
    workspace: State<'_, Workspace>,
    input: gotham_health::LocalHealthCommand,
) -> Result<Value, String> {
    if let gotham_health::LocalHealthCommand::ReanalyzeMeal { id } = &input {
        workspace
            .reset_meal_for_analysis(*id)
            .map_err(|e| e.to_string())?;
        let ws = workspace.inner().clone();
        let meal_id = *id;
        tauri::async_runtime::spawn(async move {
            gotham_health::spawn_meal_analysis(ws, meal_id);
        });
        return workspace.health_summary().map_err(|e| e.to_string());
    }
    gotham_health::handle_local_health(workspace.inner(), input).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn intel(
    workspace: State<'_, Workspace>,
    input: gotham::intel::IntelCommand,
) -> Result<Value, String> {
    gotham::intel::handle(workspace.inner(), input).map_err(|error| error.to_string())
}

#[tauri::command(async)]
async fn connectors(
    workspace: State<'_, Workspace>,
    input: gotham::connectors::ConnectorCommand,
) -> Result<Value, String> {
    let result = gotham::connectors::handle(workspace.inner(), input)
        .await
        .map_err(|error| error.to_string())?;
    #[cfg(target_os = "macos")]
    if let Some(url) = result.get("authorize_url").and_then(Value::as_str) {
        let status = std::process::Command::new("/usr/bin/open")
            .arg(url)
            .status()
            .map_err(|error| format!("Could not open the browser: {error}"))?;
        if !status.success() {
            return Err("Could not open the browser for authorization.".into());
        }
        let mut opened = result;
        opened["browser_opened"] = Value::Bool(true);
        return Ok(opened);
    }
    Ok(result)
}

#[tauri::command(async)]
fn meal_photo(workspace: State<'_, Workspace>, id: i64) -> Result<Value, String> {
    workspace.meal_photo_data_url(id).map_err(|e| e.to_string())
}

#[tauri::command(async)]
fn calendar(
    workspace: State<'_, Workspace>,
    input: gotham_calendar::Request,
) -> Result<Value, &'static str> {
    workspace.calendar(input).map_err(|error| error.message())
}

#[tauri::command(async)]
fn local_library(workspace: State<'_, Workspace>) -> Value {
    library::local(&workspace.home)
}

#[tauri::command(async)]
fn github() -> Result<Value, &'static str> {
    library::github().map_err(|_| "GitHub unavailable. Check your gh login.")
}

#[cfg(target_os = "macos")]
mod activity;

fn main() {
    let workspace = Workspace::open().expect("Could not open Gotham workspace");
    #[cfg(target_os = "macos")]
    let _lock = {
        use std::os::unix::fs::OpenOptionsExt;
        let file = std::fs::File::options()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(workspace.activity_path().with_extension("lock"))
            .expect("Could not open recorder lock");
        if let Err(error) = file.try_lock() {
            eprintln!(
                "Cannot start another Gotham recorder for this workspace ({error}). Use a separate GOTHAM_DATA for development."
            );
            return;
        }
        file
    };
    gotham::browser::desktop(workspace.clone());
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(activity::init(&workspace).expect("Could not open activity database"))
        .setup(|app| {
            use tauri::Manager;
            activity::setup(app)?;
            if std::env::args().any(|a| a == "--background")
                && let Some(window) = app.get_webview_window("main")
            {
                window.hide()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event
                && window.hide().is_ok()
            {
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            plan,
            calendar,
            health,
            intel,
            connectors,
            meal_photo,
            local_library,
            github,
            activity::activity,
            activity::accessibility_settings
        ]);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.invoke_handler(tauri::generate_handler![
        plan,
        calendar,
        health,
        intel,
        connectors,
        meal_photo,
        local_library,
        github
    ]);
    builder
        .manage(workspace)
        .build(tauri::generate_context!())
        .expect("Could not start Gotham")
        .run(|_app, _event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _event {
                activity::show(_app);
            }
        });
}
