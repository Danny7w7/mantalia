use std::path::PathBuf;

use anyhow::Context;

#[derive(Debug, Clone)]
pub struct Config {
    pub database_url: String,
    pub base_url: String,
    pub bind_addr: String,
    pub upload_dir: PathBuf,
    /// CSS, JS e imágenes. Por defecto, la carpeta del código fuente.
    pub static_dir: PathBuf,
    /// Panel de operación ya compilado (`npm run build` en `frontend/`).
    pub panel_dir: PathBuf,
    pub smtp_url: Option<String>,
    pub mail_from: String,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let _ = dotenvy::dotenv();
        let get = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        Ok(Self {
            database_url: get("DATABASE_URL").context("falta DATABASE_URL")?,
            base_url: get("BASE_URL").unwrap_or_else(|| "http://localhost:3000".into()).trim_end_matches('/').into(),
            bind_addr: get("BIND_ADDR").unwrap_or_else(|| "127.0.0.1:3000".into()),
            upload_dir: get("UPLOAD_DIR").unwrap_or_else(|| "uploads".into()).into(),
            static_dir: get("STATIC_DIR").unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/static").into()).into(),
            panel_dir: get("PANEL_DIR").unwrap_or_else(|| concat!(env!("CARGO_MANIFEST_DIR"), "/../../frontend/dist").into()).into(),
            smtp_url: get("SMTP_URL"),
            mail_from: get("MAIL_FROM").unwrap_or_else(|| "Mantalia <no-reply@mantalia.local>".into()),
        })
    }

    pub fn secure_cookies(&self) -> bool {
        self.base_url.starts_with("https://")
    }
}
