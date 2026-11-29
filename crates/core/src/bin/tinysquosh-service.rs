use std::{path::PathBuf, time::Duration};
use tinysquosh_core::{
    engine::Engine,
    error::{AppError, Result},
    runtime::AppRuntime,
};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .init();
    if let Err(error) = run().await {
        eprintln!("TinySquosh: {}", error.public().message);
        std::process::exit(1);
    }
}

async fn run() -> Result<()> {
    let mut arguments = std::env::args().skip(1);
    let command = arguments.next().unwrap_or_else(|| "serve".into());
    if matches!(command.as_str(), "--help" | "-h" | "help") {
        println!(
            "TinySquosh local service\n\nCommands: serve | seed | migrate\nOptions: --data-dir PATH --port PORT --static-dir PATH --mcp-port PORT --no-mcp\n\nDesktop users: bun run tauri dev. Browser harness: bun run dev."
        );
        return Ok(());
    }
    let mut data_dir = Engine::default_data_dir()?;
    let mut port = 1420u16;
    let mut static_dir = PathBuf::from("dist");
    let mut mcp_port = None;
    let mut no_mcp = false;
    while let Some(argument) = arguments.next() {
        if argument == "--no-mcp" {
            no_mcp = true;
            continue;
        }
        let value = arguments
            .next()
            .ok_or_else(|| AppError::Invalid(format!("A value is required after {argument}.")))?;
        match argument.as_str() {
            "--data-dir" => data_dir = value.into(),
            "--static-dir" => static_dir = value.into(),
            "--port" => {
                port = value
                    .parse()
                    .map_err(|_| AppError::Invalid("Invalid browser port.".into()))?
            }
            "--mcp-port" => {
                mcp_port = Some(
                    value
                        .parse::<u16>()
                        .map_err(|_| AppError::Invalid("Invalid MCP port.".into()))?,
                )
            }
            _ => return Err(AppError::Invalid(format!("Unknown option {argument}."))),
        }
    }
    let runtime = AppRuntime::open(&data_dir)?;
    if no_mcp || mcp_port.is_some() {
        let mut settings = runtime.engine.store.settings()?;
        if no_mcp {
            settings.mcp_enabled = false;
        }
        if let Some(port) = mcp_port {
            settings.mcp_port = port;
        }
        runtime.engine.store.set_settings(&settings)?;
    }
    match command.as_str() {
        "migrate" => println!(
            "Workspace migrated: {}",
            runtime.engine.data_dir().display()
        ),
        "seed" => {
            runtime.engine.start();
            let jobs = tinysquosh_core::seed::seed(&runtime.engine)?;
            for job in jobs {
                let done = runtime
                    .engine
                    .wait_for_job(&job.id, Duration::from_secs(60))
                    .await?;
                println!("Sample batch: {} ({})", done.id, done.status);
            }
        }
        "serve" => {
            if !static_dir.join("index.html").is_file() {
                return Err(AppError::Unavailable(
                    "Frontend is missing. Run bun run build before starting the browser service."
                        .into(),
                ));
            }
            runtime.start().await;
            let listener =
                tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, port)).await?;
            let port = listener.local_addr()?.port();
            println!("TinySquosh: http://127.0.0.1:{port} (local images only)");
            let router = tinysquosh_core::web::router(runtime.clone(), &static_dir, port);
            axum::serve(listener, router)
                .with_graceful_shutdown(async {
                    if let Err(error) = tokio::signal::ctrl_c().await {
                        tracing::warn!(%error,"Signal handler unavailable");
                    }
                })
                .await?;
        }
        _ => {
            return Err(AppError::Invalid(
                "Unknown command. Use serve, seed or migrate.".into(),
            ));
        }
    }
    runtime.shutdown().await;
    Ok(())
}
