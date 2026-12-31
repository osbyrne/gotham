use anyhow::{Result, anyhow, bail};
use serde::Deserialize;
use serde_json::{Value, json};
use std::env;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

const REPO: &str = "osbyrne/gotham";
const DMG_PATTERN: &str = "Gotham-{version}-macos-arm64.dmg";

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub(crate) enum Action {
    Check,
    Store,
    Install { version: String },
}

fn macos_app_bundle_from_exe(exe: &Path) -> Option<PathBuf> {
    let macos_dir = exe.parent()?;
    if macos_dir.file_name() != Some(OsStr::new("MacOS")) {
        return None;
    }
    let contents_dir = macos_dir.parent()?;
    if contents_dir.file_name() != Some(OsStr::new("Contents")) {
        return None;
    }
    let app_dir = contents_dir.parent()?;
    if app_dir.extension() != Some(OsStr::new("app")) {
        return None;
    }
    Some(app_dir.to_path_buf())
}

fn parse_helper_error(stderr: &[u8]) -> String {
    if let Ok(reply) = serde_json::from_slice::<Value>(stderr)
        && let Some(msg) = reply["error"].as_str()
    {
        return msg.to_owned();
    }
    let text = String::from_utf8_lossy(stderr).trim().to_owned();
    if text.is_empty() {
        "Updater exited with an error.".to_owned()
    } else {
        text
    }
}

fn run_helper<I, S>(helper: &Path, args: I) -> Result<String>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let output = Command::new(helper)
        .args(args)
        .output()
        .map_err(|e| anyhow!("Could not launch bundled app-updater helper: {e}"))?;
    if !output.status.success() {
        bail!("{}", parse_helper_error(&output.stderr));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

fn check_status(helper: &Path, flake: &Path) -> Result<Value> {
    let raw = run_helper(
        helper,
        [OsStr::new(REPO), OsStr::new(DMG_PATTERN), flake.as_os_str()],
    )?;
    serde_json::from_str(&raw).map_err(|e| anyhow!("Unexpected updater response: {e}"))
}

fn verify_install_reply(raw: &str, approved_version: &str) -> Result<()> {
    let reply: Value =
        serde_json::from_str(raw).map_err(|e| anyhow!("Unexpected updater response: {e}"))?;
    if reply["channel"].as_str() == Some("github")
        && reply["available"].as_str() == Some(approved_version)
    {
        Ok(())
    } else {
        bail!("Unexpected updater response.");
    }
}

pub(crate) fn handle(action: Action) -> Result<Value> {
    let exe = env::current_exe()?.canonicalize()?;
    let app = macos_app_bundle_from_exe(&exe)
        .ok_or_else(|| anyhow!("Open Gotham.app to check for updates."))?;
    let helper = exe.with_file_name("app-updater");
    if !helper.is_file() {
        bail!("Bundled app-updater helper is missing from Gotham.app.");
    }
    let flake = env::home_dir()
        .ok_or_else(|| anyhow!("Cannot locate your home folder."))?
        .join(".config/nix-app-store");

    match action {
        Action::Check => match check_status(&helper, &flake) {
            Ok(status) => Ok(status),
            // GitHub returns 404 for a public repository with no stable releases.
            Err(e) if e.to_string().contains("curl: (22)") && e.to_string().contains("404") => {
                bail!("No public Gotham release is available to check yet.")
            }
            Err(e) => bail!("Could not check for updates. {e}"),
        },
        Action::Store => {
            if !app.starts_with("/nix/store") || check_status(&helper, &flake)?["managed"] != true {
                bail!("This installation is not managed by Nix App Store.");
            }
            run_helper(&helper, ["store"])
                .map_err(|e| anyhow!("Could not open Nix App Store. {e}"))?;
            Ok(json!({"opened": true}))
        }
        Action::Install { version } => {
            // The window spawned this worker. The updater waits for the window to quit.
            // SAFETY: getppid has no arguments or preconditions.
            let pid = unsafe { libc::getppid() };
            if pid <= 1 {
                bail!("Gotham closed before the update could start.");
            }
            let pid_str = pid.to_string();
            let raw = run_helper(
                &helper,
                [
                    OsStr::new(REPO),
                    OsStr::new(DMG_PATTERN),
                    flake.as_os_str(),
                    OsStr::new(&version),
                    OsStr::new(&pid_str),
                ],
            )
            .map_err(|e| anyhow!("Could not install the update. {e}"))?;
            verify_install_reply(&raw, &version)?;
            Ok(json!({"restart": true}))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_macos_app_bundle_from_worker_path() {
        let exe = Path::new("/Applications/Gotham.app/Contents/MacOS/gotham");
        assert_eq!(
            macos_app_bundle_from_exe(exe),
            Some(PathBuf::from("/Applications/Gotham.app"))
        );
        assert_eq!(
            macos_app_bundle_from_exe(Path::new("/tmp/target/debug/gotham")),
            None
        );
    }

    #[test]
    fn parses_structured_helper_errors() {
        let json_err = br#"{"code":"managed","error":"Use Nix to update this app"}"#;
        assert_eq!(parse_helper_error(json_err), "Use Nix to update this app");
        assert_eq!(parse_helper_error(b"plain failure\n"), "plain failure");
    }

    #[test]
    fn verifies_matching_install_reply() {
        let ok = r#"{"channel":"github","current":"0.3.0","available":"0.4.0"}"#;
        assert!(verify_install_reply(ok, "0.4.0").is_ok());
        assert!(verify_install_reply(ok, "0.5.0").is_err());
        assert!(verify_install_reply(r#"{"channel":"nix","managed":true}"#, "0.4.0").is_err());
    }
}
