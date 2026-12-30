pub mod admin;
pub mod auth;
pub mod buyer;
pub mod seller;
pub mod uploads;
mod support;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    routing::{get, patch, post},
    Json, Router,
};
use chrono::{DateTime, Utc};
use serde_json::{json, Value};

use crate::{
    models::{AppState, NotificationRow, SessionContext},
    security::{
        extract_cookie, verify_csrf_token, verify_signed_session, CSRF_COOKIE_NAME,
        SESSION_COOKIE_NAME,
    },
};

pub fn api_router() -> Router<AppState> {
    Router::new()
        .nest("/auth", auth::router())
        .merge(support::router())
        .nest("/uploads", uploads::router())
        .route("/notifications", get(list_notifications))
        .route("/notifications/read-all", post(mark_all_notifications_read))
        .route("/notifications/:id/read", patch(mark_notification_read))
        .merge(buyer::router())
        .nest("/seller", seller::router())
        .nest("/admin", admin::router())
}

pub type ApiResult<T> = Result<Json<T>, (StatusCode, Json<Value>)>;

pub fn err_resp(status: StatusCode, message: impl Into<String>) -> (StatusCode, Json<Value>) {
    (
        status,
        Json(json!({
            "error": message.into()
        })),
    )
}

pub fn internal_err(e: impl std::fmt::Display) -> (StatusCode, Json<Value>) {
    tracing::error!("Internal server error: {}", e);
    err_resp(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Terjadi kesalahan pada peladen.",
    )
}

pub fn client_ip(headers: &HeaderMap) -> String {
    if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
        if let Some(first) = xff.split(',').next().map(str::trim).filter(|s| !s.is_empty()) {
            return first.to_string();
        }
    }
    if let Some(xri) = headers.get("x-real-ip").and_then(|v| v.to_str().ok()) {
        let s = xri.trim();
        if !s.is_empty() {
            return s.to_string();
        }
    }
    "local".to_string()
}

pub fn check_preauth_csrf(headers: &HeaderMap) -> Result<(), (StatusCode, Json<Value>)> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let cookie_csrf = extract_cookie(cookie_header, CSRF_COOKIE_NAME).unwrap_or_default();
    let header_csrf = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim();

    if !verify_csrf_token(&cookie_csrf, header_csrf) {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Token keamanan CSRF tidak valid. Muat ulang halaman lalu coba lagi.",
        ));
    }
    Ok(())
}

pub async fn require_session(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<SessionContext, (StatusCode, Json<Value>)> {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let raw_cookie = extract_cookie(cookie_header, SESSION_COOKIE_NAME).ok_or_else(|| {
        err_resp(
            StatusCode::UNAUTHORIZED,
            "Sesi tidak ditemukan. Silakan masuk terlebih dahulu.",
        )
    })?;

    let sid = verify_signed_session(&state.config.session_secret, &raw_cookie).ok_or_else(|| {
        err_resp(
            StatusCode::UNAUTHORIZED,
            "Sesi tidak valid. Silakan masuk kembali.",
        )
    })?;

    let row: Option<(String, String, String, String, String, String, i64)> = sqlx::query_as(
        "SELECT s.id, s.user_id, s.csrf_token, s.expires_at, u.role, u.name, u.is_active
         FROM sessions s
         JOIN users u ON u.id = s.user_id
         WHERE s.id = ?1",
    )
    .bind(&sid)
    .fetch_optional(&state.pool)
    .await
    .map_err(internal_err)?;

    let (session_id, user_id, csrf_token, expires_at, role, name, is_active) =
        row.ok_or_else(|| {
            err_resp(
                StatusCode::UNAUTHORIZED,
                "Sesi telah berakhir. Silakan masuk kembali.",
            )
        })?;

    if is_active == 0 {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Akun Anda sedang dinonaktifkan oleh Admin Platform.",
        ));
    }

    let expired = DateTime::parse_from_rfc3339(&expires_at)
        .map(|dt| dt.with_timezone(&Utc) <= Utc::now())
        .unwrap_or(true);
    if expired {
        let _ = sqlx::query("DELETE FROM sessions WHERE id = ?1")
            .bind(&session_id)
            .execute(&state.pool)
            .await;
        return Err(err_resp(
            StatusCode::UNAUTHORIZED,
            "Sesi Anda telah kedaluwarsa. Silakan masuk kembali.",
        ));
    }

    let email: String = sqlx::query_scalar("SELECT email FROM users WHERE id = ?1")
        .bind(&user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(SessionContext {
        session_id,
        user_id,
        role,
        name,
        email,
        csrf_token,
    })
}

pub async fn require_session_with_csrf(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<SessionContext, (StatusCode, Json<Value>)> {
    let session = require_session(state, headers).await?;
    let provided = headers
        .get("x-csrf-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .trim();

    if !verify_csrf_token(&session.csrf_token, provided) {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Token keamanan CSRF tidak valid.",
        ));
    }
    Ok(session)
}

