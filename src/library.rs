use crate::store::rows;
use anyhow::Result;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn directories(root: &Path) -> impl Iterator<Item = std::path::PathBuf> {
    fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_type().ok()?.is_dir().then(|| e.path()))
}

fn checkouts(root: &Path, depth: u8, items: &mut Vec<Value>) {
    if root.join(".git").exists() {
        let output = Command::new("git")
            .arg("-C")
            .arg(root)
            .args([
                "for-each-ref",
                "--format=%(HEAD)%(refname:short)",
                "refs/heads",
            ])
            .output();
        let branches = output
            .ok()
            .map(|o| {
                String::from_utf8_lossy(&o.stdout)
                    .lines()
                    .map(|l| l.trim().replace('*', "• "))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        items.push(json!({"source":"Git","title":root.file_name().unwrap().to_string_lossy(),"path":root,"branches":branches}));
    } else if depth > 0 {
        for dir in directories(root) {
            if !matches!(
                dir.file_name().and_then(|n| n.to_str()),
                Some("node_modules" | "target" | "vendor")
            ) {
                checkouts(&dir, depth - 1, items);
            }
        }
    }
}

pub fn local(home: &Path) -> Value {
    let mut items = vec![];
    let mut missing = vec![];
    checkouts(&home.join("code"), 4, &mut items);
    for (name, file, query) in [
        (
            "T3 Code",
            ".t3/userdata/statev2.sqlite",
            "SELECT 'T3 Code' AS source,t.title,p.workspace_root AS path,substr(t.updated_at,1,10) AS day FROM orchestration_v2_projection_threads t LEFT JOIN projection_projects p USING(project_id) WHERE t.deleted_at IS NULL",
        ),
        (
            "Codex",
            ".codex/state_5.sqlite",
            "SELECT 'Codex' AS source,substr(title,1,220) AS title,cwd AS path,date(updated_at,'unixepoch','localtime') AS day FROM threads WHERE title<>''",
        ),
        (
            "OpenCode",
            ".local/share/opencode/opencode.db",
            "SELECT 'OpenCode' AS source,title,directory AS path,date(time_updated/1000,'unixepoch','localtime') AS day FROM session",
        ),
    ] {
        let result = Connection::open_with_flags(home.join(file), OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(anyhow::Error::from)
            .and_then(|db| rows(&db, query, []));
        match result {
            Ok(list) => items.extend(list),
            Err(_) => missing.push(name),
        }
    }
    let claude = home.join(".claude/projects");
    if !claude.is_dir() {
        missing.push("Claude Code");
    }
    for path in directories(&claude) {
        for file in fs::read_dir(&path).into_iter().flatten().flatten() {
            if file.path().extension().is_some_and(|s| s == "jsonl")
                && file.file_type().is_ok_and(|t| t.is_file())
            {
                let title = path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .split('-')
                    .rfind(|s| !s.is_empty())
                    .unwrap_or("Session")
                    .to_owned();
                items.push(json!({"source":"Claude Code","title":format!("{} · {}",title,file.file_name().to_string_lossy().chars().take(8).collect::<String>()),"path":file.path()}));
            }
        }
    }
    json!({"items":items,"missing":missing})
}

pub fn github() -> Result<Value> {
    let out = Command::new("gh")
        .args([
            "api",
            "--paginate",
            "user/repos?per_page=100",
            "--jq",
            ".[] | {title: .full_name, path: .html_url, day: .pushed_at[:10], source: \"GitHub\"}",
        ])
        .env("GH_PROMPT_DISABLED", "1")
        .output()?;
    anyhow::ensure!(out.status.success(), "Could not list repositories");
    let items = serde_json::Deserializer::from_slice(&out.stdout)
        .into_iter::<Value>()
        .collect::<Result<Vec<_>, _>>()?;
    Ok(json!({"items":items}))
}
