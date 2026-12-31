use gotham::Workspace;

mod desktop;
mod ui;

fn main() -> anyhow::Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        // Launched from Finder or the dock (or bare on the command line): the desktop app.
        None if args.is_empty() => ui::run(&["--services".to_owned()]),
        Some("app") => ui::run(&args[1..]),
        Some("serve") => serve(),
        Some("desktop-stdio") => desktop::run(&args[1..]),
        // LaunchServices may pass its own flags; treat unknown args like a plain launch.
        _ => ui::run(&["--services".to_owned()]),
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
