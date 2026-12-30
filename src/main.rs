use ambust::{build_app, build_state, config::AppConfig};
use std::net::SocketAddr;

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Menerima sinyal berhenti, menutup peladen Ambust dengan aman...");
}

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();

    let args: Vec<_> = std::env::args().skip(1).collect();
    let demo = args.iter().any(|s| s == "--demo");
    let config = if demo {
        ambust::demo::config()
    } else {
        AppConfig::from_env().unwrap_or_else(|e| {
            eprintln!("Konfigurasi error: {}", e);
            std::process::exit(1);
        })
    };

    let addr: SocketAddr = format!("{}:{}", config.host, config.port)
        .parse()
        .unwrap_or_else(|e| {
            eprintln!("HOST/PORT tidak valid: {}", e);
            std::process::exit(1);
        });

    let state = build_state(config).await.unwrap_or_else(|e| {
        eprintln!("Gagal memulai state Ambust: {}", e);
        std::process::exit(1);
    });

    if demo {
        ambust::demo::seed(&state.pool)
            .await
            .expect("Gagal menyiapkan demo lokal");
    }
    if let Some(action) = args
        .iter()
        .position(|s| s == "--reset-code" || s == "--enable-2fa" || s == "--demo-otp")
    {
        if let Err(e) = ambust::routes::auth::account_command(&state, &args[action..], demo).await {
            eprintln!("{e}");
            std::process::exit(1);
        }
        return;
    }
    let app = build_app(state);
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .unwrap_or_else(|e| {
            eprintln!("Gagal membuka port {}: {}", addr, e);
            std::process::exit(1);
        });

    tracing::info!("Peladen produksi Ambust berjalan di http://{}", addr);

    if let Err(e) = axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        eprintln!("Peladen berhenti dengan error: {}", e);
        std::process::exit(1);
    }
}
