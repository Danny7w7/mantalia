mod auth;
mod config;
mod db;
mod error;
mod fmt;
mod forms;
mod handlers;
mod jobs;
mod mail;
mod models;
mod stats;
mod views;

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::Router;
use sqlx::PgPool;
use tower_http::compression::CompressionLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;
use tracing_subscriber::EnvFilter;

use crate::config::Config;
use crate::handlers::*;
use crate::mail::Mailer;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub mailer: Mailer,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let config = Config::from_env()?;
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("mantalia=info,tower_http=info")))
        .init();

    let db = db::connect(&config.database_url).await?;
    tokio::fs::create_dir_all(&config.upload_dir).await?;
    let mailer = Mailer::new(config.smtp_url.as_deref(), &config.mail_from)?;
    let state = AppState { db, config: Arc::new(config.clone()), mailer };

    jobs::spawn(state.clone());

    let app = router(state);
    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    tracing::info!("Mantalia escuchando en http://{}", config.bind_addr);
    axum::serve(listener, app).await?;
    Ok(())
}

fn router(state: AppState) -> Router {
    let static_dir = state.config.static_dir.clone();
    // Las rutas del panel las resuelve el navegador: todas abren su index.html.
    let panel_dir = &state.config.panel_dir;
    let panel = ServeDir::new(panel_dir).fallback(ServeFile::new(panel_dir.join("index.html")));
    // Solo los formularios con archivos aceptan cuerpos grandes.
    let uploads = DefaultBodyLimit::max(25 * 1024 * 1024);
    Router::new()
        // Público
        .route("/", get(public::home))
        .route("/login", get(public::login_page).post(public::login))
        .route("/register", get(public::register_page).post(public::register))
        .route("/logout", post(public::logout))
        .route("/forgot-password", get(public::forgot_page).post(public::forgot))
        .route("/reset-password/{token}", get(public::reset_page).post(public::reset))
        .route("/invitation/{token}", get(public::invitation_page).post(public::accept_invitation))
        // Cuentas
        .route("/accounts", get(moved::accounts))
        .route("/accounts/new", get(accounts::new_page).post(accounts::create))
        .route("/accounts/{id}/switch", post(accounts::switch))
        .route("/select-vehicle", post(accounts::select_vehicle))
        // Registros
        .route("/entries/new", get(entries::choose_kind))
        .route("/entries/new/{kind}", get(entries::new_page).post(entries::create).layer(uploads))
        .route("/entries/{id}", get(entries::show).post(entries::update).layer(uploads))
        .route("/entries/{id}/edit", get(entries::edit_page))
        .route("/entries/{id}/delete", post(entries::delete))
        .route("/entries/{id}/attachments", post(entries::upload).layer(uploads))
        .route("/attachments/{id}", get(entries::download))
        .route("/attachments/{id}/delete", post(entries::delete_attachment))
        .route("/catalog-quick-add", post(lists::quick_add))
        // Lo que ahora va en el panel
        .route("/history", get(moved::history))
        .route("/reports", get(moved::reports))
        .route("/reports/{tab}", get(moved::report))
        .route("/vehicles", get(moved::vehicles))
        .route("/vehicles/new", get(moved::new_vehicle))
        .route("/vehicles/{id}/edit", get(moved::edit_vehicle))
        .route("/reminders", get(moved::reminders))
        .route("/reminders/new", get(moved::new_reminder))
        .route("/reminders/{id}/edit", get(moved::edit_reminder))
        .route("/members", get(moved::members))
        .route("/members/new", get(moved::new_member))
        .route("/members/{id}/edit", get(moved::edit_member))
        .route("/settings/profiles", get(moved::profiles))
        .route("/settings/profiles/new", get(moved::new_profile))
        .route("/settings/profiles/{id}", get(moved::edit_profile))
        // Configuración
        .route("/settings", get(moved::settings))
        .route("/settings/account", get(moved::my_user))
        .route("/settings/list/{kind}", get(moved::list))
        .route("/settings/files", get(moved::files))
        .route("/settings/audit", get(moved::changes))
        .route("/settings/forms", get(moved::forms))
        .route("/settings/forms/new", get(moved::new_form))
        .route("/settings/forms/{id}", get(moved::edit_form))
        // Panel de operación
        .route("/api/account", get(api::show_account))
        .route("/api/onboarding/dismiss", post(api::dismiss_onboarding))
        .route("/api/history", get(history::page))
        .route("/api/reports/{tab}", get(reports::page))
        .route("/api/fleet", get(api::load))
        .route("/api/fleet/actions", post(api::apply))
        .route("/api/entries/{id}/attachments", post(api::upload).layer(uploads))
        .route("/api/attachments/{id}", axum::routing::delete(api::delete_attachment))
        .route("/api/members", get(members::list).post(members::create))
        .route("/api/members/{id}", axum::routing::put(members::update).delete(members::delete))
        .route("/api/members/{id}/invite", post(members::invite))
        .route("/api/profiles", get(profiles::list).post(profiles::create))
        .route("/api/profiles/{id}", axum::routing::put(profiles::update).delete(profiles::delete))
        .route("/api/me", get(me::show).put(me::save).delete(me::delete))
        .route("/api/me/password", axum::routing::put(me::change_password))
        .route("/api/settings", get(settings::show).put(settings::save))
        .route("/api/files", get(settings::files))
        .route("/api/changes", get(settings::changes))
        .route("/api/lists/{kind}", get(lists::list).post(lists::create))
        .route("/api/lists/{kind}/{id}", axum::routing::put(lists::update).delete(lists::delete))
        .route("/api/checklist-forms", get(checklists::forms).post(checklists::create_form))
        .route("/api/checklist-forms/{id}", axum::routing::put(checklists::update_form).delete(checklists::delete_form))
        .route("/api/checklists/new", get(checklists::fillable))
        .route("/api/checklists/{id}", get(checklists::show))
        .route("/api/{*path}", any(api::not_found))
        .nest_service("/panel", panel)
        .nest_service("/static", ServeDir::new(static_dir))
        .fallback(fallback)
        .layer(DefaultBodyLimit::max(1024 * 1024))
        .layer(middleware::from_fn(html_headers))
        .layer(middleware::from_fn_with_state(state.clone(), same_origin))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            header::HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::REFERRER_POLICY,
            header::HeaderValue::from_static("same-origin"),
        ))
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn fallback() -> Response {
    error::AppError::NotFound.into_response()
}

