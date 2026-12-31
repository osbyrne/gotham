use gotham::Workspace;

mod desktop;
mod ui;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("app") {
        ui::run(&args[1..])
    } else if args.is_empty() || args == ["serve"] {
        serve()
    } else if args.first().map(String::as_str) == Some("desktop-stdio") {
        desktop::run(&args[1..])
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
    let browser = gotham::browser::router(workspace.clone(), host)?;
    let mobile = gotham::health::mobile_router(workspace.clone())?;
    gotham::health::spawn_mobile_lan_server(workspace.clone());
    gotham::connectors::spawn_oauth_callback_server(workspace.clone());
    let router = browser.merge(mobile);
    axum::serve(listener, router).await?;
    Ok(())
}
