use crate::{Workspace, store};
use anyhow::{Result, ensure};
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, State},
    http::{HeaderMap, StatusCode},
    routing::post,
};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{fs, io::Write, os::unix::fs::OpenOptionsExt};
use uuid::Uuid;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Request {
    Summary,
    Capture {
        id: Uuid,
        title: String,
        project: String,
        notes: String,
        minutes: i64,
        decision: bool,
    },
    Sample {
        host: String,
    },
    Clear,
}

fn handle(db: &mut Connection, request: Request) -> Result<Value> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS browser_sample (
        minute INTEGER PRIMARY KEY, host TEXT NOT NULL
    ) STRICT;
    DELETE FROM browser_sample WHERE minute < unixepoch()/60 - 43200;",
    )?;
    let result = match request {
        Request::Summary => {
            let day: String = tx.query_row("SELECT date('now','localtime')", [], |r| r.get(0))?;
            let next=store::queue(&tx,&day)?.into_iter().find(|t|t["done"].is_null() && t["paused"]==0 && t["later"]==0)
            .map(|t|json!({"title":t["title"],"reason":t["reason"],"project":t["project"],"minutes":t["minutes"]}));
            json!({"next":next,"projects":store::rows(&tx,"SELECT name FROM project WHERE paused=0 ORDER BY name",[])?,
                "sites":store::rows(&tx,"SELECT host,count(*) AS samples FROM browser_sample WHERE date(minute*60,'unixepoch','localtime')=? GROUP BY host ORDER BY samples DESC,host LIMIT 5",[day])?})
        }
        Request::Capture {
            id,
            title,
            project,
            notes,
            minutes,
            decision,
        } => {
            ensure!(
                !title.trim().is_empty() && notes.len() <= 50000,
                "Invalid capture"
            );
            let added = tx.execute(
                "INSERT INTO task(title,project,notes,minutes,decision,source,external_id)
                SELECT ?1,name,?3,?4,?5,'Browser',?6 FROM project WHERE name=?2 AND paused=0
                ON CONFLICT(external_id) DO NOTHING",
                params![
                    title.trim(),
                    project,
                    notes,
                    minutes,
                    decision,
                    format!("browser:{id}")
                ],
            )?;
            if added == 1 {
                tx.execute("UPDATE plan SET revision=revision+1", [])?;
            } else {
                ensure!(
                    tx.query_row(
                        "SELECT EXISTS(SELECT 1 FROM task WHERE external_id=?)",
                        [format!("browser:{id}")],
                        |r| r.get::<_, bool>(0)
                    )?,
                    "Unavailable project"
                );
            }
            json!({"added":added})
        }
        Request::Sample { host } => {
            ensure!(
                !host.is_empty()
                    && host.len() <= 253
                    && host
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-')),
                "Invalid host"
            );
            tx.execute(
                "INSERT OR IGNORE INTO browser_sample VALUES(unixepoch()/60,?)",
                [host],
            )?;
            json!({})
        }
        Request::Clear => {
            tx.execute("DELETE FROM browser_sample", [])?;
            json!({})
        }
    };
    tx.commit()?;
    Ok(result)
}

fn token(workspace: &Workspace) -> Result<String> {
    let path = workspace.db.with_file_name("browser.key");
    if !path.exists() {
        let tmp = path.with_extension(Uuid::new_v4().to_string());
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)?;
        writeln!(file, "{}", Uuid::new_v4())?;
        let linked = fs::hard_link(&tmp, &path);
        fs::remove_file(tmp)?;
        if !path.exists() {
            linked?;
        }
    }
    Ok(Uuid::parse_str(fs::read_to_string(path)?.trim())?.to_string())
}

#[derive(Clone)]
struct Bridge {
    workspace: Workspace,
    host: String,
    authorization: String,
}

async fn receive(
    State(state): State<Bridge>,
    headers: HeaderMap,
    Json(request): Json<Request>,
) -> Result<Json<Value>, StatusCode> {
    if headers.get("host").is_none_or(|v| v != &state.host)
        || headers
            .get("authorization")
            .is_none_or(|v| v != &state.authorization)
        || headers
            .get("origin")
            .is_some_and(|v| !v.as_bytes().starts_with(b"chrome-extension://"))
    {
        return Err(StatusCode::FORBIDDEN);
    }
    tokio::task::spawn_blocking(move || {
        let mut db =
            store::open(&state.workspace.db).map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
        handle(&mut db, request)
            .map(Json)
            .map_err(|_| StatusCode::BAD_REQUEST)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
}

pub fn router(workspace: Workspace, host: String) -> Result<Router> {
    let authorization = format!("Bearer {}", token(&workspace)?);
    Ok(Router::new()
        .route("/browser", post(receive))
        .layer(DefaultBodyLimit::max(65536))
        .with_state(Bridge {
            workspace,
            host,
            authorization,
        }))
}

pub fn desktop(workspace: Workspace) {
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            runtime.block_on(async {
                let listener = tokio::net::TcpListener::bind("127.0.0.1:4782").await?;
                let app = router(workspace, listener.local_addr()?.to_string())?;
                axum::serve(listener, app).await?;
                Ok(())
            })
        };
        if let Err(error) = run() {
            eprintln!("Browser connection unavailable: {error}");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captures_are_atomic_and_retryable() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let id = Uuid::new_v4();
        let capture = |minutes| Request::Capture {
            id,
            title: "Review".into(),
            notes: "private".into(),
            minutes,
            decision: true,
            project: "Personal".into(),
        };
        assert!(handle(&mut db, capture(0)).is_err());
        assert_eq!(handle(&mut db, capture(10))?["added"], 1);
        assert_eq!(handle(&mut db, capture(10))?["added"], 0);
        let summary = handle(&mut db, Request::Summary)?;
        assert_eq!(summary["next"]["title"], "Review");
        assert!(!summary.to_string().contains("private"));
        assert_eq!(
            db.query_row("SELECT revision FROM plan", [], |r| r.get::<_, i64>(0))?,
            1
        );
        Ok(())
    }

    #[test]
    fn samples_are_limited_and_erasable() -> Result<()> {
        let mut db = store::open(":memory:".as_ref())?;
        let sample = |host: &str| Request::Sample { host: host.into() };
        assert!(handle(&mut db, sample("example.org/private")).is_err());
        handle(&mut db, sample("example.org"))?;
        db.execute("INSERT INTO browser_sample VALUES(0,'expired')", [])?;
        assert_eq!(
            handle(&mut db, Request::Summary)?["sites"][0]["host"],
            "example.org"
        );
        assert_eq!(
            db.query_row("SELECT count(*) FROM browser_sample", [], |r| r
                .get::<_, i64>(0))?,
            1
        );
        handle(&mut db, Request::Clear)?;
        assert_eq!(handle(&mut db, Request::Summary)?["sites"], json!([]));
        Ok(())
    }
}
