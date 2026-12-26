mod auth;
mod config;
mod db;
mod error;
mod fmt;
mod forms;
mod handlers;
mod jobs;
mod limits;
mod mail;
mod models;
mod stats;
mod views;

use std::sync::Arc;

use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{header, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, delete, get, patch, post, put};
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
    pub limits: limits::Limits,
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
    let state = AppState { db, config: Arc::new(config.clone()), mailer, limits: Default::default() };

    jobs::spawn(state.clone());

    let app = router(state);
    let listener = tokio::net::TcpListener::bind(&config.bind_addr).await?;
    tracing::info!("Mantalia escuchando en http://{}", config.bind_addr);
    axum::serve(listener, app.into_make_service_with_connect_info::<std::net::SocketAddr>()).await?;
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
        .route("/attachments/{id}", get(entries::download))
        // Lo que ahora va en el panel
        .route("/entries/new", get(moved::home))
        .route("/entries/new/{kind}", get(moved::new_entry))
        .route("/entries/{id}", get(moved::entry))
        .route("/entries/{id}/edit", get(moved::entry))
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
        .route("/api/accounts", post(accounts::add))
        .route("/api/countries", get(accounts::countries))
        .route("/api/entries/{id}", get(entries::show).delete(entries::delete))
        .route("/api/entries/{id}/attachments", post(api::upload).layer(uploads.clone()))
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
        .route("/api/checklist-forms/{id}", put(checklists::update_form).delete(checklists::delete_form))
        .route("/api/checklists/new", get(checklists::fillable))
        .route("/api/checklists/{id}", get(checklists::show))
        .route("/api/api-keys", get(api_keys::list).post(api_keys::create))
        .route("/api/api-keys/{id}", put(api_keys::update).delete(api_keys::delete))
        // API externa v1 (Bearer mnt_... + Idempotency-Key)
        .route("/api/v1/health", get(v1::health))
        .route("/api/v1/summary", get(v1::summary))
        .route("/api/v1/fleet", get(v1::fleet))
        .route("/api/v1/actions", post(v1::batch_actions))
        .route("/api/v1/vehicles", get(v1::list_vehicles).post(v1::create_vehicle))
        .route("/api/v1/vehicles/{id}", get(v1::get_vehicle).patch(v1::patch_vehicle).delete(v1::delete_vehicle))
        .route("/api/v1/drivers", get(v1::list_drivers).post(v1::create_driver))
        .route("/api/v1/drivers/{id}", get(v1::get_driver).patch(v1::patch_driver).delete(members::delete))
        .route("/api/v1/contracts", get(v1::list_contracts).post(v1::create_contract))
        .route("/api/v1/contracts/{id}", get(v1::get_contract).patch(v1::patch_contract).delete(v1::delete_contract))
        .route("/api/v1/contracts/{id}/charges", post(v1::create_contract_charge))
        .route("/api/v1/contracts/{id}/charges/{charge_id}", delete(v1::delete_contract_charge))
        .route("/api/v1/payments", get(v1::list_payments).post(v1::create_payment))
        .route("/api/v1/payments/{id}", get(v1::get_payment).patch(v1::patch_payment).delete(v1::delete_payment))
        .route("/api/v1/expenses", get(v1::list_expenses).post(v1::create_expense))
        .route("/api/v1/expenses/{id}", get(v1::get_expense).patch(v1::patch_expense).delete(v1::delete_expense))
        .route("/api/v1/refuels", get(v1::list_refuels).post(v1::create_refuel))
        .route("/api/v1/refuels/{id}", get(v1::get_refuel).patch(v1::patch_refuel).delete(v1::delete_refuel))
        .route("/api/v1/maintenance", get(v1::list_maintenance).post(v1::create_maintenance))
        .route(
            "/api/v1/maintenance/{id}",
            get(v1::get_maintenance).patch(v1::patch_maintenance).delete(v1::delete_maintenance),
        )
        .route("/api/v1/plans", get(v1::list_plans).post(v1::create_plan))
        .route("/api/v1/plans/{id}", get(v1::get_plan).patch(v1::patch_plan).delete(v1::delete_plan))
        .route("/api/v1/documents", get(v1::list_documents).post(v1::create_document))
        .route(
            "/api/v1/documents/{id}",
            get(v1::get_document).patch(v1::patch_document).delete(v1::delete_document),
        )
        .route("/api/v1/readings", get(v1::list_readings).post(v1::create_reading))
        .route("/api/v1/readings/{id}", get(v1::get_reading).patch(v1::patch_reading).delete(v1::delete_reading))
        .route("/api/v1/trips", get(v1::list_trips).post(v1::create_trip))
        .route("/api/v1/trips/{id}", get(v1::get_trip).patch(v1::patch_trip).delete(v1::delete_trip))
        .route("/api/v1/checklist-forms", get(checklists::forms).post(checklists::create_form))
        .route(
            "/api/v1/checklist-forms/{id}",
            get(v1::get_form).put(checklists::update_form).patch(v1::patch_form).delete(checklists::delete_form),
        )
        .route("/api/v1/checklists", get(v1::list_checklists).post(v1::create_checklist))
        .route(
            "/api/v1/checklists/{id}",
            get(checklists::show).patch(v1::patch_checklist).delete(v1::delete_checklist),
        )
        .route("/api/v1/entries/{id}", get(entries::show).delete(entries::delete))
        .route("/api/v1/entries/{id}/attachments", post(v1::upload_attachment).layer(uploads.clone()))
        .route("/api/v1/attachments/{id}", get(entries::download).delete(v1::delete_attachment))
        .route("/api/v1/lists/{kind}", get(v1::list_catalog).post(v1::create_catalog_item))
        .route("/api/v1/lists/{kind}/{id}", patch(v1::patch_catalog_item).delete(v1::delete_catalog_item))
        .route("/api/v1/history", get(history::page))
        .route("/api/v1/reports/{tab}", get(reports::page))
        .route("/api/v1/members", get(members::list).post(members::create))
        .route(
            "/api/v1/members/{id}",
            get(v1::get_member).put(members::update).patch(v1::patch_member).delete(members::delete),
        )
        .route("/api/v1/members/{id}/invite", post(members::invite))
        .route("/api/v1/profiles", get(profiles::list).post(profiles::create))
        .route(
            "/api/v1/profiles/{id}",
            get(v1::get_profile).put(profiles::update).patch(v1::patch_profile).delete(profiles::delete),
        )
        .route("/api/v1/settings", get(settings::show).patch(v1::patch_settings))
        .route("/api/v1/files", get(settings::files))
        .route("/api/v1/changes", get(settings::changes))
        .route("/api/v1/{*path}", any(v1::not_found))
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

/// Cabeceras de las páginas HTML y respuestas JSON de la API.
async fn html_headers(req: Request, next: Next) -> Response {
    let is_api = req.uri().path().starts_with("/api/");
    let mut res = next.run(req).await;
    if is_api {
        res.headers_mut().entry(header::CACHE_CONTROL).or_insert(header::HeaderValue::from_static("no-store"));
    }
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
    res
}

/// Protección CSRF: los formularios con sesión solo se aceptan desde el mismo sitio.
/// Las peticiones autenticadas con cabecera `Authorization: Bearer ...` no usan cookies.
async fn same_origin(State(state): State<AppState>, req: Request, next: Next) -> Response {
    if req.method() != Method::GET && req.method() != Method::HEAD && !req.headers().contains_key(header::AUTHORIZATION) {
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
