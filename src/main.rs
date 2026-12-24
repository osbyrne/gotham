use gotham::{PlanError, Workspace, calendar, connectors, health, intel, library, store};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path as AxumPath, Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use serde_json::Value;
use std::sync::Arc;

mod desktop;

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

fn workspace_error(error: PlanError) -> (StatusCode, &'static str) {
    let status = match error {
        PlanError::Conflict => StatusCode::CONFLICT,
        PlanError::Unavailable => StatusCode::INTERNAL_SERVER_ERROR,
        PlanError::Invalid => StatusCode::BAD_REQUEST,
    };
    (status, error.message())
}

async fn plan(
    State(app): State<Shared>,
    Json(input): Json<store::Request>,
) -> Result<Json<Value>, (StatusCode, &'static str)> {
    tokio::task::spawn_blocking(move || app.workspace.plan(input))
        .await
        .unwrap_or(Err(PlanError::Unavailable))
        .map(Json)
        .map_err(workspace_error)
}

async fn calendar_api(
    State(app): State<Shared>,
    Json(input): Json<calendar::Request>,
) -> Result<Json<Value>, (StatusCode, &'static str)> {
    tokio::task::spawn_blocking(move || app.workspace.calendar(input))
        .await
        .unwrap_or(Err(PlanError::Unavailable))
        .map(Json)
        .map_err(workspace_error)
}

async fn health_api(
    State(app): State<Shared>,
    Json(input): Json<health::LocalHealthCommand>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let workspace = app.workspace.clone();
    health::handle_local_health(&workspace, input)
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))
}

async fn intel_api(
    State(app): State<Shared>,
    Json(input): Json<intel::IntelCommand>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let workspace = app.workspace.clone();
    tokio::task::spawn_blocking(move || intel::handle(&workspace, input))
        .await
        .map_err(|error| (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))?
        .map(Json)
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))
}

async fn connectors_api(
    State(app): State<Shared>,
    Json(input): Json<connectors::ConnectorCommand>,
) -> Result<Json<Value>, (StatusCode, String)> {
    let workspace = app.workspace.clone();
    connectors::handle(&workspace, input)
        .await
        .map(Json)
        .map_err(|error| (StatusCode::BAD_REQUEST, error.to_string()))
}

async fn meal_photo_api(
    State(app): State<Shared>,
    AxumPath(id): AxumPath<i64>,
) -> Result<Response, StatusCode> {
    let (bytes, mime_type) = tokio::task::spawn_blocking(move || {
        app.workspace
            .meal_photo_bytes(id)
            .map_err(|_| StatusCode::NOT_FOUND)
    })
    .await
    .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)??;

    let mut headers = HeaderMap::new();
    if let Ok(val) = mime_type.parse() {
        headers.insert(header::CONTENT_TYPE, val);
    }
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    Ok((headers, Body::from(bytes)).into_response())
}

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.is_empty() || args == ["serve"] {
        serve()
    } else if args == ["desktop-stdio"] {
        desktop::run()
    } else {
        gotham::cli::run(args)
    }
}

#[tokio::main]
async fn serve() -> anyhow::Result<()> {
    let workspace = Workspace::open()?;
    let port = std::env::var("GOTHAM_PORT")
        .unwrap_or_else(|_| "4781".into())
        .parse::<u16>()?;
    let bind = std::env::var("GOTHAM_BIND").unwrap_or_else(|_| "127.0.0.1".into());
    let listener = tokio::net::TcpListener::bind((bind.as_str(), port)).await?;
    let host = listener.local_addr()?.to_string();
    println!("Gotham is running at http://{host}");
    let browser = gotham::browser::router(workspace.clone(), host.clone())?;
    let mobile = gotham::health::mobile_router(workspace.clone())?;
    gotham::health::spawn_mobile_lan_server(workspace.clone());
    gotham::connectors::spawn_oauth_callback_server(workspace.clone());
    let app = Arc::new(App { workspace, host });
    let router = Router::new()
        .fallback_service(tower_http::services::ServeDir::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/dist"
        )))
        .route("/api/plan", post(plan))
        .route("/api/calendar", post(calendar_api))
        .route("/api/health", post(health_api))
        .route("/api/intel", post(intel_api))
        .route("/api/connectors", post(connectors_api))
        .route("/api/meal-photo/{id}", get(meal_photo_api))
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
        .merge(browser)
        .merge(mobile);
    axum::serve(listener, router).await?;
    Ok(())
}