pub async fn require_role(
    state: &AppState,
    headers: &HeaderMap,
    allowed_roles: &[&str],
) -> Result<SessionContext, (StatusCode, Json<Value>)> {
    let session = require_session(state, headers).await?;
    if !allowed_roles.contains(&session.role.as_str()) {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Anda tidak memiliki hak akses untuk fitur ini.",
        ));
    }
    Ok(session)
}

pub async fn require_role_with_csrf(
    state: &AppState,
    headers: &HeaderMap,
    allowed_roles: &[&str],
) -> Result<SessionContext, (StatusCode, Json<Value>)> {
    let session = require_session_with_csrf(state, headers).await?;
    if !allowed_roles.contains(&session.role.as_str()) {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Anda tidak memiliki hak akses untuk fitur ini.",
        ));
    }
    Ok(session)
}

pub async fn write_audit_log(
    pool: &sqlx::SqlitePool,
    actor_id: Option<&str>,
    actor_role: &str,
    action: &str,
    target_type: &str,
    target_id: &str,
    details: &str,
) {
    let id = uuid::Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO audit_logs (id, actor_id, actor_role, action, target_type, target_id, details, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
    )
    .bind(id)
    .bind(actor_id)
    .bind(actor_role)
    .bind(action)
    .bind(target_type)
    .bind(target_id)
    .bind(details)
    .bind(now)
    .execute(pool)
    .await;
}

pub async fn create_notification(
    pool: &sqlx::SqlitePool,
    user_id: &str,
    title: &str,
    message: &str,
    kind: &str,
) {
    let id = format!("ntf-{}", uuid::Uuid::new_v4());
    let now = Utc::now().to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO notifications (id, user_id, title, message, kind, is_read, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)",
    )
    .bind(id)
    .bind(user_id)
    .bind(title)
    .bind(message)
    .bind(kind)
    .bind(now)
    .execute(pool)
    .await;
}

pub async fn notify_admins(pool: &sqlx::SqlitePool, title: &str, message: &str, kind: &str) {
    if let Ok(admin_ids) = sqlx::query_scalar::<_, String>(
        "SELECT id FROM users WHERE role = 'admin' AND is_active = 1",
    )
    .fetch_all(pool)
    .await
    {
        for uid in admin_ids {
            create_notification(pool, &uid, title, message, kind).await;
        }
    }
}

pub fn csv_escape(field: &str) -> String {
    let trimmed = field.trim_start();
    let needs_prefix = trimmed.starts_with('=')
        || trimmed.starts_with('+')
        || trimmed.starts_with('-')
        || trimmed.starts_with('@')
        || field.starts_with('\t')
        || field.starts_with('\r');
    let safe = if needs_prefix {
        format!("'{}", field)
    } else {
        field.to_string()
    };
    format!("\"{}\"", safe.replace('"', "\"\""))
}

pub fn compute_voucher_discount(
    discount_type: &str,
    discount_value: i64,
    max_discount: Option<i64>,
    applicable_subtotal: i64,
) -> i64 {
    let raw = if discount_type == "percent" {
        let pct = discount_value.clamp(1, 100);
        let d = (applicable_subtotal.saturating_mul(pct)) / 100;
        match max_discount {
            Some(cap) if cap > 0 => d.min(cap),
            _ => d,
        }
    } else {
        discount_value.max(0)
    };
    raw.clamp(0, applicable_subtotal.max(0))
}

async fn list_notifications(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let session = require_session(&state, &headers).await?;
    let notifications: Vec<NotificationRow> = sqlx::query_as(
        "SELECT * FROM notifications WHERE user_id = ?1 ORDER BY created_at DESC LIMIT 30",
    )
    .bind(&session.user_id)
    .fetch_all(&state.pool)
    .await
    .map_err(internal_err)?;

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = ?1 AND is_read = 0",
    )
    .bind(&session.user_id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "notifications": notifications,
        "unread_count": unread_count
    })))
}

async fn mark_notification_read(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Value> {
    let session = require_session_with_csrf(&state, &headers).await?;
    sqlx::query("UPDATE notifications SET is_read = 1 WHERE id = ?1 AND user_id = ?2")
        .bind(&id)
        .bind(&session.user_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = ?1 AND is_read = 0",
    )
    .bind(&session.user_id)
    .fetch_one(&state.pool)
    .await
    .map_err(internal_err)?;

    Ok(Json(json!({
        "ok": true,
        "unread_count": unread_count
    })))
}

async fn mark_all_notifications_read(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> ApiResult<Value> {
    let session = require_session_with_csrf(&state, &headers).await?;
    sqlx::query("UPDATE notifications SET is_read = 1 WHERE user_id = ?1 AND is_read = 0")
        .bind(&session.user_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "ok": true,
        "unread_count": 0,
        "message": "Semua notifikasi ditandai sudah dibaca."
    })))
}
