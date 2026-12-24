use anyhow::{Result, anyhow, bail};
use mac_app_updater::{Updater, macos_app_bundle_from_exe, open_store_updates};
use serde::Deserialize;
use serde_json::{Value, json};
use std::env;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(super) enum Action {
    Check,
    Store,
    Install { version: String },
}

pub(super) fn handle(action: Action) -> Result<Value> {
    let exe = env::current_exe()?.canonicalize()?;
    let app = macos_app_bundle_from_exe(&exe)
        .ok_or_else(|| anyhow!("Open Gotham Blood.app to check for updates."))?;
    let flake = env::home_dir()
        .ok_or_else(|| anyhow!("Cannot locate your home folder."))?
        .join(".config/nix-app-store");
    let updater = Updater {
        repo: "osbyrne/gotham",
        dmg_pattern: "Gotham-Blood-{version}-macos-arm64.dmg",
        app: &app,
        flake: &flake,
    };
    match action {
        Action::Check => match updater.check(None) {
            Ok(status) => Ok(status),
            // GitHub returns 404 for a public repository with no stable releases.
            Err(e) if e.to_string().contains("curl: (22)") && e.to_string().contains("404") => {
                bail!("No public Gotham release is available to check yet.")
            }
            Err(e) => bail!("Could not check for updates. {e}"),
        },
        Action::Store => {
            if !app.starts_with("/nix/store")
                || updater.check(None).map_err(|e| anyhow!("{e}"))?["managed"] != true
            {
                bail!("This installation is not managed by Nix App Store.");
            }
            open_store_updates().map_err(|e| anyhow!("Could not open Nix App Store. {e}"))?;
            Ok(json!({"opened":true}))
        }
        Action::Install { version } => {
            // The window spawned this worker. The updater waits for the window to quit.
            // SAFETY: getppid has no arguments or preconditions.
            let pid = unsafe { libc::getppid() };
            if pid <= 1 {
                bail!("Gotham closed before the update could start.");
            }
            updater
                .check(Some((&version, pid as u32)))
                .map_err(|e| anyhow!("Could not install the update. {e}"))?;
            Ok(json!({"restart":true}))
        }
    }
}
