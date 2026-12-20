use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub session_secret: String,
    pub upload_dir: PathBuf,
    pub app_base_url: String,
    pub admin_bootstrap_email: Option<String>,
    pub admin_bootstrap_password: Option<String>,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = std::env::var("PORT")
            .ok()
            .and_then(|p| p.parse::<u16>().ok())
            .unwrap_or(3000);
        let database_url =
            std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite:data/ambust.db".to_string());
        let session_secret = std::env::var("SESSION_SECRET").unwrap_or_default();
        if session_secret.trim().len() < 32 {
            return Err(
                "SESSION_SECRET wajib diatur di environment dengan panjang minimal 32 karakter."
                    .to_string(),
            );
        }
        let upload_dir =
            PathBuf::from(std::env::var("UPLOAD_DIR").unwrap_or_else(|_| "./data/uploads".to_string()));
        let app_base_url =
            std::env::var("APP_BASE_URL").unwrap_or_else(|_| format!("http://localhost:{}", port));

        let admin_bootstrap_email = std::env::var("ADMIN_BOOTSTRAP_EMAIL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let admin_bootstrap_password = std::env::var("ADMIN_BOOTSTRAP_PASSWORD")
            .ok()
            .filter(|s| !s.is_empty());

        Ok(Self {
            host,
            port,
            database_url,
            session_secret,
            upload_dir,
            app_base_url,
            admin_bootstrap_email,
            admin_bootstrap_password,
        })
    }

    pub fn cookie_secure(&self) -> bool {
        self.app_base_url.trim().to_ascii_lowercase().starts_with("https://")
    }
}
