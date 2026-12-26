//! API de los usuarios de la cuenta: conductores, gestores y administradores.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::Json;
use chrono::{Duration, NaiveDate, Utc};
use mantalia_core::permissions::{Action, Module, VehicleScope};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, optional, required, valid_date, ApiError};
use crate::auth::{self, Ctx};
use crate::error::{in_use_error, AppError, AppResult};
use crate::forms::valid_email;
use crate::models::member::{self, MemberInput, MemberRow, ProfileRow};
use crate::models::user;
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: Uuid,
    name: String,
    document_id: String,
    email: String,
    phone: String,
    license_number: String,
    license_category: String,
    license_expires_on: Option<NaiveDate>,
    profile_id: Uuid,
    /// Solo los que ve quien consulta.
    vehicles: Vec<Uuid>,
    active: bool,
    /// `yes` ya entra, `pending` tiene una invitación sin aceptar y `no` es solo conductor.
    access: &'static str,
    is_owner: bool,
    is_me: bool,
    /// No se puede tocar a quien tiene más permisos que uno.
    manageable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfileOption {
    id: Uuid,
    name: String,
    description: &'static str,
    /// Solo ve los vehículos que se le asignan.
    assigned: bool,
    /// El que lleva un conductor nuevo.
    driver: bool,
    /// Si quien consulta lo puede dar.
    grantable: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    members: Vec<Item>,
    profiles: Vec<ProfileOption>,
}

pub async fn list(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Page>, ApiError> {
    Ok(Json(page(&state, &ctx?).await?))
}

pub(crate) async fn page(state: &AppState, ctx: &Ctx) -> AppResult<Page> {
    ctx.require(Module::Members, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = member::list(&mut tx, ctx.account.id).await?;
    let profiles = member::profiles(&mut tx).await?;
    let assigned = member::assigned_vehicles(&mut tx).await?;
    tx.commit().await?;
    let profiles: Vec<ProfileOption> = profiles
        .into_iter()
        .map(|p| ProfileOption {
            id: p.id,
            description: p.description(),
            assigned: p.vehicle_scope() == VehicleScope::Assigned,
            driver: p.system_key.as_deref() == Some("driver"),
            grantable: ctx.can_grant(&p),
            name: p.name,
        })
        .collect();
    let members = rows
        .into_iter()
        .map(|m| Item {
            vehicles: assigned
                .iter()
                .filter(|(member, vehicle)| *member == m.id && sees(ctx, *vehicle))
                .map(|(_, vehicle)| *vehicle)
                .collect(),
            access: match (m.has_login, m.user_id) {
                (true, _) => "yes",
                (false, Some(_)) => "pending",
                (false, None) => "no",
            },
            manageable: profiles.iter().any(|p| p.id == m.profile_id && p.grantable),
            is_me: m.id == ctx.member.id,
            id: m.id,
            name: m.name,
            document_id: m.document_id.unwrap_or_default(),
            email: m.email.unwrap_or_default(),
            phone: m.phone.unwrap_or_default(),
            license_number: m.license_number.unwrap_or_default(),
            license_category: m.license_category.unwrap_or_default(),
            license_expires_on: m.license_expires_on,
            profile_id: m.profile_id,
            active: m.active,
            is_owner: m.is_owner,
        })
        .collect();
    Ok(Page { members, profiles })
}

fn sees(ctx: &Ctx, vehicle: Uuid) -> bool {
    ctx.vehicles.iter().any(|v| v.id == vehicle)
}

/// Nadie puede cambiar a un usuario que tiene más permisos que él.
pub async fn require_manageable(tx: &mut sqlx::PgConnection, ctx: &Ctx, m: &MemberRow) -> AppResult<()> {
    let p = member::profile(tx, m.profile_id).await?;
    if ctx.can_grant(&p) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

/// La ficha de una persona.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    name: String,
    document_id: String,
    email: String,
    phone: String,
    license_number: String,
    license_category: String,
    license_expires_on: Option<NaiveDate>,
    profile_id: Uuid,
    vehicles: Vec<Uuid>,
    active: bool,
    /// Enviarle el acceso al correo, si todavía no entra.
    invite: bool,
}

/// Cómo salió el correo con el acceso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Invitation {
    None,
    Sent,
    /// Lo demás sí se guardó.
    Failed,
    /// Este servidor no tiene correo configurado: el mensaje solo quedó en el log.
    Off,
}

#[derive(Serialize)]
pub struct Saved {
    invitation: Invitation,
}

struct Parsed {
    input: MemberInput,
    profile: ProfileRow,
    vehicles: Vec<Uuid>,
    invite: bool,
}

async fn parse(tx: &mut sqlx::PgConnection, ctx: &Ctx, form: Form) -> AppResult<Parsed> {
    let email = optional(Some(&form.email), 200, "el correo")?.map(|e| e.to_lowercase());
    if email.as_deref().is_some_and(|e| !valid_email(e)) {
        return Err(AppError::BadRequest("el correo no es válido".into()));
    }
    if form.invite && email.is_none() {
        return Err(AppError::BadRequest("para enviar el acceso hace falta el correo".into()));
    }
    if let Some(date) = form.license_expires_on {
        valid_date(date)?;
    }
    let profile = member::profile(tx, form.profile_id).await?;
    let mut vehicles = form.vehicles;
    vehicles.retain(|id| sees(ctx, *id));
    vehicles.sort();
    vehicles.dedup();
    let input = MemberInput {
        user_id: None,
        accepted: false,
        profile_id: profile.id,
        is_owner: false,
        name: required(&form.name, 120, "el nombre")?,
        document_id: optional(Some(&form.document_id), 40, "el documento")?,
        email,
        phone: optional(Some(&form.phone), 40, "el teléfono")?,
        license_number: optional(Some(&form.license_number), 40, "el número de la licencia")?,
        license_category: optional(Some(&form.license_category), 40, "la categoría")?,
        license_expires_on: form.license_expires_on,
        active: form.active,
    };
    Ok(Parsed { input, profile, vehicles, invite: form.invite })
}

fn repeated_email(e: sqlx::Error) -> AppError {
    let code = e.as_database_error().and_then(|d| d.code()).map(|c| c.to_string());
    if code.as_deref() == Some("23505") {
        return AppError::BadRequest("ese correo ya pertenece a otro usuario de esta cuenta".into());
    }
    e.into()
}

/// El usuario de ese correo y si ya puede entrar. Solo entra de una vez quien comprobó
/// que el correo es suyo; cualquiera puede registrarse con uno ajeno.
async fn link_user(tx: &mut sqlx::PgConnection, account_id: Uuid, member_id: Option<Uuid>, email: &str, name: &str) -> AppResult<(Uuid, bool)> {
    let (user_id, accepted) = match user::lock_by_email(&mut *tx, email).await? {
        Some(u) => (u.id, u.verified && u.password_hash.is_some()),
        None => (user::create(&mut *tx, email, name, None).await?, false),
    };
    let taken = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM members WHERE account_id = $1 AND user_id = $2 AND ($3::uuid IS NULL OR id <> $3))",
    )
    .bind(account_id)
    .bind(user_id)
    .bind(member_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::BadRequest("ese correo ya pertenece a otro usuario de esta cuenta".into()));
    }
    Ok((user_id, accepted))
}

