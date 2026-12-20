use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};
use subtle::ConstantTimeEq;
use tokio::sync::Mutex;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE_NAME: &str = "ambust_session";
pub const CSRF_COOKIE_NAME: &str = "ambust_csrf";
pub const MAX_UPLOAD_BYTES: usize = 2 * 1024 * 1024; // 2 MB

pub fn hash_password(raw: &str) -> Result<String, String> {
    let salt = SaltString::encode_b64(Uuid::new_v4().as_bytes())
        .map_err(|e| format!("Gagal membuat salt: {}", e))?;
    Argon2::default()
        .hash_password(raw.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| format!("Gagal melakukan hashing kata sandi: {}", e))
}

pub fn verify_password(raw: &str, stored_hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(stored_hash) else {
        return false;
    };
    Argon2::default()
        .verify_password(raw.as_bytes(), &parsed)
        .is_ok()
}

fn compute_hmac(secret: &str, payload: &str) -> Vec<u8> {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC menerima kunci panjang apa pun");
    mac.update(payload.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

pub fn sign_session_id(secret: &str, session_id: &str) -> String {
    let sig = hex::encode(compute_hmac(secret, session_id));
    format!("{}.{}", session_id, sig)
}

pub fn verify_signed_session(secret: &str, cookie_val: &str) -> Option<String> {
    let (sid, sig_hex) = cookie_val.split_once('.')?;
    if sid.is_empty() || sig_hex.is_empty() {
        return None;
    }
    let provided_sig = hex::decode(sig_hex).ok()?;
    let expected_sig = compute_hmac(secret, sid);
    if provided_sig.len() != expected_sig.len() {
        return None;
    }
    if bool::from(provided_sig.ct_eq(&expected_sig)) {
        Some(sid.to_string())
    } else {
        None
    }
}

pub fn verify_csrf_token(expected: &str, provided: &str) -> bool {
    if expected.is_empty() || provided.is_empty() {
        return false;
    }
    let a = expected.as_bytes();
    let b = provided.as_bytes();
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

pub fn build_session_cookie(signed_value: &str, secure: bool, max_age_secs: i64) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{}={}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{}",
        SESSION_COOKIE_NAME, signed_value, max_age_secs, sec
    )
}

pub fn build_csrf_cookie(token: &str, secure: bool, max_age_secs: i64) -> String {
    let sec = if secure { "; Secure" } else { "" };
    format!(
        "{}={}; Path=/; SameSite=Lax; Max-Age={}{}",
        CSRF_COOKIE_NAME, token, max_age_secs, sec
    )
}

pub fn extract_cookie(cookie_header: &str, name: &str) -> Option<String> {
    for part in cookie_header.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

pub fn validate_image_bytes(bytes: &[u8]) -> Result<&'static str, &'static str> {
    if bytes.is_empty() {
        return Err("Berkas gambar kosong.");
    }
    if bytes.len() > MAX_UPLOAD_BYTES {
        return Err("Ukuran gambar maksimal 2 MB.");
    }
    // JPEG: FF D8 FF
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        return Ok("jpg");
    }
    // PNG: 89 50 4E 47 0D 0A 1A 0A
    if bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n" {
        return Ok("png");
    }
    // WebP: RIFF....WEBP
    if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        return Ok("webp");
    }
    Err("Format gambar harus JPG, PNG, atau WebP yang valid.")
}

#[derive(Clone, Debug)]
pub struct RateLimiter {
    buckets: Arc<Mutex<HashMap<String, VecDeque<Instant>>>>,
    max_requests: usize,
    window: Duration,
}

impl RateLimiter {
    pub fn new(max_requests: usize, window: Duration) -> Self {
        Self {
            buckets: Arc::new(Mutex::new(HashMap::new())),
            max_requests,
            window,
        }
    }

    pub async fn check(&self, key: &str) -> Result<(), u64> {
        let now = Instant::now();
        let mut map = self.buckets.lock().await;
        let q = map.entry(key.to_string()).or_default();
        while let Some(&front) = q.front() {
            if now.duration_since(front) > self.window {
                q.pop_front();
            } else {
                break;
            }
        }
        if q.len() >= self.max_requests {
            let retry_after = q
                .front()
                .map(|&oldest| self.window.saturating_sub(now.duration_since(oldest)).as_secs().max(1))
                .unwrap_or(60);
            return Err(retry_after);
        }
        q.push_back(now);
        Ok(())
    }
}
