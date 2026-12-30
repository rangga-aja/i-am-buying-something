use axum::{
    extract::State,
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use chrono::{Duration, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

use crate::{
    models::{AppState, ShopRow, UserRow},
    routes::{
        check_preauth_csrf, client_ip, err_resp, internal_err, require_session,
        require_session_with_csrf, write_audit_log, ApiResult,
    },
    security::{
        build_csrf_cookie, build_session_cookie, extract_cookie, hash_password, sign_session_id,
        verify_password, CSRF_COOKIE_NAME,
    },
};

const SESSION_TTL_SECS: i64 = 60 * 60 * 24 * 7; // 7 days
mod access;
pub use access::{account_command, new_secret};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/options", get(access::options))
        .route("/google", get(access::google_start))
        .route("/google/callback", get(access::google_callback))
        .route("/reset", post(access::reset))
        .route("/csrf", get(issue_csrf_token))
        .route("/login", post(login))
        .route("/register", post(register))
        .route("/change-password", post(change_password))
        .route("/me", get(me))
        .route("/logout", post(logout))
}

#[derive(Deserialize)]
pub struct LoginReq {
    pub otp: Option<String>,
    pub email: String,
    pub password: String,
    #[serde(default = "default_remember")]
    pub remember_me: bool,
}

fn default_remember() -> bool {
    true
}

#[derive(Deserialize)]
pub struct RegisterReq {
    pub name: String,
    pub email: String,
    pub password: String,
    pub role: String,
    pub shop_name: Option<String>,
    pub shop_city: Option<String>,
}

#[derive(Deserialize)]
pub struct ChangePasswordReq {
    pub current_password: String,
    pub new_password: String,
}

async fn issue_csrf_token(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let cookie_header = headers
        .get(header::COOKIE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");

    let existing = extract_cookie(cookie_header, CSRF_COOKIE_NAME).filter(|s| s.len() >= 16);
    let token = existing.unwrap_or_else(|| Uuid::new_v4().simple().to_string());
    let csrf_cookie = build_csrf_cookie(&token, state.config.cookie_secure(), SESSION_TTL_SECS);

    let mut resp = (StatusCode::OK, Json(json!({ "csrf_token": token }))).into_response();
    if let Ok(val) = HeaderValue::from_str(&csrf_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, val);
    }
    resp
}

async fn create_persisted_session_response(
    state: &AppState,
    user: &UserRow,
    remember_me: bool,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let session_id = Uuid::new_v4().to_string();
    let csrf_token = Uuid::new_v4().simple().to_string();
    let now = Utc::now();
    let ttl = if remember_me {
        SESSION_TTL_SECS
    } else {
        60 * 60 * 12
    };
    let expires_at = (now + Duration::seconds(ttl)).to_rfc3339();

    sqlx::query(
        "INSERT INTO sessions (id, user_id, csrf_token, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
    )
    .bind(&session_id)
    .bind(&user.id)
    .bind(&csrf_token)
    .bind(&expires_at)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(internal_err)?;

    let shop: Option<ShopRow> = sqlx::query_as("SELECT * FROM shops WHERE owner_id = ?1 LIMIT 1")
        .bind(&user.id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let signed_sid = sign_session_id(&state.config.session_secret, &session_id);
    let secure = state.config.cookie_secure();
    let sess_cookie = build_session_cookie(&signed_sid, secure, ttl);
    let csrf_cookie = build_csrf_cookie(&csrf_token, secure, ttl);

    let body = json!({
        "csrf_token": csrf_token,
        "user": {
            "id": user.id,
            "name": user.name,
            "email": user.email,
            "role": user.role,
            "shop": shop
        }
    });

    let mut resp = (StatusCode::OK, Json(body)).into_response();
    if let Ok(v1) = HeaderValue::from_str(&sess_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, v1);
    }
    if let Ok(v2) = HeaderValue::from_str(&csrf_cookie) {
        resp.headers_mut().append(header::SET_COOKIE, v2);
    }
    Ok(resp)
}

async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginReq>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_preauth_csrf(&headers)?;

    let ip = client_ip(&headers);
    if let Err(retry_after) = state.rate_limiter.check(&format!("login:{}", ip)).await {
        return Err(err_resp(
            StatusCode::TOO_MANY_REQUESTS,
            format!(
                "Terlalu banyak percobaan masuk. Coba lagi dalam {} detik.",
                retry_after
            ),
        ));
    }

    let email = req.email.trim().to_lowercase();
    if email.is_empty() || !email.contains('@') {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Format email tidak valid."));
    }
    if req.password.len() < 8 {
        return Err(err_resp(
            StatusCode::UNAUTHORIZED,
            "Email atau kata sandi salah.",
        ));
    }

    let user: Option<UserRow> = sqlx::query_as("SELECT * FROM users WHERE LOWER(email) = ?1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    let user = match user {
        Some(u) => u,
        None => {
            return Err(err_resp(
                StatusCode::UNAUTHORIZED,
                "Email atau kata sandi salah.",
            ));
        }
    };

    if user.is_active == 0 {
        return Err(err_resp(
            StatusCode::FORBIDDEN,
            "Akun Anda sedang ditangguhkan oleh Admin Platform.",
        ));
    }

    if !verify_password(&req.password, &user.password_hash) {
        return Err(err_resp(
            StatusCode::UNAUTHORIZED,
            "Email atau kata sandi salah.",
        ));
    }

    if user.role == "admin" {
        access::check_otp(&state, &user, req.otp.as_deref()).await?;
    }

    write_audit_log(
        &state.pool,
        Some(&user.id),
        &user.role,
        "USER_LOGIN",
        "user",
        &user.id,
        &format!("Pengguna {} masuk dari IP {}", user.email, ip),
    )
    .await;

    create_persisted_session_response(&state, &user, req.remember_me).await
}

