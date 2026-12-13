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

fn main() {
    tauri::Builder::default()
        .manage(Workspace::open().expect("Could not open Gotham workspace"))
        .invoke_handler(tauri::generate_handler![plan, local_library, github])
        .run(tauri::generate_context!())
        .expect("Could not start Gotham");
}
