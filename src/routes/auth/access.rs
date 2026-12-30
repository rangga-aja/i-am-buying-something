use super::*;
use axum::{extract::Query, response::Redirect};
use sha2::{Digest, Sha256};
use totp_rs::{Algorithm, Secret, TOTP};

pub fn new_secret() -> String {
    let mut bytes = Uuid::new_v4().as_bytes().to_vec();
    bytes.extend(Uuid::new_v4().as_bytes());
    Secret::Raw(bytes).to_encoded().to_string()
}

fn authenticator(key: &str) -> Result<TOTP, String> {
    let bytes = Secret::Encoded(key.to_owned())
        .to_bytes()
        .map_err(|e| e.to_string())?;
    TOTP::new(Algorithm::SHA1, 6, 0, 30, bytes).map_err(|e| e.to_string())
}

pub async fn account_command(state: &AppState, args: &[String], demo: bool) -> Result<(), String> {
    let pool = &state.pool;
    if args[0] == "--demo-otp" && demo {
        let key: String = sqlx::query_scalar("SELECT two_fa_code FROM users WHERE id='admin'")
            .fetch_one(pool)
            .await
            .map_err(|e| e.to_string())?;
        let otp = authenticator(&key)?;
        println!(
            "Kode admin demo {} ({} detik)",
            otp.generate_current().map_err(|e| e.to_string())?,
            otp.ttl().map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let email = args
        .get(1)
        .ok_or("Sertakan alamat email setelah nama perintah.")?;
    let user: UserRow =
        sqlx::query_as("SELECT * FROM users WHERE lower(email)=lower(?) AND is_active=1")
            .bind(email)
            .fetch_one(pool)
            .await
            .map_err(|_| "Akun aktif tidak ditemukan.")?;
    if args[0] == "--enable-2fa" && user.role == "admin" {
        let secret = new_secret();
        let mut tx = pool.begin().await.map_err(|e| e.to_string())?;
        let update =
            sqlx::query("UPDATE users SET two_fa_code=? WHERE id=? AND two_fa_code IS NULL")
                .bind(&secret)
                .bind(&user.id)
                .execute(&mut *tx)
                .await
                .map_err(|e| e.to_string())?;
        if update.rows_affected() != 1 {
            return Err("2FA sudah aktif.".into());
        }
        sqlx::query("DELETE FROM sessions WHERE user_id=?")
            .bind(&user.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| e.to_string())?;
        tx.commit().await.map_err(|e| e.to_string())?;
        println!("Simpan kunci ini di aplikasi autentikator (TOTP, 6 digit, 30 detik).\n{secret}");
    } else if args[0] == "--reset-code" {
        let code = Uuid::new_v4().simple().to_string();
        sqlx::query(
            "INSERT OR REPLACE INTO recovery_codes(user_id,digest,expires_at) VALUES(?,?,?)",
        )
        .bind(user.id)
        .bind(hex::encode(Sha256::digest(&code)))
        .bind(Utc::now().timestamp() + 900)
        .execute(pool)
        .await
        .map_err(|e| e.to_string())?;
        println!("Kode sekali pakai selama 15 menit\n{code}");
    } else {
        return Err("Perintah tidak tersedia untuk akun atau mode ini.".into());
    }
    Ok(())
}

pub(super) async fn check_otp(
    state: &AppState,
    user: &UserRow,
    code: Option<&str>,
) -> Result<(), (StatusCode, Json<Value>)> {
    let Some(key) = &user.two_fa_code else {
        return Ok(());
    };
    let challenge = |msg: &str| {
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error":msg,"otp_required":true})),
        )
    };
    let code = code
        .filter(|s| !s.is_empty())
        .ok_or_else(|| challenge("Masukkan kode dari aplikasi autentikator."))?;
    if state
        .rate_limiter
        .check(&format!("otp:{}", user.id))
        .await
        .is_err()
    {
        return Err(challenge("Terlalu banyak percobaan. Tunggu satu menit."));
    }
    let now = Utc::now().timestamp();
    if !authenticator(key)
        .map_err(internal_err)?
        .check(code, now as u64)
    {
        return Err(challenge("Kode tidak cocok atau sudah kedaluwarsa."));
    }
    let used=sqlx::query("UPDATE users SET last_otp_step=?1 WHERE id=?2 AND (last_otp_step IS NULL OR last_otp_step < ?1)")
        .bind(now/30).bind(&user.id).execute(&state.pool).await.map_err(internal_err)?;
    if used.rows_affected() == 0 {
        return Err(challenge("Kode sudah digunakan. Tunggu kode berikutnya."));
    }
    Ok(())
}

#[derive(Deserialize)]
pub(super) struct Reset {
    code: String,
    password: String,
}

pub(super) async fn reset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Reset>,
) -> ApiResult<Value> {
    check_preauth_csrf(&headers)?;
    if state
        .rate_limiter
        .check(&format!("reset:{}", client_ip(&headers)))
        .await
        .is_err()
    {
        return Err(err_resp(
            StatusCode::TOO_MANY_REQUESTS,
            "Coba lagi dalam satu menit.",
        ));
    }
    if !(8..=128).contains(&req.password.chars().count()) {
        return Err(err_resp(
            StatusCode::BAD_REQUEST,
            "Gunakan 8 hingga 128 karakter.",
        ));
    }
    let mut tx = state.pool.begin().await.map_err(internal_err)?;
    let uid: String = sqlx::query_scalar(
        "DELETE FROM recovery_codes WHERE digest=? AND expires_at>? RETURNING user_id",
    )
    .bind(hex::encode(Sha256::digest(req.code.trim())))
    .bind(Utc::now().timestamp())
    .fetch_optional(&mut *tx)
    .await
    .map_err(internal_err)?
    .ok_or_else(|| {
        err_resp(
            StatusCode::BAD_REQUEST,
            "Kode salah atau sudah kedaluwarsa.",
        )
    })?;
    sqlx::query("UPDATE users SET password_hash=? WHERE id=?")
        .bind(hash_password(&req.password).map_err(internal_err)?)
        .bind(&uid)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;
    sqlx::query("DELETE FROM sessions WHERE user_id=?")
        .bind(uid)
        .execute(&mut *tx)
        .await
        .map_err(internal_err)?;
    tx.commit().await.map_err(internal_err)?;
    Ok(Json(
        json!({"message":"Kata sandi diperbarui. Silakan masuk kembali."}),
    ))
}

