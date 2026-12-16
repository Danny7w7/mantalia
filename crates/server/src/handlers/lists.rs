//! API de las listas de la cuenta: combustibles, gasolineras, lugares, tipos, motivos
//! y métodos de pago.

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Form, Json};
use mantalia_core::permissions::Action;
use mantalia_core::units::FuelKind;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, optional, required, ApiError};
use crate::auth::Ctx;
use crate::error::{in_use_error, AppError, AppResult};
use crate::forms::FormValues;
use crate::models::catalog::{self, CatalogKind, NewItem};
use crate::views::Opt;
use crate::AppState;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: Uuid,
    name: String,
    address: String,
    fuel_kind: &'static str,
    separate_average: bool,
    active: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    title: &'static str,
    description: &'static str,
    has_address: bool,
    /// Solo en la de combustibles.
    fuel_kinds: Vec<Opt>,
    items: Vec<Item>,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemForm {
    name: String,
    address: String,
    fuel_kind: String,
    separate_average: bool,
    active: bool,
}

/// Lo que se guarda, sin los campos que no son de esa lista.
struct Parsed {
    name: String,
    address: Option<String>,
    fuel_kind: Option<FuelKind>,
    separate_average: bool,
    active: bool,
}

fn parse(kind: CatalogKind, form: ItemForm) -> AppResult<Parsed> {
    let fuel_kind = FuelKind::parse(&form.fuel_kind).filter(|_| kind.is_fuel());
    if kind.is_fuel() && fuel_kind.is_none() {
        return Err(AppError::BadRequest("elige el tipo de combustible".into()));
    }
    Ok(Parsed {
        name: required(&form.name, 120, "el nombre")?,
        address: optional(Some(form.address.as_str()).filter(|_| kind.has_address()), 200, "la dirección")?,
        fuel_kind,
        separate_average: kind.is_fuel() && form.separate_average,
        active: form.active,
    })
}

fn list_kind(slug: &str) -> AppResult<CatalogKind> {
    CatalogKind::from_slug(slug).ok_or(AppError::NotFound)
}

pub async fn list(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(kind): Path<String>,
) -> Result<Json<Page>, ApiError> {
    let ctx = ctx?;
    let kind = list_kind(&kind)?;
    let module = kind.module();
    ctx.require(module, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let items = catalog::list(&mut tx, kind, false).await?;
    tx.commit().await?;
    Ok(Json(Page {
        title: kind.plural(),
        description: kind.description(),
        has_address: kind.has_address(),
        fuel_kinds: if kind.is_fuel() {
            FuelKind::ALL.iter().map(|f| Opt::new(f.as_str(), f.name())).collect()
        } else {
            Vec::new()
        },
        items: items
            .into_iter()
            .map(|i| Item {
                id: i.id,
                fuel_kind: i.fuel().as_str(),
                address: i.address.unwrap_or_default(),
                name: i.name,
                separate_average: i.separate_average,
                active: i.active,
            })
            .collect(),
        can_create: ctx.can(module, Action::Create),
        can_edit: ctx.can(module, Action::Edit),
        can_delete: ctx.can(module, Action::Delete),
    }))
}

pub async fn create(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(kind): Path<String>,
    form: Result<Json<ItemForm>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let kind = list_kind(&kind)?;
    ctx.require(kind.module(), Action::Create)?;
    let p = parse(kind, body(form)?)?;
    let mut tx = ctx.tx(&state.db).await?;
    let item = NewItem {
        kind,
        name: &p.name,
        address: p.address.as_deref(),
        fuel_kind: p.fuel_kind,
        separate_average: p.separate_average,
        system_key: None,
    };
    catalog::insert(&mut tx, ctx.account.id, item).await.map_err(|e| in_use_error(e, kind.with_article()))?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path((kind, id)): Path<(String, Uuid)>,
    form: Result<Json<ItemForm>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let kind = list_kind(&kind)?;
    ctx.require(kind.module(), Action::Edit)?;
    let p = parse(kind, body(form)?)?;
    let mut tx = ctx.tx(&state.db).await?;
    item_name(&mut tx, kind, id).await?;
    catalog::update(&mut tx, id, &p.name, p.address.as_deref(), p.fuel_kind, p.separate_average, p.active)
        .await
        .map_err(|e| in_use_error(e, kind.with_article()))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path((kind, id)): Path<(String, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let kind = list_kind(&kind)?;
    ctx.require(kind.module(), Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let name = item_name(&mut tx, kind, id).await?;
    catalog::delete(&mut tx, id).await.map_err(|e| in_use_error(e, &format!("«{name}»")))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Comprueba que el elemento sea de esa lista: el permiso se pidió para ella.
async fn item_name(tx: &mut sqlx::PgConnection, kind: CatalogKind, id: Uuid) -> AppResult<String> {
    let item = catalog::get(tx, id).await?;
    if item.kind != kind.as_str() {
        return Err(AppError::NotFound);
    }
    Ok(item.name)
}

/// «Agregar nuevo» desde los formularios de registro del servidor.
pub async fn quick_add(
    State(state): State<AppState>,
    ctx: Ctx,
    Form(pairs): Form<Vec<(String, String)>>,
) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let kind = list_kind(v.get("kind"))?;
    if !ctx.can(kind.module(), Action::Create) {
        return Ok((StatusCode::FORBIDDEN, Json(serde_json::json!({"error": "No tienes permiso para agregar."}))).into_response());
    }
    let name = v.get("name").trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Ok((StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "Nombre inválido."}))).into_response());
    }
    let mut tx = ctx.tx(&state.db).await?;
    let id = catalog::find_or_create(&mut tx, ctx.account.id, kind, &name).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"id": id, "name": name})).into_response())
}
