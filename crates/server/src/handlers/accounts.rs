//! Cuentas (espacios de trabajo): crear y cambiar de una a otra.

use askama::Template;
use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, Json};
use serde::Deserialize;
use uuid::Uuid;

use super::api::{body, required, ApiError};
use super::{render, PANEL};
use crate::auth::UserSession;
use crate::db::{self, Tx};
use crate::error::{AppError, AppResult};
use crate::forms::{FormErrors, FormValues};
use crate::models::account::{self, Country};
use crate::models::member;
use crate::views::Opt;
use crate::AppState;

const MAX_NAME: usize = 120;

type Pairs = Form<Vec<(String, String)>>;

#[derive(Template)]
#[template(path = "accounts/new.html")]
struct NewAccountPage {
    user_name: String,
    /// El correo al que le llegó una invitación que no ha aceptado.
    invited: Option<String>,
    countries: Vec<Country>,
    v: FormValues,
    errors: FormErrors,
}

async fn page(tx: &mut Tx, session: UserSession, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let countries = account::countries(tx).await?;
    let invited = !member::pending(tx, session.user.id).await?.is_empty();
    let invited = invited.then_some(session.user.email);
    Ok(render(&NewAccountPage { user_name: session.user.name, invited, countries, v, errors })?.into_response())
}

/// La primera cuenta de un usuario. Sin ella, el panel no tiene qué mostrar.
pub async fn new_page(State(state): State<AppState>, session: UserSession) -> AppResult<Response> {
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    if account::for_user(&mut tx, session.user.id).await?.iter().any(|a| a.active) {
        return Ok(Redirect::to(&format!("{PANEL}configuracion/cuentas?new=account")).into_response());
    }
    let mut v = FormValues::default();
    v.set("country", "CO");
    v.set("name", format!("Vehículos de {}", session.user.name.split_whitespace().next().unwrap_or("")));
    page(&mut tx, session, v, FormErrors::default()).await
}

pub async fn create(State(state): State<AppState>, session: UserSession, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    let mut errors = FormErrors::default();
    let name = v.get("name").trim();
    if name.is_empty() {
        errors.add("name", "Escribe un nombre para la cuenta.");
    } else if name.chars().count() > MAX_NAME {
        errors.add("name", "El nombre es demasiado largo.");
    }
    let Some(country) = account::country(&mut tx, v.get("country")).await? else {
        errors.add("country", "Elige un país.");
        return page(&mut tx, session, v, errors).await;
    };
    if errors.any() {
        return page(&mut tx, session, v, errors).await;
    }
    open(&mut tx, &session, name, &country).await?;
    tx.commit().await?;
    Ok(Redirect::to(PANEL).into_response())
}

/// Crea la cuenta y pasa la sesión a ella.
async fn open(tx: &mut Tx, session: &UserSession, name: &str, country: &Country) -> AppResult<()> {
    let user = &session.user;
    let id = account::create(tx, user.id, &user.name, &user.email, name, country).await?;
    enter(tx, session, id).await
}

async fn enter(tx: &mut Tx, session: &UserSession, id: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE sessions SET account_id = $2 WHERE token_hash = $1")
        .bind(&session.token_hash)
        .bind(id)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn countries(
    State(state): State<AppState>,
    session: Result<UserSession, AppError>,
) -> Result<Json<Vec<Opt>>, ApiError> {
    let mut tx = db::scoped(&state.db, None, Some(session?.user.id)).await.map_err(AppError::from)?;
    let countries = account::countries(&mut tx).await.map_err(AppError::from)?;
    Ok(Json(countries.into_iter().map(|c| Opt::new(c.code, format!("{} · {}", c.name, c.currency_code))).collect()))
}

#[derive(Deserialize)]
pub struct NewAccount {
    name: String,
    country: String,
}

/// Otra cuenta, desde el panel.
pub async fn add(
    State(state): State<AppState>,
    session: Result<UserSession, AppError>,
    sent: Result<Json<NewAccount>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let session = session?;
    let form = body(sent)?;
    let name = required(&form.name, MAX_NAME, "el nombre")?;
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await.map_err(AppError::from)?;
    let country = account::country(&mut tx, &form.country).await.map_err(AppError::from)?;
    let country = country.ok_or_else(|| AppError::BadRequest("elige un país".into()))?;
    open(&mut tx, &session, &name, &country).await?;
    tx.commit().await.map_err(AppError::from)?;
    Ok(StatusCode::CREATED)
}

pub async fn switch(
    State(state): State<AppState>,
    session: UserSession,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    let accounts = account::for_user(&mut tx, session.user.id).await?;
    if !accounts.iter().any(|a| a.id == id && a.active) {
        return Err(AppError::NotFound);
    }
    enter(&mut tx, &session, id).await?;
    tx.commit().await?;
    Ok(Redirect::to(PANEL).into_response())
}