async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<RegisterReq>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    check_preauth_csrf(&headers)?;

    let ip = client_ip(&headers);
    if let Err(retry_after) = state.rate_limiter.check(&format!("register:{}", ip)).await {
        return Err(err_resp(
            StatusCode::TOO_MANY_REQUESTS,
            format!(
                "Terlalu banyak percobaan pendaftaran. Coba lagi dalam {} detik.",
                retry_after
            ),
        ));
    }

    let name = req.name.trim().to_string();
    let email = req.email.trim().to_lowercase();
    let role = match req.role.as_str() {
        "buyer" => "buyer",
        "seller" => "seller",
        _ => {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "Peran registrasi hanya boleh Pembeli atau Penjual UMKM.",
            ));
        }
    };

    if name.len() < 2 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Nama lengkap minimal 2 karakter.",
        ));
    }
    if !email.contains('@') || !email.contains('.') {
        return Err(err_resp(StatusCode::BAD_REQUEST, "Format email tidak valid."));
    }
    if req.password.len() < 8 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Kata sandi minimal 8 karakter.",
        ));
    }

    if role == "seller" {
        let sn = req.shop_name.as_deref().unwrap_or("").trim();
        let sc = req.shop_city.as_deref().unwrap_or("").trim();
        if sn.len() < 3 || sc.len() < 2 {
            return Err(err_resp(
                StatusCode::BAD_REQUEST,
                "Nama toko UMKM (min. 3 karakter) dan kota toko wajib diisi.",
            ));
        }
    }

    let existing: Option<String> = sqlx::query_scalar("SELECT id FROM users WHERE LOWER(email) = ?1")
        .bind(&email)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    if existing.is_some() {
        return Err(err_resp(
            StatusCode::CONFLICT,
            "Email sudah terdaftar di Ambust.",
        ));
    }

    let pass_hash = hash_password(&req.password).map_err(internal_err)?;
    let user_id = format!("usr-{}", Uuid::new_v4());
    let now_str = Utc::now().to_rfc3339();

    let mut tx = state.pool.begin().await.map_err(internal_err)?;

    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, role, is_active, failed_2fa_attempts, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 1, 0, ?6)",
    )
    .bind(&user_id)
    .bind(&name)
    .bind(&email)
    .bind(&pass_hash)
    .bind(role)
    .bind(&now_str)
    .execute(&mut *tx)
    .await
    .map_err(internal_err)?;

    if role == "seller" {
        let shop_id = format!("shop-{}", Uuid::new_v4());
        let shop_name = req.shop_name.unwrap_or_default().trim().to_string();
        let shop_city = req.shop_city.unwrap_or_default().trim().to_string();
        sqlx::query(
            "INSERT INTO shops (id, owner_id, name, city, description, verification_status, created_at)
             VALUES (?1, ?2, ?3, ?4, 'Menunggu verifikasi Admin Platform.', 'pending', ?5)",
        )
        .bind(&shop_id)
        .bind(&user_id)
        .bind(&shop_name)
        .bind(&shop_city)
        .bind(&now_str)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;
    }

    tx.commit().await.map_err(internal_err)?;

    let user: UserRow = sqlx::query_as("SELECT * FROM users WHERE id = ?1")
        .bind(&user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    write_audit_log(
        &state.pool,
        Some(&user.id),
        role,
        "USER_REGISTER",
        "user",
        &user.id,
        &format!("Registrasi akun {} ({})", role, email),
    )
    .await;

    create_persisted_session_response(&state, &user, true).await
}