/// Envía el acceso: aviso si ya puede entrar, o un enlace para demostrar que el correo es suyo.
/// Siempre al correo con el que entra el usuario: el enlace da acceso a su cuenta.
async fn send_access(state: &AppState, ctx: &Ctx, user_id: Uuid, accepted: bool, name: &str) -> AppResult<Invitation> {
    let mut tx = ctx.tx(&state.db).await?;
    let u = user::by_id(&mut tx, user_id).await?;
    let body = if accepted {
        tx.commit().await?;
        format!(
            "Hola, {name}.\n\n{} te agregó a la cuenta «{}» en Mantalia.\n\nEntra con tu correo y contraseña de siempre: {}/login\n",
            ctx.member.name, ctx.account.name, state.config.base_url
        )
    } else {
        let (token, hash) = auth::new_token();
        sqlx::query("INSERT INTO user_tokens (token_hash, user_id, purpose, expires_at) VALUES ($1, $2, 'invitation', $3)")
            .bind(hash)
            .bind(user_id)
            .bind(Utc::now() + Duration::days(7))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        format!(
            "Hola, {name}.\n\n{} te invitó a la cuenta «{}» en Mantalia, para llevar el control de los vehículos.\n\nPara entrar, crea tu contraseña con este enlace (vence en 7 días):\n{}/invitation/{token}\n",
            ctx.member.name, ctx.account.name, state.config.base_url
        )
    };
    let sent = state.mailer.send(&u.email, &format!("Acceso a «{}» en Mantalia", ctx.account.name), &body).await;
    Ok(match sent {
        _ if !state.mailer.configured() => Invitation::Off,
        true => Invitation::Sent,
        false => Invitation::Failed,
    })
}

