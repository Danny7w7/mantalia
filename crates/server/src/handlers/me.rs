//! API de «Mi usuario»: datos personales, contraseña y borrar el usuario.

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::CookieJar;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, optional, required, valid_date, ApiError};
use crate::auth::{self, Ctx};
use crate::error::{AppError, AppResult};
use crate::forms::valid_email;
use crate::models::{account, member, user};
use crate::AppState;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Person {
    name: String,
    /// Con el que entra.
    email: String,
    phone: String,
    license_number: String,
    license_category: String,
    license_expires_on: Option<NaiveDate>,
}

#[derive(Serialize)]
pub struct Page {
    person: Person,
    /// Las cuentas de las que es dueño: se borran con él.
    owned: Vec<String>,
}

pub async fn show(ctx: Result<Ctx, AppError>) -> Result<Json<Page>, ApiError> {
    let Ctx { user, member: m, accounts, .. } = ctx?;
    Ok(Json(Page {
        person: Person {
            name: user.name,
            email: user.email,
            phone: m.phone.unwrap_or_default(),
            license_number: m.license_number.unwrap_or_default(),
            license_category: m.license_category.unwrap_or_default(),
            license_expires_on: m.license_expires_on,
        },
        owned: accounts.into_iter().filter(|a| a.is_owner).map(|a| a.name).collect(),
    }))
}

pub async fn save(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    form: Result<Json<Person>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let p = body(form)?;
    let name = required(&p.name, 120, "el nombre")?;
    let email = required(&p.email, 200, "el correo")?.to_lowercase();
    if !valid_email(&email) {
        return Err(AppError::BadRequest("el correo no es válido".into()).into());
    }
    if let Some(date) = p.license_expires_on {
        valid_date(date)?;
    }
    let mut tx = ctx.tx(&state.db).await?;
    user::update_profile(&mut tx, ctx.user.id, &name, &email).await.map_err(taken_email)?;
    member::update_personal(
        &mut tx,
        ctx.account.id,
        ctx.member.id,
        &name,
        &email,
        optional(Some(&p.phone), 40, "el teléfono")?.as_deref(),
        optional(Some(&p.license_number), 40, "el número de la licencia")?.as_deref(),
        optional(Some(&p.license_category), 40, "la categoría")?.as_deref(),
        p.license_expires_on,
    )
    .await
    .map_err(taken_email)?;
    if email != ctx.user.email.to_lowercase() {
        // Las invitaciones pendientes eran para el correo anterior.
        user::drop_links(&mut tx, ctx.user.id).await?;
        member::settle_pending(&mut tx, ctx.user.id, false).await?;
    }
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

fn taken_email(e: sqlx::Error) -> AppError {
    let code = e.as_database_error().and_then(|d| d.code()).map(|c| c.to_string());
    if code.as_deref() == Some("23505") {
        return AppError::BadRequest("ese correo ya está en uso".into());
    }
    e.into()
}

fn check_password(state: &AppState, ctx: &Ctx, password: &str) -> AppResult<()> {
    state.limits.password(ctx.user.id)?;
    match ctx.user.password_hash.as_deref() {
        Some(hash) if auth::verify_password(password, hash) => {
            state.limits.password_ok(ctx.user.id);
            Ok(())
        }
        _ => Err(AppError::BadRequest("la contraseña actual no coincide".into())),
    }
}

#[derive(Deserialize)]
pub struct NewPassword {
    current: String,
    password: String,
}

pub async fn change_password(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    form: Result<Json<NewPassword>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    let form = body(form)?;
    check_password(&state, &ctx, &form.current)?;
    if form.password.chars().count() < 8 {
        return Err(AppError::BadRequest("usa al menos 8 caracteres".into()).into());
    }
    let hash = auth::hash_password(&form.password)?;
    let mut tx = ctx.tx(&state.db).await?;
    user::set_password(&mut tx, ctx.user.id, &hash).await?;
    // Cierra las demás sesiones.
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash <> $2")
        .bind(ctx.user.id)
        .bind(&ctx.token_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Confirmation {
    password: String,
}

/// Borra el usuario y las cuentas de las que es dueño, con sus archivos.
pub async fn delete(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    jar: CookieJar,
    form: Result<Json<Confirmation>, JsonRejection>,
) -> Result<(CookieJar, StatusCode), ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    check_password(&state, &ctx, &body(form)?.password)?;
    let owned: Vec<Uuid> = ctx.accounts.iter().filter(|a| a.is_owner).map(|a| a.id).collect();
    for id in owned {
        let mut tx = crate::db::scoped(&state.db, Some(id), Some(ctx.user.id)).await?;
        account::delete(&mut tx, id).await?;
        tx.commit().await?;
        let _ = tokio::fs::remove_dir_all(state.config.upload_dir.join(id.to_string())).await;
    }
    sqlx::query("DELETE FROM users WHERE id = $1").bind(ctx.user.id).execute(&state.db).await?;
    Ok((jar.add(auth::removal_cookie()), StatusCode::NO_CONTENT))
}
