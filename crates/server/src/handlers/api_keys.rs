//! Gestión de claves API desde la configuración de la cuenta (solo sesión de navegador + admin).

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, required, ApiError};
use crate::auth::Ctx;
use crate::error::AppError;
use crate::models::api_key::{self, NewApiKey};
use crate::models::member;
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKeyView {
    id: Uuid,
    name: String,
    prefix: String,
    member_id: Uuid,
    member_name: String,
    profile_name: String,
    member_active: bool,
    active: bool,
    expired: bool,
    created_at: String,
    last_used_at: Option<String>,
    expires_at: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EligibleMember {
    id: Uuid,
    name: String,
    profile_name: String,
    is_me: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    keys: Vec<ApiKeyView>,
    members: Vec<EligibleMember>,
    base_url: String,
}

pub async fn list(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Page>, ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = api_key::list(&mut tx).await?;
    let all_members = member::list(&mut tx, ctx.account.id).await?;
    let all_profiles = member::profiles(&mut tx).await?;
    tx.commit().await?;

    let now = Utc::now();
    let keys = rows
        .into_iter()
        .map(|k| ApiKeyView {
            id: k.id,
            name: k.name,
            prefix: k.prefix,
            member_id: k.member_id,
            member_name: k.member_name,
            profile_name: k.profile_name,
            member_active: k.member_active,
            active: k.active,
            expired: k.expires_at.is_some_and(|e| e <= now),
            created_at: ctx.fmt.datetime(&k.created_at),
            last_used_at: k.last_used_at.map(|t| ctx.fmt.datetime(&t)),
            expires_at: k.expires_at.map(|t| ctx.fmt.date_of(&t)),
        })
        .collect();

    let members = all_members
        .into_iter()
        .filter(|m| m.active && m.has_login && m.user_id.is_some() && (ctx.member.is_owner || !m.is_owner))
        .map(|m| {
            let profile_name = all_profiles
                .iter()
                .find(|p| p.id == m.profile_id)
                .map(|p| p.name.clone())
                .unwrap_or_default();
            EligibleMember {
                id: m.id,
                name: m.name,
                profile_name,
                is_me: m.id == ctx.member.id,
            }
        })
        .collect();

    Ok(Json(Page { keys, members, base_url: state.config.base_url.clone() }))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBody {
    name: String,
    member_id: Option<Uuid>,
    expires_in_days: Option<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatedKey {
    id: Uuid,
    name: String,
    prefix: String,
    /// Se devuelve una sola vez al crearla; el servidor solo guarda su hash SHA-256.
    token: String,
}

pub async fn create(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    sent: Result<Json<CreateBody>, JsonRejection>,
) -> Result<(StatusCode, Json<CreatedKey>), ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    ctx.require_admin()?;
    let input = body(sent)?;
    let name = required(&input.name, 100, "el nombre de la clave")?;
    let expires_at = match input.expires_in_days {
        None => None,
        Some(days) if (1..=3650).contains(&days) => Some(Utc::now() + Duration::days(days)),
        Some(_) => return Err(AppError::BadRequest("el vencimiento debe estar entre 1 y 3650 días".into()).into()),
    };

    let target_member_id = input.member_id.unwrap_or(ctx.member.id);
    let mut tx = ctx.tx(&state.db).await?;
    let target = member::get(&mut tx, ctx.account.id, target_member_id).await?;
    if !target.active || !target.has_login {
        return Err(AppError::BadRequest("elige un usuario activo que ya tenga acceso a la cuenta".into()).into());
    }
    let Some(target_user_id) = target.user_id else {
        return Err(AppError::BadRequest("ese usuario no tiene cuenta de acceso vinculada".into()).into());
    };
    if target.is_owner && !ctx.member.is_owner {
        return Err(AppError::Forbidden.into());
    }

    let (token, prefix, hash) = api_key::generate_token();
    let id = api_key::insert(
        &mut tx,
        NewApiKey {
            account_id: ctx.account.id,
            member_id: target.id,
            user_id: target_user_id,
            name: &name,
            prefix: &prefix,
            token_hash: &hash,
            expires_at,
            created_by: ctx.member.id,
        },
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, Json(CreatedKey { id, name, prefix, token })))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateBody {
    name: String,
    active: bool,
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<UpdateBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    ctx.require_admin()?;
    let input = body(sent)?;
    let name = required(&input.name, 100, "el nombre de la clave")?;
    let mut tx = ctx.tx(&state.db).await?;
    let updated = api_key::update(&mut tx, id, &name, input.active).await?;
    tx.commit().await?;
    if !updated {
        return Err(AppError::NotFound.into());
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require_session()?;
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let deleted = api_key::delete(&mut tx, id).await?;
    tx.commit().await?;
    if !deleted {
        return Err(AppError::NotFound.into());
    }
    Ok(StatusCode::NO_CONTENT)
}