pub async fn create(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    form: Result<Json<Form>, JsonRejection>,
) -> Result<Json<Saved>, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Members, Action::Create)?;
    let mut tx = ctx.tx(&state.db).await?;
    let Parsed { mut input, profile, vehicles, invite } = parse(&mut tx, &ctx, body(form)?).await?;
    if !ctx.can_grant(&profile) {
        return Err(AppError::Forbidden.into());
    }
    if let (true, Some(email)) = (invite, input.email.as_deref()) {
        let (user_id, accepted) = link_user(&mut tx, ctx.account.id, None, email, &input.name).await?;
        (input.user_id, input.accepted) = (Some(user_id), accepted);
    }
    let id = member::insert(&mut tx, ctx.account.id, &input).await.map_err(repeated_email)?;
    member::set_vehicles(&mut tx, ctx.account.id, id, &vehicles).await?;
    tx.commit().await?;
    let invitation = match input.user_id {
        Some(user_id) => send_access(&state, &ctx, user_id, input.accepted, &input.name).await?,
        None => Invitation::None,
    };
    Ok(Json(Saved { invitation }))
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    form: Result<Json<Form>, JsonRejection>,
) -> Result<Json<Saved>, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Members, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let existing = member::get(&mut tx, ctx.account.id, id).await?;
    require_manageable(&mut tx, &ctx, &existing).await?;
    let Parsed { mut input, profile, mut vehicles, invite } = parse(&mut tx, &ctx, body(form)?).await?;
    if existing.is_owner {
        // El dueño siempre es administrador y está activo.
        input.profile_id = existing.profile_id;
        input.active = true;
    } else if !ctx.can_grant(&profile) {
        return Err(AppError::Forbidden.into());
    }
    if id == ctx.member.id && !input.active {
        return Err(AppError::BadRequest("no puedes desactivarte a ti mismo".into()).into());
    }
    // Las asignaciones a vehículos que este usuario no ve se conservan.
    vehicles.extend(member::vehicle_ids(&mut tx, id).await?.into_iter().filter(|v| !sees(&ctx, *v)));
    // Si cambia el correo de una invitación pendiente, esa invitación ya no vale:
    // el usuario anterior pertenece al correo anterior.
    input.user_id = existing.user_id.filter(|_| existing.has_login || input.email == existing.email);
    input.accepted = existing.has_login;
    let invite = invite && !existing.has_login;
    if let (true, Some(email)) = (invite, input.email.as_deref()) {
        let (user_id, accepted) = link_user(&mut tx, ctx.account.id, Some(id), email, &input.name).await?;
        (input.user_id, input.accepted) = (Some(user_id), accepted);
    }
    member::update(&mut tx, ctx.account.id, id, &input).await.map_err(repeated_email)?;
    member::set_vehicles(&mut tx, ctx.account.id, id, &vehicles).await?;
    tx.commit().await?;
    let invitation = match input.user_id {
        Some(user_id) if invite => send_access(&state, &ctx, user_id, input.accepted, &input.name).await?,
        _ => Invitation::None,
    };
    Ok(Json(Saved { invitation }))
}

pub async fn invite(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Saved>, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Members, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let m = member::get(&mut tx, ctx.account.id, id).await?;
    require_manageable(&mut tx, &ctx, &m).await?;
    if m.has_login {
        return Err(AppError::BadRequest("este usuario ya tiene acceso".into()).into());
    }
    if !m.active {
        return Err(AppError::BadRequest("primero activa a este usuario".into()).into());
    }
    let email = m.email.as_deref().ok_or_else(|| AppError::BadRequest("este usuario no tiene correo".into()))?;
    let (user_id, accepted) = link_user(&mut tx, ctx.account.id, Some(id), email, &m.name).await?;
    sqlx::query("UPDATE members SET user_id = $2, accepted = $3 WHERE id = $1").bind(id).bind(user_id).bind(accepted).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(Saved { invitation: send_access(&state, &ctx, user_id, accepted, &m.name).await? }))
}

pub async fn delete(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<axum::http::StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Members, Action::Delete)?;
    if id == ctx.member.id {
        return Err(AppError::BadRequest("no puedes borrarte a ti mismo".into()).into());
    }
    let mut tx = ctx.tx(&state.db).await?;
    let m = member::get(&mut tx, ctx.account.id, id).await?;
    if m.is_owner {
        return Err(AppError::BadRequest("el dueño de la cuenta no se puede borrar".into()).into());
    }
    require_manageable(&mut tx, &ctx, &m).await?;
    member::delete(&mut tx, ctx.account.id, id).await.map_err(|e| match in_use_error(e, "") {
        AppError::BadRequest(_) => AppError::BadRequest(
            "no se puede borrar porque tiene contratos. Puedes desactivarlo para que no entre".into(),
        ),
        other => other,
    })?;
    tx.commit().await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}
