//! Native Rust desktop frontend: a single-binary Rune app styled with the OpenCode design
//! language, calling the workspace backend directly in process (no stdio worker hop).

mod calendar;
mod dossier;
mod events;
mod health;
mod inbox;
mod macos;
mod ontology;
mod panes;
mod plan;
mod services;
mod settings;
mod shell;
mod sql;
pub mod state;
mod widgets;

#[cfg(test)]
mod tests;

use anyhow::Result;
use gotham::Workspace;

/// Runs the desktop app: opens the workspace, optionally starts the local desktop services
/// (Chrome extension bridge, mobile LAN endpoint, OAuth callback listener) and enters the loop.
pub fn run(args: &[String]) -> Result<()> {
    let ws = Workspace::open()?;
    let services = args.iter().any(|a| a == "--services");
    let capture = args.iter().any(|a| a == "--capture");
    if services {
        crate::desktop::start_services(&ws);
    }
    shell::launch(ws, services, capture)
}
