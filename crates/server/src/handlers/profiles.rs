//! API de los perfiles de acceso: qué puede ver y hacer cada usuario.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use mantalia_core::permissions::{Action, DataScope, Group, Module, Permissions, Rights, VehicleScope};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, required, ApiError};
use crate::auth::Ctx;
use crate::error::{in_use_error, AppError, AppResult};
use crate::models::member;
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModuleInfo {
    key: Module,
    label: &'static str,
    /// Solo tiene permiso de ver.
    view_only: bool,
}

#[derive(Serialize)]
struct ModuleGroup {
    title: &'static str,
    modules: Vec<ModuleInfo>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Item {
    id: Uuid,
    name: String,
    description: &'static str,
    system_key: Option<String>,
    vehicle_scope: &'static str,
    data_scope: &'static str,
    permissions: Permissions,
    members: i64,
    /// Es el de quien consulta.
    mine: bool,
    can_edit: bool,
    can_delete: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    groups: Vec<ModuleGroup>,
    profiles: Vec<Item>,
    can_create: bool,
}

pub async fn list(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Page>, ApiError> {
    Ok(Json(page(&state, &ctx?).await?))
}

pub(crate) async fn page(state: &AppState, ctx: &Ctx) -> AppResult<Page> {
    ctx.require(Module::Profiles, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = member::profiles(&mut tx).await?;
    let counts: Vec<(Uuid, i64)> =
        sqlx::query_as("SELECT profile_id, count(*) FROM members GROUP BY profile_id").fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let groups = [(Group::Records, "Registros"), (Group::Catalogs, "Listas"), (Group::Admin, "Administración")]
        .into_iter()
        .map(|(group, title)| ModuleGroup {
            title,
            modules: Module::ALL
                .into_iter()
                .filter(|m| m.group() == group)
                .map(|m| ModuleInfo { key: m, label: m.label(), view_only: m.view_only() })
                .collect(),
        })
        .collect();
    let profiles = rows
        .into_iter()
        .map(|p| {
            let editable = !p.is_system() && ctx.can_grant(&p);
            Item {
                id: p.id,
                description: p.description(),
                vehicle_scope: p.vehicle_scope().as_str(),
                data_scope: p.data_scope().as_str(),
                members: counts.iter().find(|(id, _)| *id == p.id).map_or(0, |(_, n)| *n),
                mine: p.id == ctx.profile.id,
                can_edit: editable && ctx.can(Module::Profiles, Action::Edit),
                can_delete: editable && ctx.can(Module::Profiles, Action::Delete),
                name: p.name,
                system_key: p.system_key,
                permissions: p.permissions.0,
            }
        })
        .collect();
    Ok(Page { groups, profiles, can_create: ctx.can(Module::Profiles, Action::Create) })
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Vehicles {
    All,
    Assigned,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Records {
    All,
    Own,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Form {
    name: String,
    vehicle_scope: Vehicles,
    data_scope: Records,
    permissions: Permissions,
}

/// Sin «ver» no tiene sentido lo demás, y los informes solo se ven.
fn tidy(sent: &Permissions) -> Permissions {
    let mut out = Permissions::default();
    for m in Module::ALL {
        let mut r = sent.get(m);
        if m.view_only() {
            r = Rights { view: r.view, ..Rights::NONE };
        }
        r.view |= r.create || r.edit || r.delete;
        out.set(m, r);
    }
    out
}

async fn save(state: &AppState, ctx: &Ctx, id: Option<Uuid>, form: Form) -> AppResult<()> {
    let name = required(&form.name, 60, "el nombre")?;
    let vehicles = match form.vehicle_scope {
        Vehicles::All => VehicleScope::All,
        Vehicles::Assigned => VehicleScope::Assigned,
    };
    let records = match form.data_scope {
        Records::All => DataScope::All,
        Records::Own => DataScope::Own,
    };
    let permissions = tidy(&form.permissions);
    if !ctx.can_grant_rights(vehicles, records, &permissions) {
        return Err(AppError::BadRequest("no puedes dar más permisos de los que tienes".into()));
    }
    let mut tx = ctx.tx(&state.db).await?;
    if let Some(id) = id {
        let p = member::profile(&mut tx, id).await?;
        if p.is_system() || !ctx.can_grant(&p) {
            return Err(AppError::Forbidden);
        }
    }
    // Los nombres no distinguen mayúsculas.
    let taken: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM profiles WHERE lower(name) = lower($1) AND ($2::uuid IS NULL OR id <> $2))",
    )
    .bind(&name)
    .bind(id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Err(AppError::BadRequest("ya existe un perfil con ese nombre".into()));
    }
    match id {
        Some(id) => member::update_profile(&mut tx, id, &name, vehicles, records, &permissions).await?,
        None => {
            member::insert_profile(&mut tx, ctx.account.id, None, &name, vehicles, records, &permissions).await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    form: Result<Json<Form>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Profiles, Action::Create)?;
    save(&state, &ctx, None, body(form)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    form: Result<Json<Form>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Profiles, Action::Edit)?;
    save(&state, &ctx, Some(id), body(form)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Profiles, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let p = member::profile(&mut tx, id).await?;
    if p.is_system() || !ctx.can_grant(&p) {
        return Err(AppError::Forbidden.into());
    }
    member::delete_profile(&mut tx, id).await.map_err(|e| match in_use_error(e, "") {
        AppError::BadRequest(_) => {
            AppError::BadRequest("hay usuarios con este perfil. Cámbiales el perfil primero".into())
        }
        other => other,
    })?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ver_va_con_lo_demas() {
        let mut sent = Permissions::default();
        sent.set(Module::Expense, Rights { create: true, ..Rights::NONE });
        sent.set(Module::Report, Rights::ALL);
        let saved = tidy(&sent);
        assert_eq!(saved.get(Module::Expense), Rights { view: true, create: true, ..Rights::NONE });
        assert_eq!(saved.get(Module::Report), Rights { view: true, ..Rights::NONE });
        assert_eq!(saved.get(Module::Refuel), Rights::NONE);
    }
}
