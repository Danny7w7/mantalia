//! Cuentas (espacios de trabajo): crear, cambiar y elegir vehículo.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use uuid::Uuid;

use super::{done, render};
use crate::auth::{Ctx, UserSession};
use crate::db;
use crate::error::{AppError, AppResult};
use crate::forms::{FormErrors, FormValues};
use crate::models::account::{self, Country, UserAccount};
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

#[derive(Template)]
#[template(path = "accounts/new.html")]
struct NewAccountPage {
    user_name: String,
    first: bool,
    countries: Vec<Country>,
    v: FormValues,
    errors: FormErrors,
}

pub async fn new_page(State(state): State<AppState>, session: UserSession) -> AppResult<Response> {
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    let countries = account::countries(&mut tx).await?;
    let accounts = account::for_user(&mut tx, session.user.id).await?;
    tx.commit().await?;
    let mut v = FormValues::default();
    v.set("country", "CO");
    if accounts.is_empty() {
        v.set("name", format!("Vehículos de {}", session.user.name.split_whitespace().next().unwrap_or("")));
    }
    Ok(render(&NewAccountPage {
        user_name: session.user.name,
        first: accounts.is_empty(),
        countries,
        v,
        errors: FormErrors::default(),
    })?
    .into_response())
}

pub async fn create(
    State(state): State<AppState>,
    session: UserSession,
    jar: CookieJar,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    let mut errors = FormErrors::default();
    let name = v.get("name").trim().to_string();
    if name.is_empty() {
        errors.add("name", "Escribe un nombre para la cuenta.");
    }
    let country = account::country(&mut tx, v.get("country")).await?;
    if country.is_none() {
        errors.add("country", "Elige un país.");
    }
    if errors.any() {
        let countries = account::countries(&mut tx).await?;
        let first = account::for_user(&mut tx, session.user.id).await?.is_empty();
        return Ok(render(&NewAccountPage { user_name: session.user.name, first, countries, v, errors })?.into_response());
    }
    let country = country.expect("validado arriba");
    let id = account::create(&mut tx, session.user.id, &session.user.name, &session.user.email, &name, &country).await?;
    sqlx::query("UPDATE sessions SET account_id = $2, vehicle_id = NULL WHERE token_hash = $1")
        .bind(&session.token_hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done(jar, "Cuenta creada. Ahora agrega tu primer vehículo.", "/vehicles/new").into_response())
}

#[derive(Template)]
#[template(path = "accounts/list.html")]
struct AccountsPage {
    ctx: Ctx,
    nav: &'static str,
    accounts: Vec<UserAccount>,
}

pub async fn list(ctx: Ctx) -> AppResult<Response> {
    let accounts = ctx.accounts.clone();
    Ok(render(&AccountsPage { ctx, nav: "settings", accounts })?.into_response())
}

pub async fn switch(
    State(state): State<AppState>,
    session: UserSession,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
    let accounts = account::for_user(&mut tx, session.user.id).await?;
    let target = accounts.iter().find(|a| a.id == id && a.active).ok_or(AppError::NotFound)?;
    sqlx::query("UPDATE sessions SET account_id = $2, vehicle_id = NULL WHERE token_hash = $1")
        .bind(&session.token_hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done(jar, &format!("Ahora estás en «{}».", target.name), "/history").into_response())
}

/// Cambia el vehículo elegido arriba ("all" = todos los vehículos).
pub async fn select_vehicle(
    State(state): State<AppState>,
    ctx: Ctx,
    headers: HeaderMap,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let choice = v.get("vehicle");
    let vehicle_id = if choice == "all" {
        Uuid::nil()
    } else {
        let id = crate::forms::parse_uuid(choice)?;
        ctx.vehicle(id)?;
        id
    };
    sqlx::query("UPDATE sessions SET vehicle_id = $2 WHERE token_hash = $1")
        .bind(&ctx.token_hash)
        .bind(vehicle_id)
        .execute(&state.db)
        .await?;
    let back = v
        .text("next")
        .filter(|n| n.starts_with('/') && !n.starts_with("//"))
        .or_else(|| {
            headers
                .get("referer")
                .and_then(|h| h.to_str().ok())
                .and_then(|r| r.split_once("://").map(|(_, rest)| rest))
                .and_then(|rest| rest.find('/').map(|i| rest[i..].to_string()))
        })
        .unwrap_or_else(|| "/history".into());
    Ok(Redirect::to(&back).into_response())
}

pub async fn dismiss_onboarding(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    account::dismiss_onboarding(&mut tx, ctx.account.id).await?;
    tx.commit().await?;
    Ok(Redirect::to("/history").into_response())
}
