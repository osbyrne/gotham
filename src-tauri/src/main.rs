use gotham::{Workspace, library, store};
use serde_json::Value;
use tauri::State;

#[tauri::command(async)]
fn plan(workspace: State<'_, Workspace>, input: store::Request) -> Result<Value, &'static str> {
    workspace.plan(input).map_err(|error| error.message())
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
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .manage(activity::init(&workspace).expect("Could not open activity database"))
        .setup(|app| {
            activity::setup(app)?;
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
            local_library,
            github,
            activity::activity
        ]);
    #[cfg(not(target_os = "macos"))]
    let builder = builder.invoke_handler(tauri::generate_handler![plan, local_library, github]);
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
