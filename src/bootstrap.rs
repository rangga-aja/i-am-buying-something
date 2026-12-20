use chrono::Utc;
use sqlx::SqlitePool;
use uuid::Uuid;

use crate::config::AppConfig;
use crate::security::hash_password;

pub async fn bootstrap_initial_admin(pool: &SqlitePool, config: &AppConfig) -> Result<(), String> {
    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(pool)
        .await
        .map_err(|e| format!("Gagal memeriksa tabel users: {}", e))?;

    if user_count > 0 {
        return Ok(());
    }

    let (Some(email), Some(password)) = (
        config.admin_bootstrap_email.as_deref(),
        config.admin_bootstrap_password.as_deref(),
    ) else {
        tracing::info!(
            "Tabel users kosong dan ADMIN_BOOTSTRAP_EMAIL/PASSWORD tidak diatur; bootstrap admin dilewati."
        );
        return Ok(());
    };

    let clean_email = email.trim().to_lowercase();
    if !clean_email.contains('@') || !clean_email.contains('.') {
        return Err("ADMIN_BOOTSTRAP_EMAIL tidak valid.".to_string());
    }
    if password.len() < 10 {
        return Err("ADMIN_BOOTSTRAP_PASSWORD wajib minimal 10 karakter.".to_string());
    }

    let pass_hash = hash_password(password)?;
    let admin_id = format!("usr-admin-{}", Uuid::new_v4());
    let now_str = Utc::now().to_rfc3339();

    sqlx::query(
        "INSERT INTO users (id, name, email, password_hash, role, is_active, failed_2fa_attempts, created_at)
         VALUES (?1, 'Administrator Ambust', ?2, ?3, 'admin', 1, 0, ?4)",
    )
    .bind(&admin_id)
    .bind(&clean_email)
    .bind(&pass_hash)
    .bind(&now_str)
    .execute(pool)
    .await
    .map_err(|e| format!("Gagal membuat akun admin bootstrap: {}", e))?;

    sqlx::query(
        "INSERT INTO audit_logs (id, actor_id, actor_role, action, target_type, target_id, details, created_at)
         VALUES (?1, ?2, 'admin', 'ADMIN_BOOTSTRAP', 'user', ?2, 'Bootstrap akun Admin awal berhasil melalui environment variable.', ?3)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&admin_id)
    .bind(&now_str)
    .execute(pool)
    .await
    .map_err(|e| format!("Gagal mencatat audit log bootstrap: {}", e))?;

    tracing::info!("Bootstrap admin awal selesai untuk {}", clean_email);
    Ok(())
}