async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChangePasswordReq>,
) -> ApiResult<Value> {
    let session = require_session_with_csrf(&state, &headers).await?;
    if req.new_password.len() < 8 {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Kata sandi baru minimal 8 karakter.",
        ));
    }

    let user: UserRow = sqlx::query_as("SELECT * FROM users WHERE id = ?1")
        .bind(&session.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    if !verify_password(&req.current_password, &user.password_hash) {
        return Err(err_resp(
            StatusCode::UNAUTHORIZED,
            "Kata sandi saat ini tidak cocok.",
        ));
    }

    let new_hash = hash_password(&req.new_password).map_err(internal_err)?;
    sqlx::query("UPDATE users SET password_hash = ?1 WHERE id = ?2")
        .bind(&new_hash)
        .bind(&user.id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    // Revoke other active sessions for this user
    sqlx::query("DELETE FROM sessions WHERE user_id = ?1 AND id != ?2")
        .bind(&user.id)
        .bind(&session.session_id)
        .execute(&state.pool)
        .await
        .map_err(internal_err)?;

    write_audit_log(
        &state.pool,
        Some(&user.id),
        &user.role,
        "USER_CHANGE_PASSWORD",
        "user",
        &user.id,
        "Kata sandi diperbarui dan sesi perangkat lain dicabut.",
    )
    .await;

    Ok(Json(json!({
        "message": "Kata sandi berhasil diperbarui."
    })))
}

async fn me(State(state): State<AppState>, headers: HeaderMap) -> ApiResult<Value> {
    let session = require_session(&state, &headers).await?;
    let user: UserRow = sqlx::query_as("SELECT * FROM users WHERE id = ?1")
        .bind(&session.user_id)
        .fetch_one(&state.pool)
        .await
        .map_err(internal_err)?;

    let shop: Option<ShopRow> = sqlx::query_as("SELECT * FROM shops WHERE owner_id = ?1 LIMIT 1")
        .bind(&user.id)
        .fetch_optional(&state.pool)
        .await
        .map_err(internal_err)?;

    Ok(Json(json!({
        "id": user.id,
        "name": user.name,
        "email": user.email,
        "role": user.role,
        "shop": shop,
        "csrf_token": session.csrf_token
    })))
}

async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, (StatusCode, Json<Value>)> {
    if require_session(&state, &headers).await.is_ok() {
        let session = require_session_with_csrf(&state, &headers).await?;
        let _ = sqlx::query("DELETE FROM sessions WHERE id = ?1")
            .bind(&session.session_id)
            .execute(&state.pool)
            .await;
    }

    let secure = state.config.cookie_secure();
    let clear_sess = build_session_cookie("", secure, 0);
    let clear_csrf = build_csrf_cookie("", secure, 0);

    let mut resp = (
        StatusCode::OK,
        Json(json!({ "message": "Berhasil keluar dari Ambust." })),
    )
        .into_response();
    if let Ok(v1) = HeaderValue::from_str(&clear_sess) {
        resp.headers_mut().append(header::SET_COOKIE, v1);
    }
    if let Ok(v2) = HeaderValue::from_str(&clear_csrf) {
        resp.headers_mut().append(header::SET_COOKIE, v2);
    }
    Ok(resp)
}