/// Solo contenido propio: si alguien lograra inyectar HTML, no podría cargar
/// scripts ajenos ni meter la página en un marco.
const CSP: &str = "default-src 'self'; img-src 'self' data:; style-src 'self' 'unsafe-inline'; object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// Cabeceras de las páginas HTML. Además, el mensaje de un solo uso se borra
/// cuando una página ya lo mostró.
async fn html_headers(req: Request, next: Next) -> Response {
    let had_flash = req
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|h| h.to_str().ok())
        .any(|c| c.contains(auth::FLASH_COOKIE));
    let mut res = next.run(req).await;
    let is_html = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|h| h.to_str().ok())
        .map(|c| c.starts_with("text/html"))
        .unwrap_or(false);
    if is_html {
        res.headers_mut().insert(header::CONTENT_SECURITY_POLICY, header::HeaderValue::from_static(CSP));
        // Tras publicar una versión nueva, el navegador no debe abrir la página anterior.
        res.headers_mut().entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-cache"));
    }
    if had_flash && is_html && !res.status().is_redirection() {
        let already = res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|h| h.to_str().ok())
            .any(|c| c.starts_with(auth::FLASH_COOKIE));
        if !already {
            if let Ok(v) = header::HeaderValue::from_str(&format!("{}=; Path=/; Max-Age=0; SameSite=Lax", auth::FLASH_COOKIE)) {
                res.headers_mut().append(header::SET_COOKIE, v);
            }
        }
    }
    res
}

/// Protección CSRF: los formularios solo se aceptan desde el mismo sitio.
async fn same_origin(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if req.method() != Method::GET && req.method() != Method::HEAD {
        let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .or_else(|| req.headers().get(header::REFERER))
            .and_then(|h| h.to_str().ok());
        if let Some(origin) = origin {
            let origin_host = origin.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
            let base_host = state.config.base_url.split("://").nth(1).unwrap_or("").split('/').next().unwrap_or("");
            if origin_host != host && origin_host != base_host {
                return (StatusCode::FORBIDDEN, "Solicitud rechazada: origen no permitido.").into_response();
            }
        }
        if req.headers().get("sec-fetch-site").and_then(|h| h.to_str().ok()) == Some("cross-site") {
            return (StatusCode::FORBIDDEN, "Solicitud rechazada: origen no permitido.").into_response();
        }
    }
    next.run(req).await
}