fn google_config() -> Option<(String, String)> {
    let id = std::env::var("GOOGLE_CLIENT_ID").ok()?;
    let secret = std::env::var("GOOGLE_CLIENT_SECRET").ok()?;
    (!id.trim().is_empty() && !secret.trim().is_empty()).then_some((id, secret))
}
pub(super) async fn options(State(state): State<AppState>) -> Json<Value> {
    let demo = state.config.database_url == crate::demo::DB;
    let promo: bool = demo
        && sqlx::query_scalar::<_, i64>(
            "SELECT count(*) FROM vouchers WHERE id='promo' AND is_active=1 AND quota>used_count",
        )
        .fetch_one(&state.pool)
        .await
        .unwrap_or(0)
            > 0;
    Json(json!({"google":google_config().is_some(),"demo":demo,"promo":promo}))
}

fn callback_url(state: &AppState) -> String {
    format!(
        "{}/api/auth/google/callback",
        state.config.app_base_url.trim_end_matches('/')
    )
}

pub(super) async fn google_start(State(state): State<AppState>) -> Response {
    let Some((id, _)) = google_config() else {
        return Redirect::to("/?auth=google_error").into_response();
    };
    let nonce = Uuid::new_v4().simple().to_string();
    let mut url = reqwest::Url::parse("https://accounts.google.com/o/oauth2/v2/auth").unwrap();
    url.query_pairs_mut()
        .append_pair("client_id", &id)
        .append_pair("redirect_uri", &callback_url(&state))
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", &nonce);
    let mut response = Redirect::to(url.as_str()).into_response();
    let secure = if state.config.cookie_secure() {
        "; Secure"
    } else {
        ""
    };
    response.headers_mut().append(header::SET_COOKIE,format!("ambust_google={nonce}; Path=/api/auth/google; Max-Age=300; HttpOnly; SameSite=Lax{secure}").parse().unwrap());
    response
}

#[derive(Deserialize)]
pub(super) struct Callback {
    state: Option<String>,
    code: Option<String>,
}
#[derive(Deserialize)]
struct Identity {
    sub: String,
    email: String,
    email_verified: bool,
    name: Option<String>,
}
#[derive(Deserialize)]
struct Token {
    access_token: String,
}

async fn google_user(state: &AppState, code: &str) -> Option<UserRow> {
    let (id, secret) = google_config()?;
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .ok()?;
    let token: Token = client
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("client_id", id.as_str()),
            ("client_secret", &secret),
            ("code", code),
            ("grant_type", "authorization_code"),
            ("redirect_uri", &callback_url(state)),
        ])
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let identity: Identity = client
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(token.access_token)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    if !identity.email_verified || identity.sub.is_empty() {
        return None;
    }
    let mut tx = state.pool.begin().await.ok()?;
    let linked: Option<String> =
        sqlx::query_scalar("SELECT user_id FROM google_accounts WHERE subject=?")
            .bind(&identity.sub)
            .fetch_optional(&mut *tx)
            .await
            .ok()?;
    let uid = if let Some(uid) = linked {
        uid
    } else {
        // No implicit linking to a password account based on email alone.
        let uid = Uuid::new_v4().to_string();
        sqlx::query("INSERT INTO users(id,name,email,password_hash,role,created_at) VALUES(?,?,?,?,'buyer',?)")
            .bind(&uid).bind(identity.name.as_deref().unwrap_or("Pembeli")).bind(identity.email.to_lowercase())
            .bind(hash_password(&Uuid::new_v4().to_string()).ok()?).bind(Utc::now().to_rfc3339())
            .execute(&mut *tx).await.ok()?;
        sqlx::query("INSERT INTO google_accounts(subject,user_id) VALUES(?,?)")
            .bind(identity.sub)
            .bind(&uid)
            .execute(&mut *tx)
            .await
            .ok()?;
        uid
    };
    tx.commit().await.ok()?;
    sqlx::query_as("SELECT * FROM users WHERE id=? AND role='buyer' AND is_active=1")
        .bind(uid)
        .fetch_optional(&state.pool)
        .await
        .ok()?
}

pub(super) async fn google_callback(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<Callback>,
) -> Response {
    let cookie = headers
        .get(header::COOKIE)
        .and_then(|h| h.to_str().ok())
        .and_then(|s| extract_cookie(s, "ambust_google"));
    let mut response = Redirect::to("/?auth=google_error").into_response();
    if let (Some(expected), Some(nonce), Some(code)) = (cookie, params.state, params.code) {
        if expected.len() == 32 && expected == nonce {
            if let Some(user) = google_user(&state, &code).await {
                if let Ok(session) = create_persisted_session_response(&state, &user, true).await {
                    response = Redirect::to("/").into_response();
                    for value in session.headers().get_all(header::SET_COOKIE) {
                        response
                            .headers_mut()
                            .append(header::SET_COOKIE, value.clone());
                    }
                }
            }
        }
    }
    response.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_static(
            "ambust_google=; Path=/api/auth/google; Max-Age=0; HttpOnly; SameSite=Lax",
        ),
    );
    response
}
