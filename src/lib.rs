pub mod bootstrap;
pub mod config;
pub mod db;
pub mod demo;
pub mod models;
pub mod routes;
pub mod security;

use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderValue, Request, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
    Json, Router,
};
use chrono::Utc;
use serde_json::json;
use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::RwLock;
use tower_http::{
    compression::CompressionLayer,
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

use crate::{
    config::AppConfig,
    models::{AppState, SystemMetrics},
    security::RateLimiter,
};

pub async fn build_state(config: AppConfig) -> Result<AppState, String> {
    tokio::fs::create_dir_all(&config.upload_dir)
        .await
        .map_err(|e| format!("Gagal membuat direktori upload: {}", e))?;

    let pool = db::init_pool(&config.database_url)
        .await
        .map_err(|e| format!("Gagal menginisialisasi database SQLite: {}", e))?;

    bootstrap::bootstrap_initial_admin(&pool, &config).await?;

    Ok(AppState {
        pool,
        config: Arc::new(config),
        started_at: Utc::now(),
        metrics: Arc::new(RwLock::new(SystemMetrics {
            total_requests: 0,
            error_count: 0,
            recent_latencies_ms: VecDeque::new(),
        })),
        rate_limiter: RateLimiter::new(15, Duration::from_secs(60)),
    })
}

async fn healthz(State(state): State<AppState>) -> Response {
    match sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&state.pool)
        .await
    {
        Ok(_) => (
            StatusCode::OK,
            Json(json!({ "status": "ok", "db": "ok" })),
        )
            .into_response(),
        Err(_) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "error", "db": "unavailable" })),
        )
            .into_response(),
    }
}

async fn latency_and_security_middleware(
    State(state): State<AppState>,
    req: Request<axum::body::Body>,
    next: Next,
) -> Response {
    let start = Instant::now();
    let is_api = req.uri().path().starts_with("/api/");
    let mut response = next.run(req).await;

    if is_api {
        let elapsed_ms = start.elapsed().as_secs_f64() * 1000.0;
        let is_err = response.status().is_server_error();
        let mut metrics = state.metrics.write().await;
        metrics.record_request(elapsed_ms, is_err);
    }

    let headers = response.headers_mut();
    headers.insert(
        header::HeaderName::from_static("content-security-policy"),
        HeaderValue::from_static(
            "default-src 'self'; img-src 'self' data: blob:; style-src 'self'; script-src 'self'; font-src 'self'; object-src 'none'; frame-ancestors 'none'; base-uri 'self'; form-action 'self'",
        ),
    );
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );

    response
}

pub fn build_app(state: AppState) -> Router {
    let upload_service = ServeDir::new(&state.config.upload_dir);
    let fonts_service = ServeDir::new("static/fonts");
    let static_service =
        ServeDir::new("static").not_found_service(ServeFile::new("static/index.html"));

    let immutable_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=31536000, immutable"),
    );
    let static_cache = SetResponseHeaderLayer::if_not_present(
        header::CACHE_CONTROL,
        HeaderValue::from_static("public, max-age=300"),
    );
    let no_store_cache = SetResponseHeaderLayer::overriding(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );

    let uploads_router = Router::new()
        .nest_service("/uploads", upload_service)
        .layer(immutable_cache.clone());
    let fonts_router = Router::new()
        .nest_service("/fonts", fonts_service)
        .layer(immutable_cache);
    let api_and_health = Router::new()
        .route("/healthz", get(healthz))
        .nest("/api", routes::api_router())
        .layer(no_store_cache);

    Router::new()
        .merge(api_and_health)
        .merge(uploads_router)
        .merge(fonts_router)
        .fallback_service(static_service)
        .layer(static_cache)
        .layer(DefaultBodyLimit::max(3 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(middleware::from_fn_with_state(
            state.clone(),
            latency_and_security_middleware,
        ))
        .with_state(state)
}
