use gotham::{PlanError, Workspace, library, store};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;
use std::sync::Arc;

struct App {
    workspace: Workspace,
    host: String,
}
type Shared = Arc<App>;

async fn local_only(State(app): State<Shared>, req: Request, next: Next) -> Response {
    let headers = req.headers();
    if headers.get(header::HOST).and_then(|v| v.to_str().ok()) != Some(&app.host)
        || headers
            .get(header::ORIGIN)
            .is_some_and(|o| o != &format!("http://{}", app.host))
        || req.uri().path().starts_with("/api/")
            && !headers.get("x-gotham").is_some_and(|v| v == "1")
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    res.headers_mut()
        .insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    res.headers_mut().insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; style-src 'self' 'unsafe-inline'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'".parse().unwrap());
    res
}

async fn plan(
    State(app): State<Shared>,
    Json(input): Json<store::Request>,
) -> Result<Json<Value>, (StatusCode, &'static str)> {
    tokio::task::spawn_blocking(move || app.workspace.plan(input))
        .await
        .unwrap_or(Err(PlanError::Unavailable))
        .map(Json)
        .map_err(|error| {
            let status = match error {
                PlanError::Conflict => StatusCode::CONFLICT,
                PlanError::Unavailable => StatusCode::INTERNAL_SERVER_ERROR,
                PlanError::Invalid => StatusCode::BAD_REQUEST,
            };
            (status, error.message())
        })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let workspace = Workspace::open()?;
    let port = std::env::var("GOTHAM_PORT")
        .unwrap_or_else(|_| "4781".into())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await?;
    let host = listener.local_addr()?.to_string();
    println!("Gotham is running at http://{host}");
    let browser = gotham::browser::router(workspace.clone(), host.clone())?;
    let app = Arc::new(App { workspace, host });
    let router = Router::new()
        .fallback_service(tower_http::services::ServeDir::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/dist"
        )))
        .route("/api/plan", post(plan))
        .route(
            "/api/library",
            get(|State(app): State<Shared>| async move {
                tokio::task::spawn_blocking(move || Json(library::local(&app.workspace.home)))
                    .await
                    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
            }),
        )
        .route(
            "/api/github",
            get(|| async {
                tokio::task::spawn_blocking(library::github)
                    .await
                    .ok()
                    .and_then(Result::ok)
                    .map(Json)
                    .ok_or(StatusCode::BAD_GATEWAY)
            }),
        )
        .layer(middleware::from_fn_with_state(app.clone(), local_only))
        .with_state(app)
        .merge(browser);
    axum::serve(listener, router).await?;
    Ok(())
}
