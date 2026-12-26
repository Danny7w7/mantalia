//! API externa versionada (`/api/v1/*`) pensada para automatizaciones, CLI y agentes.
//!
//! - Autenticación con `Authorization: Bearer mnt_<64 hex>` (o sesión de navegador).
//! - Respuestas de error estructuradas `{ "error": { "code", "message" } }`.
//! - Soporte de `Idempotency-Key: <uuid>` en `POST` para reintentos seguros sin duplicar registros.
//! - Reutiliza toda la validación, RLS, permisos de perfil y auditoría de Mantalia.

use std::collections::HashMap;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{Datelike, NaiveDate};
use mantalia_core::checklist::Answers;
use mantalia_core::permissions::{Action as Can, Module};
use mantalia_core::units::FuelKind;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use sqlx::types::Json as SqlJson;
use uuid::Uuid;

use super::api::{
    self, apply_actions, apply_in_tx, distance_unit, fleet_data, optional, required, Action, ApiError, DocumentChanges,
};
use super::entries::remove_files;
use super::settings::Values as SettingsValues;
use super::{checklists, members, profiles};
use crate::auth::Ctx;
use crate::error::{in_use_error, sentence, AppError, AppResult};
use crate::models::account;
use crate::models::api_key;
use crate::models::catalog::{self, CatalogKind, NewItem};
use crate::models::entry::{self, EntryKind};
use crate::models::fleet::{
    Checklist, Contract, ContractKind, CostDetails, Document, DocumentType, Driver, Expense, ExpenseItem, ExtraCharge,
    FleetData, Frequency, Installments, MaintenanceLog, MaintenancePlan, Payment, PaymentMethod, Period as Every,
    PlanTarget, Rate, RateException, Reading, Refuel, RefuelLine, ServiceRef, ServiceType, Trip, Vehicle,
    VehicleDetails, VisitDetails,
};
use crate::models::vehicle::CustomField;
use crate::AppState;

// ---------------------------------------------------------------------------
// Errores estructurados v1
// ---------------------------------------------------------------------------

pub struct V1Error(AppError);

impl<E: Into<AppError>> From<E> for V1Error {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}

#[derive(Serialize)]
struct V1ErrorBody {
    error: V1ErrorDetail,
}

#[derive(Serialize)]
struct V1ErrorDetail {
    code: &'static str,
    message: String,
}

impl IntoResponse for V1Error {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            AppError::Unauthorized | AppError::UnauthorizedApi => (StatusCode::UNAUTHORIZED, "unauthorized"),
            AppError::NoAccount => (StatusCode::CONFLICT, "no_account"),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            AppError::NotFound => (StatusCode::NOT_FOUND, "not_found"),
            AppError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "bad_request"),
            AppError::TooMany => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "internal_error"),
        };
        let message = match &self.0 {
            AppError::Internal(e) => {
                tracing::error!(error = ?e, "error interno en api v1");
                "Ocurrió un error inesperado. Inténtalo de nuevo.".into()
            }
            other => sentence(&other.to_string()),
        };
        let mut res = (status, Json(V1ErrorBody { error: V1ErrorDetail { code, message } })).into_response();
        if status == StatusCode::UNAUTHORIZED {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer realm=\"Mantalia\""));
        } else if status == StatusCode::TOO_MANY_REQUESTS {
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        }
        res
    }
}

pub async fn not_found() -> V1Error {
    V1Error(AppError::NotFound)
}

fn parse_json<T>(sent: Result<Json<T>, JsonRejection>) -> AppResult<T> {
    sent.map(|Json(v)| v).map_err(|e| {
        tracing::warn!(error = %e.body_text(), "api v1 recibió JSON inválido");
        AppError::BadRequest(format!("cuerpo JSON inválido: {}", e.body_text()))
    })
}

/// En un `PATCH`, `null` vacía el campo y no enviarlo lo conserva.
fn nullable<'de, D, T>(de: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::deserialize(de).map(Some)
}

fn parse_idempotency_key(headers: &HeaderMap) -> AppResult<Option<Uuid>> {
    let Some(raw) = headers.get("idempotency-key") else {
        return Ok(None);
    };
    let s = raw
        .to_str()
        .map_err(|_| AppError::BadRequest("Idempotency-Key debe ser un UUID válido".into()))?
        .trim();
    if s.is_empty() {
        return Ok(None);
    }
    let key = Uuid::parse_str(s).map_err(|_| AppError::BadRequest("Idempotency-Key debe ser un UUID válido".into()))?;
    Ok(Some(key))
}

fn hash_value<T: Serialize>(value: &T) -> Vec<u8> {
    let bytes = serde_json::to_vec(value).unwrap_or_default();
    Sha256::digest(&bytes).to_vec()
}

fn json_response(status: StatusCode, body: Value, location: Option<&str>) -> Response {
    let mut res = (status, Json(body)).into_response();
    if let Some(loc) = location {
        if let Ok(val) = HeaderValue::from_str(loc) {
            res.headers_mut().insert(header::LOCATION, val);
        }
    }
    res
}

/// Aplica un lote de acciones de `api.rs` con soporte atómico opcional de `Idempotency-Key`.
async fn run_idempotent_actions<Req: Serialize>(
    state: &AppState,
    ctx: &Ctx,
    headers: &HeaderMap,
    path: &str,
    req_fingerprint: &Req,
    actions: Vec<Action>,
    status: StatusCode,
    response_body: Value,
    location: Option<String>,
) -> Result<Response, V1Error> {
    let idem_key = parse_idempotency_key(headers)?;
    let req_hash = hash_value(req_fingerprint);
    let mut tx = ctx.tx(&state.db).await?;

    if let Some(key) = idem_key {
        if let Some(existing) = api_key::get_idempotency(&mut tx, ctx.account.id, key).await? {
            tx.commit().await?;
            if existing.method != "POST" || existing.path != path || existing.request_hash != req_hash {
                return Err(AppError::Conflict("la clave de idempotencia ya se usó en otra operación".into()).into());
            }
            let mut body = existing.response_body.unwrap_or_else(|| json!({}));
            if let Some(obj) = body.as_object_mut() {
                obj.insert("repeated".into(), json!(true));
            }
            return Ok(json_response(StatusCode::OK, body, existing.location.as_deref()));
        }
    }

    let (mut tx, files) = apply_in_tx(ctx, tx, actions).await?;
    let mut stored = response_body;
    if let Some(obj) = stored.as_object_mut() {
        obj.entry("repeated").or_insert(json!(false));
    }
    if let Some(key) = idem_key {
        api_key::save_idempotency(
            &mut tx,
            ctx.account.id,
            key,
            "POST",
            path,
            &req_hash,
            status.as_u16(),
            Some(&stored),
            location.as_deref(),
        )
        .await?;
    }
    tx.commit().await?;
    remove_files(state, &files).await;
    Ok(json_response(status, stored, location.as_deref()))
}

/// Un solo elemento de la flota, como `{ "<key>": … }`.
async fn show_one<T: Serialize>(
    state: &AppState,
    ctx: Result<Ctx, AppError>,
    key: &str,
    pick: impl FnOnce(FleetData) -> Option<T>,
) -> Result<Json<Value>, V1Error> {
    let item = pick(load_fleet(state, &ctx?).await?).ok_or(AppError::NotFound)?;
    Ok(Json(json!({ key: item })))
}

async fn load_fleet(state: &AppState, ctx: &Ctx) -> AppResult<FleetData> {
    let mut tx = ctx.tx(&state.db).await?;
    let data = fleet_data(&mut tx, ctx).await?;
    tx.commit().await?;
    Ok(data)
}

// ---------------------------------------------------------------------------
// Health, Fleet, Summary & Batch Actions
// ---------------------------------------------------------------------------

pub async fn health(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let mut tx = ctx.tx(&state.db).await?;
    let unit = distance_unit(&mut tx, &ctx).await?;
    tx.commit().await?;
    Ok(Json(json!({
        "ok": true,
        "version": "v1",
        "authType": if ctx.is_api_key() { "api_key" } else { "session" },
        "apiKeyId": ctx.api_key_id(),
        "account": {
            "id": ctx.account.id,
            "name": ctx.account.name,
            "country": ctx.account.country_code.trim(),
            "currency": ctx.account.currency_code.trim(),
            "timeZone": ctx.fmt.tz.name(),
            "distanceUnit": unit.as_str(),
            "alertWindowDays": ctx.account.reminder_advance_days,
            "alertWindowDistance": ctx.account.reminder_advance_distance,
        },
        "member": {
            "id": ctx.member.id,
            "name": ctx.member.name,
            "isOwner": ctx.member.is_owner,
            "isAdmin": ctx.is_admin(),
            "profile": ctx.profile.name,
            "vehicleScope": ctx.profile.vehicle_scope,
            "dataScope": ctx.profile.data_scope,
            "permissions": ctx.profile.permissions.0,
        },
        "today": ctx.fmt.today(),
        "activeVehicles": ctx.active_vehicles().len(),
    })))
}

pub async fn fleet(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<FleetData>, V1Error> {
    let ctx = ctx?;
    Ok(Json(load_fleet(&state, &ctx).await?))
}

/// Resumen compacto de la operación para consulta rápida de agentes y scripts.
pub async fn summary(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let mut tx = ctx.tx(&state.db).await?;
    let unit = distance_unit(&mut tx, &ctx).await?;
    let data = fleet_data(&mut tx, &ctx).await?;
    tx.commit().await?;

    let today = ctx.fmt.today();
    let advance_days = i64::from(ctx.account.reminder_advance_days);
    let advance_dist = f64::from(ctx.account.reminder_advance_distance);

    let driver_names: HashMap<Uuid, &str> = data.drivers.iter().map(|d| (d.id, d.name.as_str())).collect();
    let vehicle_plates: HashMap<Uuid, &str> = data
        .vehicles
        .iter()
        .chain(data.inactive_vehicles.iter())
        .map(|v| (v.id, v.plate.as_str()))
        .collect();
    let vehicle_odos: HashMap<Uuid, f64> = data.vehicles.iter().map(|v| (v.id, v.odometer)).collect();
    let open_contracts: HashMap<Uuid, &Contract> =
        data.contracts.iter().filter(|c| c.closed_on.is_none()).map(|c| (c.vehicle_id, c)).collect();

    let vehicles_brief: Vec<Value> = data
        .vehicles
        .iter()
        .map(|v| {
            let contract = open_contracts.get(&v.id);
            json!({
                "id": v.id,
                "plate": v.plate,
                "brand": v.brand,
                "model": v.model,
                "year": v.year,
                "type": v.vehicle_type,
                "status": v.status,
                "odometer": v.odometer,
                "distanceUnit": v.distance_unit,
                "driverId": v.driver_id,
                "driverName": v.driver_id.and_then(|id| driver_names.get(&id).copied()),
                "contractId": contract.map(|c| c.id),
                "contractKind": contract.map(|c| c.kind),
            })
        })
        .collect();

    // Último documento por (vehículo, tipo) para evaluar vencimientos reales.
    let mut latest_docs: HashMap<(Uuid, String), &Document> = HashMap::new();
    for doc in &data.documents {
        let key = (doc.vehicle_id, serde_json::to_string(&doc.document_type).unwrap_or_default());
        latest_docs
            .entry(key)
            .and_modify(|prev| {
                if doc.expires_on > prev.expires_on {
                    *prev = doc;
                }
            })
            .or_insert(doc);
    }
    let mut expired_docs = 0usize;
    let mut upcoming_docs = 0usize;
    let mut doc_alerts: Vec<Value> = Vec::new();
    for doc in latest_docs.values() {
        let days_left = (doc.expires_on - today).num_days();
        if days_left <= advance_days {
            let status = if days_left < 0 {
                expired_docs += 1;
                "expired"
            } else {
                upcoming_docs += 1;
                "upcoming"
            };
            doc_alerts.push(json!({
                "id": doc.id,
                "vehicleId": doc.vehicle_id,
                "plate": vehicle_plates.get(&doc.vehicle_id).copied().unwrap_or(""),
                "type": doc.document_type,
                "expiresOn": doc.expires_on,
                "daysLeft": days_left,
                "status": status,
            }));
        }
    }

    let mut overdue_plans = 0usize;
    let mut upcoming_plans = 0usize;
    let mut plan_alerts: Vec<Value> = Vec::new();
    for plan in &data.maintenance_plans {
        let current_odo = vehicle_odos.get(&plan.vehicle_id).copied();
        let due = mantalia_core::reminders::due(
            plan.due_km,
            plan.due_on,
            current_odo,
            today,
            advance_dist,
            advance_days,
        );
        if due.status != mantalia_core::reminders::Status::Ok {
            let status = if due.status == mantalia_core::reminders::Status::Overdue {
                overdue_plans += 1;
                "overdue"
            } else {
                upcoming_plans += 1;
                "upcoming"
            };
            plan_alerts.push(json!({
                "id": plan.id,
                "vehicleId": plan.vehicle_id,
                "plate": vehicle_plates.get(&plan.vehicle_id).copied().unwrap_or(""),
                "service": plan.service,
                "dueOn": plan.due_on,
                "dueKm": plan.due_km,
                "daysLeft": due.days_left,
                "distanceLeft": due.distance_left,
                "status": status,
            }));
        }
    }

    let in_month = |d: NaiveDate| d.year() == today.year() && d.month() == today.month();
    let payments_month: f64 =
        data.payments.iter().filter(|p| in_month(p.paid_on)).map(|p| p.amount).fold(0.0, |a, b| a + b);
    let expenses_month: f64 = data
        .expenses
        .iter()
        .filter(|e| in_month(e.spent_on))
        .map(|e| (e.items.iter().map(|i| i.amount).fold(0.0, |a, b| a + b) - e.details.discount).max(0.0))
        .fold(0.0, |a, b| a + b);
    let refuels_month: f64 = data
        .refuels
        .iter()
        .filter(|r| in_month(r.filled_on))
        .map(|r| (r.lines.iter().map(|l| l.total).fold(0.0, |a, b| a + b) - r.details.discount).max(0.0))
        .fold(0.0, |a, b| a + b);
    let maintenance_month: f64 = data
        .maintenance_logs
        .iter()
        .filter(|m| in_month(m.performed_on))
        .map(|m| m.cost)
        .fold(0.0, |a, b| a + b);

    Ok(Json(json!({
        "today": today,
        "account": ctx.account.name,
        "currency": ctx.account.currency_code.trim(),
        "distanceUnit": unit.as_str(),
        "alertWindowDays": ctx.account.reminder_advance_days,
        "alertWindowDistance": ctx.account.reminder_advance_distance,
        "counts": {
            "activeVehicles": data.vehicles.len(),
            "inactiveVehicles": data.inactive_vehicles.len(),
            "drivers": data.drivers.len(),
            "openContracts": open_contracts.len(),
            "expiredDocuments": expired_docs,
            "upcomingDocuments": upcoming_docs,
            "overduePlans": overdue_plans,
            "upcomingPlans": upcoming_plans,
        },
        "month": {
            "year": today.year(),
            "month": today.month(),
            "paymentsTotal": payments_month,
            "expensesTotal": expenses_month,
            "refuelsTotal": refuels_month,
            "maintenanceTotal": maintenance_month,
        },
        "vehicles": vehicles_brief,
        "alerts": {
            "documents": doc_alerts,
            "maintenance": plan_alerts,
        },
    })))
}

/// Lote transaccional de acciones (equivalente a `POST /api/fleet/actions`, con `Idempotency-Key`).
pub async fn batch_actions(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<Value>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let raw = parse_json(sent)?;
    let actions: Vec<Action> = serde_json::from_value(raw.clone())
        .map_err(|e| AppError::BadRequest(format!("formato de acciones inválido: {e}")))?;
    let count = actions.len();
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/actions",
        &raw,
        actions,
        StatusCode::OK,
        json!({ "ok": true, "applied": count }),
        None,
    )
    .await
}

// ---------------------------------------------------------------------------
// Vehículos
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct VehicleQuery {
    /// `true` (por defecto), `false` o `all`.
    active: Option<String>,
    q: Option<String>,
}

pub async fn list_vehicles(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<VehicleQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let filter = q.active.as_deref().unwrap_or("true").to_lowercase();
    let needle = q.q.as_deref().unwrap_or("").trim().to_lowercase();

    let mut list: Vec<Value> = Vec::new();
    let push_if = |list: &mut Vec<Value>, v: &Vehicle, active: bool| {
        if !needle.is_empty() {
            let hay = format!("{} {} {} {}", v.plate, v.brand, v.model, v.vehicle_type).to_lowercase();
            if !hay.contains(&needle) {
                return;
            }
        }
        let mut obj = serde_json::to_value(v).unwrap_or_default();
        if let Some(m) = obj.as_object_mut() {
            m.insert("active".into(), json!(active));
        }
        list.push(obj);
    };

    if filter == "true" || filter == "all" {
        for v in &data.vehicles {
            push_if(&mut list, v, true);
        }
    }
    if filter == "false" || filter == "all" {
        for v in &data.inactive_vehicles {
            push_if(&mut list, v, false);
        }
    }
    Ok(Json(json!({ "total": list.len(), "vehicles": list })))
}

pub async fn get_vehicle(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let found = data
        .vehicles
        .iter()
        .map(|v| (v, true))
        .chain(data.inactive_vehicles.iter().map(|v| (v, false)))
        .find(|(v, _)| v.id == id)
        .ok_or(AppError::NotFound)?;
    let (vehicle, active) = found;
    let contracts: Vec<&Contract> = data.contracts.iter().filter(|c| c.vehicle_id == id).collect();
    let documents: Vec<&Document> = data.documents.iter().filter(|d| d.vehicle_id == id).collect();
    let plans: Vec<&MaintenancePlan> = data.maintenance_plans.iter().filter(|p| p.vehicle_id == id).collect();
    Ok(Json(json!({
        "active": active,
        "vehicle": vehicle,
        "contracts": contracts,
        "documents": documents,
        "plans": plans,
    })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateVehicle {
    pub id: Option<Uuid>,
    pub plate: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub vehicle_type: Option<String>,
    pub brand: String,
    pub model: String,
    pub year: Option<i32>,
    pub color: Option<String>,
    pub odometer: Option<f64>,
    pub distance_unit: Option<String>,
    pub fuel_kinds: Option<Vec<String>>,
    pub ownership: Option<String>,
    pub owner_name: Option<String>,
    pub chassis: Option<String>,
    pub vin: Option<String>,
    pub tank_capacity: Option<f64>,
    pub second_tank_capacity: Option<f64>,
    pub purchase_price: Option<f64>,
    pub sale_price: Option<f64>,
    pub speed_limit: Option<i32>,
    #[serde(default)]
    pub custom_fields: Vec<CustomField>,
    pub notes: Option<String>,
    #[serde(default)]
    pub plans: Vec<MaintenancePlan>,
}

pub async fn create_vehicle(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateVehicle>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let mut tx = ctx.tx(&state.db).await?;
    let default_unit = distance_unit(&mut tx, &ctx).await?;
    tx.commit().await?;

    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let plate = input.plate.clone().unwrap_or_default();
    let name = input.name.clone().unwrap_or_default();
    let display_plate = if !plate.trim().is_empty() {
        plate.trim().to_uppercase()
    } else if !name.trim().is_empty() {
        name.trim().to_string()
    } else {
        format!("{} {}", input.brand.trim(), input.model.trim())
    };
    let vehicle = Vehicle {
        id,
        plate: display_plate,
        vehicle_type: input.vehicle_type.clone().unwrap_or_else(|| "car".into()),
        brand: input.brand.clone(),
        model: input.model.clone(),
        year: input.year,
        color: input.color.clone(),
        status: "idle".into(),
        odometer: input.odometer.unwrap_or(0.0),
        average_daily_km: 0.0,
        driver_id: None,
        fuel_kinds: input.fuel_kinds.clone().unwrap_or_else(|| vec!["liquid".into()]),
        distance_unit: input.distance_unit.clone().unwrap_or_else(|| default_unit.as_str().into()),
        unit_locked: false,
        details: Some(VehicleDetails {
            plate,
            name,
            chassis: input.chassis.clone().unwrap_or_default(),
            vin: input.vin.clone().unwrap_or_default(),
            tank_capacity: input.tank_capacity,
            second_tank_capacity: input.second_tank_capacity,
            ownership: input.ownership.clone().unwrap_or_else(|| "own".into()),
            owner_name: input.owner_name.clone().unwrap_or_default(),
            purchase_price: input.purchase_price,
            sale_price: input.sale_price,
            speed_limit: input.speed_limit,
            custom_fields: input.custom_fields.clone(),
            notes: input.notes.clone().unwrap_or_default(),
        }),
    };
    let mut plans = input.plans.clone();
    for p in &mut plans {
        p.vehicle_id = id;
    }

    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/vehicles",
        &input,
        vec![Action::VehicleAdded { vehicle: vehicle.clone(), plans }],
        StatusCode::CREATED,
        json!({ "id": id, "vehicle": vehicle }),
        Some(format!("/api/v1/vehicles/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchVehicle {
    pub plate: Option<String>,
    pub name: Option<String>,
    #[serde(rename = "type")]
    pub vehicle_type: Option<String>,
    pub brand: Option<String>,
    pub model: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub year: Option<Option<i32>>,
    /// `#rrggbb`; vacío lo quita.
    pub color: Option<String>,
    pub distance_unit: Option<String>,
    pub fuel_kinds: Option<Vec<String>>,
    pub ownership: Option<String>,
    pub owner_name: Option<String>,
    pub chassis: Option<String>,
    pub vin: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub tank_capacity: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub second_tank_capacity: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub purchase_price: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub sale_price: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub speed_limit: Option<Option<i32>>,
    pub custom_fields: Option<Vec<CustomField>>,
    pub notes: Option<String>,
    pub active: Option<bool>,
}

pub async fn patch_vehicle(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchVehicle>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let (mut current, was_active) = data
        .vehicles
        .into_iter()
        .map(|v| (v, true))
        .chain(data.inactive_vehicles.into_iter().map(|v| (v, false)))
        .find(|(v, _)| v.id == id)
        .ok_or(AppError::NotFound)?;

    let mut details = current.details.clone().unwrap_or_else(|| VehicleDetails {
        plate: current.plate.clone(),
        ownership: "own".into(),
        ..Default::default()
    });
    if let Some(v) = patch.vehicle_type {
        current.vehicle_type = v;
    }
    if let Some(v) = patch.brand {
        current.brand = v;
    }
    if let Some(v) = patch.model {
        current.model = v;
    }
    if let Some(v) = patch.year {
        current.year = v;
    }
    if let Some(v) = patch.color {
        current.color = Some(v);
    }
    if let Some(v) = patch.distance_unit {
        current.distance_unit = v;
    }
    if let Some(v) = patch.fuel_kinds {
        current.fuel_kinds = v;
    }
    if let Some(v) = patch.plate {
        details.plate = v;
    }
    if let Some(v) = patch.name {
        details.name = v;
    }
    if let Some(v) = patch.ownership {
        details.ownership = v;
    }
    if let Some(v) = patch.owner_name {
        details.owner_name = v;
    }
    if let Some(v) = patch.chassis {
        details.chassis = v;
    }
    if let Some(v) = patch.vin {
        details.vin = v;
    }
    if let Some(v) = patch.tank_capacity {
        details.tank_capacity = v;
    }
    if let Some(v) = patch.second_tank_capacity {
        details.second_tank_capacity = v;
    }
    if let Some(v) = patch.purchase_price {
        details.purchase_price = v;
    }
    if let Some(v) = patch.sale_price {
        details.sale_price = v;
    }
    if let Some(v) = patch.speed_limit {
        details.speed_limit = v;
    }
    if let Some(v) = patch.custom_fields {
        details.custom_fields = v;
    }
    if let Some(v) = patch.notes {
        details.notes = v;
    }
    current.details = Some(details);

    let mut actions = vec![Action::VehicleUpdated { vehicle: current.clone() }];
    let target_active = patch.active.unwrap_or(was_active);
    if target_active != was_active {
        actions.push(Action::VehicleActivated { vehicle_id: id, active: target_active });
    }
    apply_actions(&state, &ctx, actions).await?;
    Ok(Json(json!({ "id": id, "active": target_active, "updated": true })))
}

pub async fn delete_vehicle(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::VehicleRemoved { vehicle_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Conductores
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
pub struct SearchQuery {
    q: Option<String>,
}

pub async fn list_drivers(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let needle = q.q.as_deref().unwrap_or("").trim().to_lowercase();
    let drivers: Vec<Driver> = data
        .drivers
        .into_iter()
        .filter(|d| {
            needle.is_empty()
                || d.name.to_lowercase().contains(&needle)
                || d.document_id.to_lowercase().contains(&needle)
                || d.phone.to_lowercase().contains(&needle)
        })
        .collect();
    Ok(Json(json!({ "total": drivers.len(), "drivers": drivers })))
}

pub async fn get_driver(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let driver = data.drivers.into_iter().find(|d| d.id == id).ok_or(AppError::NotFound)?;
    let contracts: Vec<&Contract> = data.contracts.iter().filter(|c| c.driver_id == id).collect();
    Ok(Json(json!({ "driver": driver, "contracts": contracts })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDriver {
    pub id: Option<Uuid>,
    pub name: String,
    #[serde(default)]
    pub document_id: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub license_category: String,
    pub license_expires_on: Option<NaiveDate>,
}

pub async fn create_driver(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateDriver>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let driver = Driver {
        id,
        name: input.name.clone(),
        document_id: input.document_id.clone(),
        phone: input.phone.clone(),
        license_category: input.license_category.clone(),
        license_expires_on: input.license_expires_on,
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/drivers",
        &input,
        vec![Action::DriverSaved { driver: driver.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "driver": driver }),
        Some(format!("/api/v1/drivers/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchDriver {
    pub name: Option<String>,
    pub document_id: Option<String>,
    pub phone: Option<String>,
    pub license_category: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub license_expires_on: Option<Option<NaiveDate>>,
}

pub async fn patch_driver(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchDriver>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut driver = data.drivers.into_iter().find(|d| d.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.name {
        driver.name = v;
    }
    if let Some(v) = patch.document_id {
        driver.document_id = v;
    }
    if let Some(v) = patch.phone {
        driver.phone = v;
    }
    if let Some(v) = patch.license_category {
        driver.license_category = v;
    }
    if let Some(v) = patch.license_expires_on {
        driver.license_expires_on = v;
    }
    apply_actions(&state, &ctx, vec![Action::DriverSaved { driver: driver.clone() }]).await?;
    Ok(Json(json!({ "id": id, "driver": driver })))
}

// ---------------------------------------------------------------------------
// Contratos
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ContractQuery {
    vehicle_id: Option<Uuid>,
    driver_id: Option<Uuid>,
    /// `open`, `closed` o `all` (por defecto `all`).
    status: Option<String>,
}

pub async fn list_contracts(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<ContractQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let status = q.status.as_deref().unwrap_or("all").to_lowercase();
    let contracts: Vec<Contract> = data
        .contracts
        .into_iter()
        .filter(|c| q.vehicle_id.is_none_or(|v| c.vehicle_id == v))
        .filter(|c| q.driver_id.is_none_or(|d| c.driver_id == d))
        .filter(|c| match status.as_str() {
            "open" => c.closed_on.is_none(),
            "closed" => c.closed_on.is_some(),
            _ => true,
        })
        .collect();
    Ok(Json(json!({ "total": contracts.len(), "contracts": contracts })))
}

pub async fn get_contract(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let contract = data.contracts.into_iter().find(|c| c.id == id).ok_or(AppError::NotFound)?;
    let payments: Vec<&Payment> = data.payments.iter().filter(|p| p.contract_id == Some(id)).collect();
    Ok(Json(json!({ "contract": contract, "payments": payments })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DepositInput {
    pub amount: f64,
    pub paid_on: Option<NaiveDate>,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateContract {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub driver_id: Uuid,
    pub kind: ContractKind,
    pub frequency: Frequency,
    pub starts_on: NaiveDate,
    pub ends_on: Option<NaiveDate>,
    pub total_installments: Option<i32>,
    pub rates: Vec<Rate>,
    #[serde(default)]
    pub exceptions: Vec<RateException>,
    #[serde(default)]
    pub charges: Vec<ExtraCharge>,
    pub deposit_target: Option<f64>,
    pub deposit: Option<DepositInput>,
}

pub async fn create_contract(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateContract>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let contract = Contract {
        id,
        vehicle_id: input.vehicle_id,
        driver_id: input.driver_id,
        kind: input.kind,
        frequency: input.frequency,
        starts_on: input.starts_on,
        ends_on: input.ends_on,
        closed_on: None,
        total_installments: input.total_installments,
        rates: SqlJson(input.rates.clone()),
        exceptions: SqlJson(input.exceptions.clone()),
        charges: SqlJson(input.charges.clone()),
        deposit_target: input.deposit_target,
    };
    let deposit = input.deposit.as_ref().map(|d| Payment {
        id: Uuid::now_v7(),
        vehicle_id: input.vehicle_id,
        contract_id: Some(id),
        driver_id: Some(input.driver_id),
        amount: d.amount,
        paid_on: d.paid_on.unwrap_or(input.starts_on),
        method: d.method,
        reference: d.reference.clone(),
        note: d.note.clone(),
        odometer: None,
        is_deposit: true,
        income_type: String::new(),
        payment_method: String::new(),
        time: None,
        installments: None,
        freight: false,
    });
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/contracts",
        &input,
        vec![Action::ContractStarted { contract: contract.clone(), deposit }],
        StatusCode::CREATED,
        json!({ "id": id, "contract": contract }),
        Some(format!("/api/v1/contracts/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchContract {
    pub driver_id: Option<Uuid>,
    pub kind: Option<ContractKind>,
    pub frequency: Option<Frequency>,
    pub starts_on: Option<NaiveDate>,
    #[serde(default, deserialize_with = "nullable")]
    pub ends_on: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "nullable")]
    pub total_installments: Option<Option<i32>>,
    /// Corrige la fecha de cierre; `null` lo vuelve a abrir.
    #[serde(default, deserialize_with = "nullable")]
    pub closed_on: Option<Option<NaiveDate>>,
    pub rates: Option<Vec<Rate>>,
    pub exceptions: Option<Vec<RateException>>,
    pub charges: Option<Vec<ExtraCharge>>,
    #[serde(default, deserialize_with = "nullable")]
    pub deposit_target: Option<Option<f64>>,
    pub close_on: Option<NaiveDate>,
}

pub async fn patch_contract(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchContract>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut contract = data.contracts.into_iter().find(|c| c.id == id).ok_or(AppError::NotFound)?;
    if patch.close_on.is_some() && patch.closed_on.is_some() {
        return Err(AppError::BadRequest("envía closeOn o closedOn, no los dos".into()).into());
    }
    let mut actions = Vec::new();
    let corrected = patch.driver_id.is_some()
        || patch.kind.is_some()
        || patch.frequency.is_some()
        || patch.starts_on.is_some()
        || patch.ends_on.is_some()
        || patch.total_installments.is_some()
        || patch.closed_on.is_some();
    let updated = patch.rates.is_some()
        || patch.exceptions.is_some()
        || patch.charges.is_some()
        || patch.deposit_target.is_some();
    if let Some(v) = patch.driver_id {
        contract.driver_id = v;
    }
    if let Some(v) = patch.kind {
        contract.kind = v;
    }
    if let Some(v) = patch.frequency {
        contract.frequency = v;
    }
    if let Some(v) = patch.starts_on {
        contract.starts_on = v;
    }
    if let Some(v) = patch.ends_on {
        contract.ends_on = v;
    }
    if let Some(v) = patch.total_installments {
        contract.total_installments = v;
    }
    if let Some(v) = patch.closed_on {
        contract.closed_on = v;
    }
    if let Some(v) = patch.rates {
        contract.rates = SqlJson(v);
    }
    if let Some(v) = patch.exceptions {
        contract.exceptions = SqlJson(v);
    }
    if let Some(v) = patch.charges {
        contract.charges = SqlJson(v);
    }
    if let Some(v) = patch.deposit_target {
        contract.deposit_target = v;
    }
    if corrected {
        actions.push(Action::ContractCorrected { contract: contract.clone() });
    } else if updated {
        actions.push(Action::ContractsUpdated { contracts: vec![contract.clone()] });
    }
    if let Some(on) = patch.close_on {
        actions.push(Action::ContractClosed { contract_id: id, on });
        contract.closed_on = Some(on);
    }
    if actions.is_empty() {
        return Err(AppError::BadRequest(
            "envía al menos un dato del contrato para corregirlo".into(),
        )
        .into());
    }
    apply_actions(&state, &ctx, actions).await?;
    Ok(Json(json!({ "id": id, "contract": contract })))
}

/// Solo si no tiene pagos.
pub async fn delete_contract(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::ContractRemoved { contract_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExtraCharge {
    pub id: Option<String>,
    pub date: NaiveDate,
    pub amount: f64,
    pub reason: String,
}

pub async fn create_contract_charge(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    Path(contract_id): Path<Uuid>,
    sent: Result<Json<CreateExtraCharge>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input
        .id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| Uuid::now_v7().to_string());
    let charge = ExtraCharge { id: id.clone(), date: input.date, amount: input.amount, reason: input.reason.clone() };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        &format!("/api/v1/contracts/{contract_id}/charges"),
        &input,
        vec![Action::ChargeSaved { contract_id, charge: charge.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "contractId": contract_id, "charge": charge }),
        Some(format!("/api/v1/contracts/{contract_id}")),
    )
    .await
}

pub async fn delete_contract_charge(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path((contract_id, charge_id)): Path<(Uuid, String)>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::ChargeRemoved { contract_id, charge_id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Pagos e ingresos
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct EntryFilterQuery {
    vehicle_id: Option<Uuid>,
    contract_id: Option<Uuid>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

pub async fn list_payments(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let payments: Vec<Payment> = data
        .payments
        .into_iter()
        .filter(|p| q.vehicle_id.is_none_or(|v| p.vehicle_id == v))
        .filter(|p| q.contract_id.is_none_or(|c| p.contract_id == Some(c)))
        .filter(|p| q.from.is_none_or(|d| p.paid_on >= d))
        .filter(|p| q.to.is_none_or(|d| p.paid_on <= d))
        .collect();
    Ok(Json(json!({ "total": payments.len(), "payments": payments })))
}

pub async fn get_payment(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "payment", |d| d.payments.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePayment {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub contract_id: Option<Uuid>,
    pub driver_id: Option<Uuid>,
    pub amount: f64,
    pub paid_on: Option<NaiveDate>,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
    pub note: Option<String>,
    pub odometer: Option<f64>,
    #[serde(default)]
    pub is_deposit: bool,
    #[serde(default)]
    pub income_type: String,
    #[serde(default)]
    pub payment_method: String,
    pub time: Option<String>,
    pub installments: Option<Installments>,
}

pub async fn create_payment(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreatePayment>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let paid_on = input.paid_on.unwrap_or_else(|| ctx.fmt.today());
    let payment = Payment {
        id,
        vehicle_id: input.vehicle_id,
        contract_id: input.contract_id,
        driver_id: input.driver_id,
        amount: input.amount,
        paid_on,
        method: input.method,
        reference: input.reference.clone(),
        note: input.note.clone(),
        odometer: input.odometer,
        is_deposit: input.is_deposit,
        income_type: input.income_type.clone(),
        payment_method: input.payment_method.clone(),
        time: input.time.clone(),
        installments: input.installments.clone(),
        freight: false,
    };
    let is_general_income = payment.contract_id.is_none()
        && (!payment.income_type.trim().is_empty()
            || !payment.payment_method.trim().is_empty()
            || payment.installments.is_some()
            || payment.time.is_some());
    let action = if is_general_income {
        Action::IncomeSaved { income: payment.clone() }
    } else {
        Action::PaymentAdded { payment: payment.clone() }
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/payments",
        &input,
        vec![action],
        StatusCode::CREATED,
        json!({ "id": id, "payment": payment }),
        Some(format!("/api/v1/entries/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchPayment {
    /// Pasarlo a otro contrato del mismo vehículo; `null` lo deja sin contrato.
    #[serde(default, deserialize_with = "nullable")]
    pub contract_id: Option<Option<Uuid>>,
    pub is_deposit: Option<bool>,
    pub amount: Option<f64>,
    pub paid_on: Option<NaiveDate>,
    #[serde(default, deserialize_with = "nullable")]
    pub driver_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    pub reference: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub odometer: Option<Option<f64>>,
    pub income_type: Option<String>,
    pub payment_method: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub time: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub installments: Option<Option<Installments>>,
}

pub async fn patch_payment(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchPayment>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut p = data.payments.into_iter().find(|p| p.id == id).ok_or(AppError::NotFound)?;
    let mut actions = Vec::new();
    let target = (patch.contract_id.unwrap_or(p.contract_id), patch.is_deposit.unwrap_or(p.is_deposit));
    if target != (p.contract_id, p.is_deposit) {
        (p.contract_id, p.is_deposit) = target;
        actions.push(Action::PaymentMoved { payment_id: id, contract_id: p.contract_id, is_deposit: p.is_deposit });
    }
    if let Some(v) = patch.amount {
        p.amount = v;
    }
    if let Some(v) = patch.paid_on {
        p.paid_on = v;
    }
    if let Some(v) = patch.driver_id {
        p.driver_id = v;
    }
    if let Some(v) = patch.reference {
        p.reference = v;
    }
    if let Some(v) = patch.note {
        p.note = v;
    }
    if let Some(v) = patch.odometer {
        p.odometer = v;
    }
    if let Some(v) = patch.income_type {
        p.income_type = v;
    }
    if let Some(v) = patch.payment_method {
        p.payment_method = v;
    }
    if let Some(v) = patch.time {
        p.time = v;
    }
    if let Some(v) = patch.installments {
        p.installments = v;
    }
    if let Some(k) = data.contracts.iter().find(|k| Some(k.id) == p.contract_id) {
        p.driver_id = Some(k.driver_id);
    }
    actions.push(Action::IncomeSaved { income: p.clone() });
    apply_actions(&state, &ctx, actions).await?;
    Ok(Json(json!({ "id": id, "payment": p })))
}

pub async fn delete_payment(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::PaymentRemoved { payment_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Gastos
// ---------------------------------------------------------------------------

pub async fn list_expenses(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let expenses: Vec<Expense> = data
        .expenses
        .into_iter()
        .filter(|e| q.vehicle_id.is_none_or(|v| e.vehicle_id == v))
        .filter(|e| q.from.is_none_or(|d| e.spent_on >= d))
        .filter(|e| q.to.is_none_or(|d| e.spent_on <= d))
        .collect();
    Ok(Json(json!({ "total": expenses.len(), "expenses": expenses })))
}

pub async fn get_expense(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "expense", |d| d.expenses.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateExpense {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub spent_on: Option<NaiveDate>,
    pub items: Vec<ExpenseItem>,
    pub odometer: Option<f64>,
    #[serde(default)]
    pub place: String,
    pub note: Option<String>,
    pub installments: Option<Installments>,
    pub time: Option<String>,
    pub driver_id: Option<Uuid>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub payment_method: String,
    #[serde(default)]
    pub discount: f64,
}

pub async fn create_expense(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateExpense>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let expense = Expense {
        id,
        vehicle_id: input.vehicle_id,
        spent_on: input.spent_on.unwrap_or_else(|| ctx.fmt.today()),
        items: input.items.clone(),
        odometer: input.odometer,
        place: input.place.clone(),
        note: input.note.clone(),
        installments: input.installments.clone(),
        for_document: false,
        details: CostDetails {
            time: input.time.clone(),
            driver_id: input.driver_id,
            reason: input.reason.clone(),
            payment_method: input.payment_method.clone(),
            discount: input.discount,
        },
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/expenses",
        &input,
        vec![Action::ExpenseSaved { expense: expense.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "expense": expense }),
        Some(format!("/api/v1/entries/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchExpense {
    pub spent_on: Option<NaiveDate>,
    pub items: Option<Vec<ExpenseItem>>,
    #[serde(default, deserialize_with = "nullable")]
    pub odometer: Option<Option<f64>>,
    pub place: Option<String>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub installments: Option<Option<Installments>>,
    #[serde(default, deserialize_with = "nullable")]
    pub time: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub driver_id: Option<Option<Uuid>>,
    pub reason: Option<String>,
    pub payment_method: Option<String>,
    pub discount: Option<f64>,
}

pub async fn patch_expense(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchExpense>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut e = data.expenses.into_iter().find(|e| e.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.spent_on {
        e.spent_on = v;
    }
    if let Some(v) = patch.items {
        e.items = v;
    }
    if let Some(v) = patch.odometer {
        e.odometer = v;
    }
    if let Some(v) = patch.place {
        e.place = v;
    }
    if let Some(v) = patch.note {
        e.note = v;
    }
    if let Some(v) = patch.installments {
        e.installments = v;
    }
    if let Some(v) = patch.time {
        e.details.time = v;
    }
    if let Some(v) = patch.driver_id {
        e.details.driver_id = v;
    }
    if let Some(v) = patch.reason {
        e.details.reason = v;
    }
    if let Some(v) = patch.payment_method {
        e.details.payment_method = v;
    }
    if let Some(v) = patch.discount {
        e.details.discount = v;
    }
    apply_actions(&state, &ctx, vec![Action::ExpenseSaved { expense: e.clone() }]).await?;
    Ok(Json(json!({ "id": id, "expense": e })))
}

pub async fn delete_expense(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::ExpenseRemoved { expense_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Repostajes
// ---------------------------------------------------------------------------

pub async fn list_refuels(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let refuels: Vec<Refuel> = data
        .refuels
        .into_iter()
        .filter(|r| q.vehicle_id.is_none_or(|v| r.vehicle_id == v))
        .filter(|r| q.from.is_none_or(|d| r.filled_on >= d))
        .filter(|r| q.to.is_none_or(|d| r.filled_on <= d))
        .collect();
    Ok(Json(json!({ "total": refuels.len(), "refuels": refuels })))
}

pub async fn get_refuel(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "refuel", |d| d.refuels.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefuelLineInput {
    pub tank: Option<i16>,
    pub fuel_id: Uuid,
    pub unit_price: Option<f64>,
    pub total: Option<f64>,
    pub quantity: Option<f64>,
    pub full_tank: Option<bool>,
    pub battery_start: Option<f64>,
    pub battery_end: Option<f64>,
    pub duration_minutes: Option<i32>,
}

fn resolve_refuel_line(l: &RefuelLineInput) -> AppResult<RefuelLine> {
    let (unit_price, total, quantity) = match (l.unit_price, l.total, l.quantity) {
        (Some(p), Some(t), Some(q)) => (p, t, q),
        (Some(p), Some(t), None) if p > 0.0 => (p, t, t / p),
        (Some(p), None, Some(q)) => (p, p * q, q),
        (None, Some(t), Some(q)) if q > 0.0 => (t / q, t, q),
        _ => return Err(AppError::BadRequest("envía al menos dos de: unitPrice, total y quantity".into())),
    };
    Ok(RefuelLine {
        tank: l.tank.unwrap_or(1),
        fuel_id: l.fuel_id,
        unit_price,
        total,
        quantity,
        unit: String::new(),
        full_tank: l.full_tank.unwrap_or(true),
        battery_start: l.battery_start,
        battery_end: l.battery_end,
        duration_minutes: l.duration_minutes,
    })
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRefuel {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub filled_on: Option<NaiveDate>,
    pub odometer: f64,
    pub lines: Vec<RefuelLineInput>,
    #[serde(default)]
    pub station: String,
    #[serde(default)]
    pub missed_previous: bool,
    pub note: Option<String>,
    pub time: Option<String>,
    pub driver_id: Option<Uuid>,
    #[serde(default)]
    pub reason: String,
    #[serde(default)]
    pub payment_method: String,
    #[serde(default)]
    pub discount: f64,
}

pub async fn create_refuel(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateRefuel>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let lines: Vec<RefuelLine> = input.lines.iter().map(resolve_refuel_line).collect::<AppResult<_>>()?;
    let refuel = Refuel {
        id,
        vehicle_id: input.vehicle_id,
        filled_on: input.filled_on.unwrap_or_else(|| ctx.fmt.today()),
        odometer: input.odometer,
        lines,
        station: input.station.clone(),
        missed_previous: input.missed_previous,
        note: input.note.clone(),
        consumption: None,
        details: CostDetails {
            time: input.time.clone(),
            driver_id: input.driver_id,
            reason: input.reason.clone(),
            payment_method: input.payment_method.clone(),
            discount: input.discount,
        },
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/refuels",
        &input,
        vec![Action::RefuelSaved { refuel: refuel.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "refuel": refuel }),
        Some(format!("/api/v1/entries/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchRefuel {
    pub filled_on: Option<NaiveDate>,
    pub odometer: Option<f64>,
    pub lines: Option<Vec<RefuelLineInput>>,
    pub station: Option<String>,
    pub missed_previous: Option<bool>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub time: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub driver_id: Option<Option<Uuid>>,
    pub reason: Option<String>,
    pub payment_method: Option<String>,
    pub discount: Option<f64>,
}

pub async fn patch_refuel(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchRefuel>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut r = data.refuels.into_iter().find(|r| r.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.filled_on {
        r.filled_on = v;
    }
    if let Some(v) = patch.odometer {
        r.odometer = v;
    }
    if let Some(v) = patch.lines {
        r.lines = v.iter().map(resolve_refuel_line).collect::<AppResult<_>>()?;
    }
    if let Some(v) = patch.station {
        r.station = v;
    }
    if let Some(v) = patch.missed_previous {
        r.missed_previous = v;
    }
    if let Some(v) = patch.note {
        r.note = v;
    }
    if let Some(v) = patch.time {
        r.details.time = v;
    }
    if let Some(v) = patch.driver_id {
        r.details.driver_id = v;
    }
    if let Some(v) = patch.reason {
        r.details.reason = v;
    }
    if let Some(v) = patch.payment_method {
        r.details.payment_method = v;
    }
    if let Some(v) = patch.discount {
        r.details.discount = v;
    }
    apply_actions(&state, &ctx, vec![Action::RefuelSaved { refuel: r.clone() }]).await?;
    Ok(Json(json!({ "id": id, "refuel": r })))
}

pub async fn delete_refuel(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::RefuelRemoved { refuel_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Mantenimiento (visitas y servicios)
// ---------------------------------------------------------------------------

pub async fn list_maintenance(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let logs: Vec<MaintenanceLog> = data
        .maintenance_logs
        .into_iter()
        .filter(|m| q.vehicle_id.is_none_or(|v| m.vehicle_id == v))
        .filter(|m| q.from.is_none_or(|d| m.performed_on >= d))
        .filter(|m| q.to.is_none_or(|d| m.performed_on <= d))
        .collect();
    Ok(Json(json!({ "total": logs.len(), "logs": logs, "visits": data.visits })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceItemInput {
    pub service: Option<ServiceType>,
    pub name: Option<String>,
    pub cost: f64,
    pub price: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateMaintenance {
    pub entry_id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub performed_on: Option<NaiveDate>,
    pub odometer: f64,
    #[serde(default)]
    pub workshop: String,
    pub items: Vec<MaintenanceItemInput>,
    pub details: Option<VisitDetails>,
}

pub async fn create_maintenance(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateMaintenance>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    if input.items.is_empty() {
        return Err(AppError::BadRequest("agrega al menos un servicio en items".into()).into());
    }
    let entry_id = input.entry_id.unwrap_or_else(Uuid::now_v7);
    let performed_on = input.performed_on.unwrap_or_else(|| ctx.fmt.today());
    let mut actions = Vec::with_capacity(input.items.len());
    let mut logs = Vec::with_capacity(input.items.len());
    for (idx, item) in input.items.iter().enumerate() {
        let log = MaintenanceLog {
            id: Uuid::now_v7(),
            entry_id: Some(entry_id),
            vehicle_id: input.vehicle_id,
            service: ServiceRef { service: item.service.unwrap_or(ServiceType::Other), name: item.name.clone() },
            performed_on,
            odometer: input.odometer,
            cost: item.cost,
            price: item.price,
            workshop: input.workshop.clone(),
            notes: item.notes.clone(),
        };
        let details = if idx == 0 { input.details.clone() } else { None };
        logs.push(log.clone());
        actions.push(Action::MaintenanceAdded { log, details });
    }
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/maintenance",
        &input,
        actions,
        StatusCode::CREATED,
        json!({ "entryId": entry_id, "logs": logs }),
        Some(format!("/api/v1/entries/{entry_id}")),
    )
    .await
}

/// Los servicios de una visita y sus detalles.
fn visit(data: FleetData, entry_id: Uuid) -> AppResult<(Vec<MaintenanceLog>, VisitDetails)> {
    let logs: Vec<_> = data.maintenance_logs.into_iter().filter(|l| l.entry_id == Some(entry_id)).collect();
    let details = data.visits.into_iter().find(|v| v.entry_id == entry_id).map(|v| v.details);
    match details {
        Some(details) if !logs.is_empty() => Ok((logs, details)),
        _ => Err(AppError::NotFound),
    }
}

pub async fn get_maintenance(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(entry_id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let (logs, details) = visit(load_fleet(&state, &ctx).await?, entry_id)?;
    Ok(Json(json!({ "entryId": entry_id, "logs": logs, "details": details })))
}

/// Un servicio de la visita. Con el `id` de uno que ya tenía, conserva lo que no se envíe.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchMaintenanceItem {
    pub id: Option<Uuid>,
    pub service: Option<ServiceType>,
    #[serde(default, deserialize_with = "nullable")]
    pub name: Option<Option<String>>,
    /// Antes del descuento de la visita. `price` es lo mismo.
    pub cost: Option<f64>,
    pub price: Option<f64>,
    #[serde(default, deserialize_with = "nullable")]
    pub notes: Option<Option<String>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchMaintenance {
    pub performed_on: Option<NaiveDate>,
    pub odometer: Option<f64>,
    pub workshop: Option<String>,
    /// La lista completa: el servicio que no esté se quita de la visita.
    pub items: Option<Vec<PatchMaintenanceItem>>,
    #[serde(default, deserialize_with = "nullable")]
    pub time: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub driver_id: Option<Option<Uuid>>,
    pub reason: Option<String>,
    pub payment_method: Option<String>,
    pub discount: Option<f64>,
    #[serde(default, deserialize_with = "nullable")]
    pub installments: Option<Option<Installments>>,
}

fn patched_logs(old: &[MaintenanceLog], items: Vec<PatchMaintenanceItem>) -> AppResult<Vec<MaintenanceLog>> {
    let Some(first) = old.first().filter(|_| !items.is_empty()) else {
        return Err(AppError::BadRequest("agrega al menos un servicio en items".into()));
    };
    items
        .into_iter()
        .map(|item| {
            let mut log = match item.id {
                Some(id) => old
                    .iter()
                    .find(|l| l.id == id)
                    .cloned()
                    .ok_or_else(|| AppError::BadRequest(format!("el servicio {id} no es de esta visita")))?,
                None => MaintenanceLog {
                    id: Uuid::now_v7(),
                    service: ServiceRef { service: ServiceType::Other, name: None },
                    cost: 0.0,
                    price: None,
                    notes: None,
                    ..first.clone()
                },
            };
            if let Some(service) = item.service {
                log.service = ServiceRef { service, name: None };
            }
            if let Some(name) = item.name {
                log.service.name = name;
            }
            match item.price.or(item.cost) {
                Some(price) => (log.cost, log.price) = (price, Some(price)),
                None if item.id.is_none() => {
                    return Err(AppError::BadRequest("cada servicio nuevo necesita su cost".into()));
                }
                None => {}
            }
            if let Some(notes) = item.notes {
                log.notes = notes;
            }
            Ok(log)
        })
        .collect()
}

pub async fn patch_maintenance(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(entry_id): Path<Uuid>,
    sent: Result<Json<PatchMaintenance>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let (replaced, mut details) = visit(load_fleet(&state, &ctx).await?, entry_id)?;
    let mut logs = match patch.items {
        Some(items) => patched_logs(&replaced, items)?,
        None => replaced.clone(),
    };
    for log in &mut logs {
        if let Some(v) = patch.performed_on {
            log.performed_on = v;
        }
        if let Some(v) = patch.odometer {
            log.odometer = v;
        }
        if let Some(v) = &patch.workshop {
            log.workshop = v.clone();
        }
    }
    if let Some(v) = patch.time {
        details.cost.time = v;
    }
    if let Some(v) = patch.driver_id {
        details.cost.driver_id = v;
    }
    if let Some(v) = patch.reason {
        details.cost.reason = v;
    }
    if let Some(v) = patch.payment_method {
        details.cost.payment_method = v;
    }
    if let Some(v) = patch.discount {
        details.cost.discount = v;
    }
    if let Some(v) = patch.installments {
        details.installments = v;
    }
    apply_actions(&state, &ctx, vec![Action::VisitUpdated { replaced, logs, details: Some(details) }]).await?;
    // El descuento se reparte entre los servicios: se devuelve como quedó.
    let (logs, details) = visit(load_fleet(&state, &ctx).await?, entry_id)?;
    Ok(Json(json!({ "entryId": entry_id, "logs": logs, "details": details })))
}

pub async fn delete_maintenance(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(entry_id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::VisitRemoved { entry_ids: vec![entry_id] }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Planes / Recordatorios de mantenimiento
// ---------------------------------------------------------------------------

pub async fn list_plans(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let plans: Vec<MaintenancePlan> = data
        .maintenance_plans
        .into_iter()
        .filter(|p| q.vehicle_id.is_none_or(|v| p.vehicle_id == v))
        .collect();
    Ok(Json(json!({ "total": plans.len(), "plans": plans })))
}

pub async fn get_plan(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "plan", |d| d.maintenance_plans.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePlan {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub target: Option<PlanTarget>,
    pub service: Option<ServiceType>,
    pub name: Option<String>,
    pub every_km: Option<f64>,
    pub every: Option<Every>,
    pub due_km: Option<f64>,
    pub due_on: Option<NaiveDate>,
    pub baseline_km: Option<f64>,
    pub baseline_on: Option<NaiveDate>,
    pub note: Option<String>,
}

pub async fn create_plan(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreatePlan>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let plan = MaintenancePlan {
        id,
        vehicle_id: input.vehicle_id,
        target: input.target.unwrap_or(PlanTarget::Service),
        service: ServiceRef { service: input.service.unwrap_or(ServiceType::Other), name: input.name.clone() },
        every_km: input.every_km,
        every: input.every.clone(),
        due_km: input.due_km,
        due_on: input.due_on,
        baseline_km: input.baseline_km.unwrap_or(0.0),
        baseline_on: input.baseline_on.unwrap_or_else(|| ctx.fmt.today()),
        note: input.note.clone(),
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/plans",
        &input,
        vec![Action::PlanSaved { plan: plan.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "plan": plan }),
        Some(format!("/api/v1/plans/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchPlan {
    pub target: Option<PlanTarget>,
    pub service: Option<ServiceType>,
    #[serde(default, deserialize_with = "nullable")]
    pub name: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub every_km: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub every: Option<Option<Every>>,
    #[serde(default, deserialize_with = "nullable")]
    pub due_km: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub due_on: Option<Option<NaiveDate>>,
    pub baseline_km: Option<f64>,
    pub baseline_on: Option<NaiveDate>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
}

pub async fn patch_plan(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchPlan>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut plan = data.maintenance_plans.into_iter().find(|p| p.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.target {
        plan.target = v;
    }
    if let Some(v) = patch.service {
        plan.service.service = v;
    }
    if let Some(v) = patch.name {
        plan.service.name = v;
    }
    if let Some(v) = patch.every_km {
        plan.every_km = v;
    }
    if let Some(v) = patch.every {
        plan.every = v;
    }
    if let Some(v) = patch.due_km {
        plan.due_km = v;
    }
    if let Some(v) = patch.due_on {
        plan.due_on = v;
    }
    if let Some(v) = patch.baseline_km {
        plan.baseline_km = v;
    }
    if let Some(v) = patch.baseline_on {
        plan.baseline_on = v;
    }
    if let Some(v) = patch.note {
        plan.note = v;
    }
    apply_actions(&state, &ctx, vec![Action::PlanSaved { plan: plan.clone() }]).await?;
    Ok(Json(json!({ "id": id, "plan": plan })))
}

pub async fn delete_plan(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::PlanRemoved { plan_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Documentos de vehículos
// ---------------------------------------------------------------------------

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DocumentQuery {
    vehicle_id: Option<Uuid>,
    #[serde(rename = "type")]
    document_type: Option<DocumentType>,
}

pub async fn list_documents(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<DocumentQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let docs: Vec<Document> = data
        .documents
        .into_iter()
        .filter(|d| q.vehicle_id.is_none_or(|v| d.vehicle_id == v))
        .filter(|d| q.document_type.is_none_or(|t| d.document_type == t))
        .collect();
    Ok(Json(json!({ "total": docs.len(), "documents": docs })))
}

pub async fn get_document(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "document", |d| d.documents.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDocument {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    #[serde(rename = "type")]
    pub document_type: DocumentType,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub issuer: String,
    pub issued_on: Option<NaiveDate>,
    pub expires_on: NaiveDate,
    #[serde(default)]
    pub cost: f64,
}

pub async fn create_document(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateDocument>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let doc = Document {
        id,
        vehicle_id: input.vehicle_id,
        document_type: input.document_type,
        number: input.number.clone(),
        issuer: input.issuer.clone(),
        issued_on: input.issued_on.unwrap_or_else(|| ctx.fmt.today()),
        expires_on: input.expires_on,
        cost: input.cost,
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/documents",
        &input,
        vec![Action::DocumentAdded { document: doc.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "document": doc }),
        None,
    )
    .await
}

/// Corregir el costo corrige también su gasto; en 0 lo borra y, si no tenía, lo crea.
pub async fn patch_document(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<DocumentChanges>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let changes = parse_json(sent)?;
    apply_actions(&state, &ctx, vec![Action::DocumentUpdated { document_id: id, changes }]).await?;
    let document = load_fleet(&state, &ctx).await?.documents.into_iter().find(|d| d.id == id);
    Ok(Json(json!({ "id": id, "document": document })))
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DeleteDocumentQuery {
    #[serde(default)]
    keep_expense: bool,
}

/// Borra también el gasto con lo que costó, salvo con `?keepExpense=true`.
pub async fn delete_document(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    Query(q): Query<DeleteDocumentQuery>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    let action = Action::DocumentRemoved { document_id: id, keep_expense: q.keep_expense };
    apply_actions(&state, &ctx, vec![action]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Lecturas de odómetro
// ---------------------------------------------------------------------------

pub async fn list_readings(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let readings: Vec<Reading> = data
        .readings
        .into_iter()
        .filter(|r| q.vehicle_id.is_none_or(|v| r.vehicle_id == v))
        .filter(|r| q.from.is_none_or(|d| r.read_on >= d))
        .filter(|r| q.to.is_none_or(|d| r.read_on <= d))
        .collect();
    Ok(Json(json!({ "total": readings.len(), "readings": readings })))
}

pub async fn get_reading(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "reading", |d| d.readings.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateReading {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub read_on: Option<NaiveDate>,
    pub odometer: f64,
}

pub async fn create_reading(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateReading>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let reading = Reading {
        id,
        vehicle_id: input.vehicle_id,
        read_on: input.read_on.unwrap_or_else(|| ctx.fmt.today()),
        odometer: input.odometer,
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/readings",
        &input,
        vec![Action::ReadingAdded { reading: reading.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "reading": reading }),
        Some(format!("/api/v1/entries/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchReading {
    pub read_on: Option<NaiveDate>,
    pub odometer: Option<f64>,
}

pub async fn patch_reading(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchReading>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut reading = data.readings.into_iter().find(|r| r.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.read_on {
        reading.read_on = v;
    }
    if let Some(v) = patch.odometer {
        reading.odometer = v;
    }
    apply_actions(&state, &ctx, vec![Action::ReadingUpdated { reading: reading.clone() }]).await?;
    Ok(Json(json!({ "id": id, "reading": reading })))
}

pub async fn delete_reading(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::ReadingRemoved { reading_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Rutas
// ---------------------------------------------------------------------------

pub async fn list_trips(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let data = load_fleet(&state, &ctx).await?;
    let trips: Vec<Trip> = data
        .trips
        .into_iter()
        .filter(|t| q.vehicle_id.is_none_or(|v| t.vehicle_id == v))
        .filter(|t| q.from.is_none_or(|d| t.made_on >= d))
        .filter(|t| q.to.is_none_or(|d| t.made_on <= d))
        .collect();
    Ok(Json(json!({ "total": trips.len(), "trips": trips })))
}

pub async fn get_trip(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    show_one(&state, ctx, "trip", |d| d.trips.into_iter().find(|x| x.id == id)).await
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateTrip {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub made_on: Option<NaiveDate>,
    pub distance: f64,
    pub note: Option<String>,
}

pub async fn create_trip(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateTrip>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let trip = Trip {
        id,
        vehicle_id: input.vehicle_id,
        made_on: input.made_on.unwrap_or_else(|| ctx.fmt.today()),
        distance: input.distance,
        odometer: None,
        note: input.note.clone(),
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/trips",
        &input,
        vec![Action::TripSaved { trip: trip.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "trip": trip }),
        Some(format!("/api/v1/entries/{id}")),
    )
    .await
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchTrip {
    pub made_on: Option<NaiveDate>,
    pub distance: Option<f64>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
}

pub async fn patch_trip(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchTrip>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let data = load_fleet(&state, &ctx).await?;
    let mut trip = data.trips.into_iter().find(|t| t.id == id).ok_or(AppError::NotFound)?;
    if let Some(v) = patch.made_on {
        trip.made_on = v;
    }
    if let Some(v) = patch.distance {
        trip.distance = v;
    }
    if let Some(v) = patch.note {
        trip.note = v;
    }
    apply_actions(&state, &ctx, vec![Action::TripSaved { trip: trip.clone() }]).await?;
    Ok(Json(json!({ "id": id, "trip": trip })))
}

pub async fn delete_trip(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::TripRemoved { trip_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Checklists
// ---------------------------------------------------------------------------

pub async fn list_checklists(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Query(q): Query<EntryFilterQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    ctx.require(Module::Checklist, Can::View)?;
    let vehicles: Vec<Uuid> =
        ctx.active_vehicles().iter().map(|v| v.id).filter(|id| q.vehicle_id.is_none_or(|v| *id == v)).collect();
    let mut tx = ctx.tx(&state.db).await?;
    let entries = entry::list(&mut tx, &api::costs(&vehicles, EntryKind::Checklist, ctx.own_scope())).await?;
    tx.commit().await?;
    let checklists: Vec<Checklist> = entries
        .iter()
        .map(|e| Checklist::from_entry(e, &ctx.fmt))
        .filter(|c| q.from.is_none_or(|d| c.done_on >= d))
        .filter(|c| q.to.is_none_or(|d| c.done_on <= d))
        .collect();
    Ok(Json(json!({ "total": checklists.len(), "checklists": checklists })))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchChecklist {
    pub done_on: Option<NaiveDate>,
    #[serde(default, deserialize_with = "nullable")]
    pub time: Option<Option<String>>,
    #[serde(default, deserialize_with = "nullable")]
    pub odometer: Option<Option<f64>>,
    #[serde(default, deserialize_with = "nullable")]
    pub driver_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "nullable")]
    pub note: Option<Option<String>>,
    /// Reemplaza todas las respuestas.
    pub answers: Option<Answers>,
}

pub async fn patch_checklist(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<PatchChecklist>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let patch = parse_json(sent)?;
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    tx.commit().await?;
    if e.kind() != EntryKind::Checklist {
        return Err(AppError::NotFound.into());
    }
    let mut c = Checklist::from_entry(&e, &ctx.fmt);
    if let Some(v) = patch.done_on {
        c.done_on = v;
    }
    if let Some(v) = patch.time {
        c.time = v;
    }
    if let Some(v) = patch.odometer {
        c.odometer = v;
    }
    if let Some(v) = patch.driver_id {
        c.driver_id = v;
    }
    if let Some(v) = patch.note {
        c.note = v;
    }
    if let Some(v) = patch.answers {
        c.answers = v;
    }
    apply_actions(&state, &ctx, vec![Action::ChecklistSaved { checklist: c.clone() }]).await?;
    Ok(Json(json!({ "id": id, "checklist": c })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateChecklist {
    pub id: Option<Uuid>,
    pub vehicle_id: Uuid,
    pub form_id: Uuid,
    pub done_on: Option<NaiveDate>,
    pub time: Option<String>,
    pub odometer: Option<f64>,
    pub driver_id: Option<Uuid>,
    pub note: Option<String>,
    pub answers: Answers,
}

pub async fn create_checklist(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    headers: HeaderMap,
    sent: Result<Json<CreateChecklist>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let input = parse_json(sent)?;
    let id = input.id.unwrap_or_else(Uuid::now_v7);
    let checklist = Checklist {
        id,
        vehicle_id: input.vehicle_id,
        form_id: Some(input.form_id),
        done_on: input.done_on.unwrap_or_else(|| ctx.fmt.today()),
        time: input.time.clone(),
        odometer: input.odometer,
        driver_id: input.driver_id,
        note: input.note.clone(),
        answers: input.answers.clone(),
    };
    run_idempotent_actions(
        &state,
        &ctx,
        &headers,
        "/api/v1/checklists",
        &input,
        vec![Action::ChecklistSaved { checklist: checklist.clone() }],
        StatusCode::CREATED,
        json!({ "id": id, "checklist": checklist }),
        Some(format!("/api/v1/checklists/{id}")),
    )
    .await
}

pub async fn delete_checklist(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    apply_actions(&state, &ctx, vec![Action::ChecklistRemoved { checklist_id: id }]).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Listas / Catálogos (soporta slugs en inglés y alias en español)
// ---------------------------------------------------------------------------

pub fn parse_catalog_kind(slug: &str) -> Option<CatalogKind> {
    if let Some(k) = CatalogKind::from_slug(slug) {
        return Some(k);
    }
    match slug.to_lowercase().as_str() {
        "fuel" | "combustibles" => Some(CatalogKind::Fuel),
        "gas_station" | "gas_stations" | "gasolineras" | "estaciones" => Some(CatalogKind::GasStation),
        "place" | "lugares" | "talleres" => Some(CatalogKind::Place),
        "expense_type" | "expense_types" | "gastos" | "tipos-gasto" => Some(CatalogKind::ExpenseType),
        "service_type" | "service_types" | "servicios" | "tipos-servicio" => Some(CatalogKind::ServiceType),
        "income_type" | "income_types" | "ingresos" | "tipos-ingreso" => Some(CatalogKind::IncomeType),
        "reason" | "motivos" => Some(CatalogKind::Reason),
        "payment_method" | "payment_methods" | "pagos" | "metodos-pago" => Some(CatalogKind::PaymentMethod),
        _ => None,
    }
}

pub async fn list_catalog(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(kind_slug): Path<String>,
    Query(q): Query<SearchQuery>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let kind = parse_catalog_kind(&kind_slug).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Can::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let items = catalog::list(&mut tx, kind, false).await?;
    tx.commit().await?;
    let needle = q.q.as_deref().unwrap_or("").trim().to_lowercase();
    let results: Vec<Value> = items
        .into_iter()
        .filter(|i| needle.is_empty() || i.name.to_lowercase().contains(&needle))
        .map(|i| {
            let fuel_kind = i.fuel().as_str();
            json!({
                "id": i.id,
                "name": i.name,
                "address": i.address.unwrap_or_default(),
                "fuelKind": fuel_kind,
                "separateAverage": i.separate_average,
                "active": i.active,
            })
        })
        .collect();
    Ok(Json(json!({
        "kind": kind.slug(),
        "title": kind.plural(),
        "total": results.len(),
        "items": results,
    })))
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateCatalogItem {
    pub name: String,
    #[serde(default)]
    pub address: String,
    pub fuel_kind: Option<String>,
    #[serde(default)]
    pub separate_average: bool,
}

pub async fn create_catalog_item(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(kind_slug): Path<String>,
    sent: Result<Json<CreateCatalogItem>, JsonRejection>,
) -> Result<Response, V1Error> {
    let ctx = ctx?;
    let kind = parse_catalog_kind(&kind_slug).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Can::Create)?;
    let input = parse_json(sent)?;
    let name = required(&input.name, 120, "el nombre")?;
    let address = optional(Some(input.address.as_str()).filter(|_| kind.has_address()), 200, "la dirección")?;
    let fuel_kind = if kind.is_fuel() {
        Some(
            input
                .fuel_kind
                .as_deref()
                .and_then(FuelKind::parse)
                .ok_or_else(|| AppError::BadRequest("elige fuelKind (liquid, lpg, cng o electric)".into()))?,
        )
    } else {
        None
    };
    let mut tx = ctx.tx(&state.db).await?;
    let id = catalog::insert(
        &mut tx,
        ctx.account.id,
        NewItem {
            kind,
            name: &name,
            address: address.as_deref(),
            fuel_kind,
            separate_average: kind.is_fuel() && input.separate_average,
            system_key: None,
        },
    )
    .await
    .map_err(|e| in_use_error(e, kind.with_article()))?;
    tx.commit().await?;
    Ok(json_response(
        StatusCode::CREATED,
        json!({ "id": id, "kind": kind.slug(), "name": name }),
        Some(&format!("/api/v1/lists/{}/{id}", kind.slug())),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchCatalogItem {
    pub name: Option<String>,
    pub address: Option<String>,
    pub fuel_kind: Option<String>,
    pub separate_average: Option<bool>,
    pub active: Option<bool>,
}

pub async fn patch_catalog_item(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path((kind_slug, id)): Path<(String, Uuid)>,
    sent: Result<Json<PatchCatalogItem>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    let kind = parse_catalog_kind(&kind_slug).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Can::Edit)?;
    let patch = parse_json(sent)?;
    let mut tx = ctx.tx(&state.db).await?;
    let existing = catalog::get(&mut tx, id).await?;
    if existing.kind != kind.as_str() {
        return Err(AppError::NotFound.into());
    }
    let existing_fuel = existing.fuel();
    let name = match patch.name {
        Some(n) => required(&n, 120, "el nombre")?,
        None => existing.name,
    };
    let address = match patch.address {
        Some(a) => optional(Some(a.as_str()).filter(|_| kind.has_address()), 200, "la dirección")?,
        None => existing.address.filter(|_| kind.has_address()),
    };
    let fuel_kind = if kind.is_fuel() {
        match patch.fuel_kind {
            Some(f) => Some(
                FuelKind::parse(&f)
                    .ok_or_else(|| AppError::BadRequest("elige fuelKind (liquid, lpg, cng o electric)".into()))?,
            ),
            None => Some(existing_fuel),
        }
    } else {
        None
    };
    let separate_average = kind.is_fuel() && patch.separate_average.unwrap_or(existing.separate_average);
    let active = patch.active.unwrap_or(existing.active);
    catalog::update(&mut tx, id, &name, address.as_deref(), fuel_kind, separate_average, active)
        .await
        .map_err(|e| in_use_error(e, kind.with_article()))?;
    tx.commit().await?;
    Ok(Json(json!({ "id": id, "name": name, "active": active })))
}

pub async fn delete_catalog_item(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path((kind_slug, id)): Path<(String, Uuid)>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    let kind = parse_catalog_kind(&kind_slug).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Can::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let existing = catalog::get(&mut tx, id).await?;
    if existing.kind != kind.as_str() {
        return Err(AppError::NotFound.into());
    }
    catalog::delete(&mut tx, id)
        .await
        .map_err(|e| in_use_error(e, &format!("«{}»", existing.name)))?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Usuarios, perfiles y formularios: uno solo y corrección parcial
// ---------------------------------------------------------------------------

/// Lo enviado sobre lo que ya había. Los objetos se combinan y lo demás se reemplaza.
fn merge(base: &mut Value, sent: Value) {
    match (base, sent) {
        (Value::Object(base), Value::Object(sent)) => {
            for (key, value) in sent {
                merge(base.entry(key).or_insert(Value::Null), value);
            }
        }
        (base, sent) => *base = sent,
    }
}

/// El formulario completo que espera el `PUT`, a partir de lo que hay (`current`) y lo que
/// llega. `fields` son los campos que se pueden enviar.
fn completed<T: DeserializeOwned>(current: &Value, fields: &[&str], sent: Value) -> AppResult<T> {
    let Some(object) = sent.as_object().filter(|o| !o.is_empty()) else {
        return Err(AppError::BadRequest("envía un objeto con lo que cambia".into()));
    };
    if let Some(unknown) = object.keys().find(|k| !fields.contains(&k.as_str())) {
        return Err(AppError::BadRequest(format!("«{unknown}» no se puede cambiar. Campos: {}", fields.join(", "))));
    }
    let mut form: Value = fields.iter().filter_map(|f| Some((f.to_string(), current.get(f)?.clone()))).collect();
    merge(&mut form, sent);
    serde_json::from_value(form).map_err(|e| AppError::BadRequest(format!("datos inválidos: {e}")))
}

/// El elemento con ese id dentro de `page[list]`.
fn find_in(page: impl Serialize, list: &str, id: Uuid) -> AppResult<Value> {
    let page = serde_json::to_value(page).map_err(|e| AppError::Internal(e.into()))?;
    page[list]
        .as_array()
        .and_then(|items| items.iter().find(|i| i["id"] == json!(id)))
        .cloned()
        .ok_or(AppError::NotFound)
}

async fn member_value(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<Value> {
    find_in(members::page(state, ctx).await?, "members", id)
}

pub async fn get_member(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    Ok(Json(json!({ "member": member_value(&state, &ctx?, id).await? })))
}

pub async fn patch_member(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<Value>, JsonRejection>,
) -> Result<Json<members::Saved>, V1Error> {
    const FIELDS: [&str; 11] = [
        "name", "documentId", "email", "phone", "licenseNumber", "licenseCategory", "licenseExpiresOn", "profileId",
        "vehicles", "active", "invite",
    ];
    let ctx = ctx?;
    ctx.require(Module::Members, Can::Edit)?;
    let sent = parse_json(sent)?;
    let mut current = member_value(&state, &ctx, id).await?;
    // Solo se le escribe si se pide.
    current["invite"] = json!(false);
    let form = completed(&current, &FIELDS, sent)?;
    members::update(State(state), Ok(ctx), Path(id), Ok(Json(form))).await.map_err(|e| ApiError::into_inner(e).into())
}

async fn profile_value(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<Value> {
    find_in(profiles::page(state, ctx).await?, "profiles", id)
}

pub async fn get_profile(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    Ok(Json(json!({ "profile": profile_value(&state, &ctx?, id).await? })))
}

pub async fn patch_profile(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<Value>, JsonRejection>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    ctx.require(Module::Profiles, Can::Edit)?;
    let sent = parse_json(sent)?;
    let current = profile_value(&state, &ctx, id).await?;
    let form = completed(&current, &["name", "vehicleScope", "dataScope", "permissions"], sent)?;
    profiles::update(State(state), Ok(ctx), Path(id), Ok(Json(form))).await.map_err(|e| ApiError::into_inner(e).into())
}

async fn form_value(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<Value> {
    find_in(checklists::page(state, ctx).await?, "forms", id)
}

pub async fn get_form(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<Value>, V1Error> {
    Ok(Json(json!({ "form": form_value(&state, &ctx?, id).await? })))
}

pub async fn patch_form(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<Value>, JsonRejection>,
) -> Result<StatusCode, V1Error> {
    let ctx = ctx?;
    ctx.require(Module::Forms, Can::Edit)?;
    let sent = parse_json(sent)?;
    let current = form_value(&state, &ctx, id).await?;
    let form = completed(&current, &["title", "description", "questions", "active"], sent)?;
    checklists::update_form(State(state), Ok(ctx), Path(id), Ok(Json(form)))
        .await
        .map_err(|e| ApiError::into_inner(e).into())
}

// ---------------------------------------------------------------------------
// Configuración de cuenta (PATCH parcial)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PatchSettings {
    pub name: Option<String>,
    pub country: Option<String>,
    pub currency: Option<String>,
    pub time_zone: Option<String>,
    pub volume_unit: Option<String>,
    pub gas_unit: Option<String>,
    pub consumption_unit: Option<String>,
    pub average_display: Option<String>,
    pub advance_distance: Option<i32>,
    pub advance_days: Option<i32>,
    pub date_format: Option<String>,
    pub number_format: Option<String>,
    pub currency_display: Option<String>,
    pub show_money_decimals: Option<bool>,
    pub three_decimal_volume: Option<bool>,
}

pub async fn patch_settings(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    sent: Result<Json<PatchSettings>, JsonRejection>,
) -> Result<Json<Value>, V1Error> {
    let ctx = ctx?;
    ctx.require_admin()?;
    let p = parse_json(sent)?;
    let a = &ctx.account;
    let merged = SettingsValues {
        name: p.name.unwrap_or_else(|| a.name.clone()),
        country: p.country.unwrap_or_else(|| a.country_code.trim().to_string()),
        currency: p.currency.unwrap_or_else(|| a.currency_code.trim().to_string()),
        time_zone: p.time_zone.unwrap_or_else(|| a.timezone.clone()),
        volume_unit: p.volume_unit.unwrap_or_else(|| a.volume_unit.clone()),
        gas_unit: p.gas_unit.unwrap_or_else(|| a.gas_unit.clone()),
        consumption_unit: p.consumption_unit.unwrap_or_else(|| a.consumption_unit.clone()),
        average_display: p.average_display.unwrap_or_else(|| a.average_display.clone()),
        advance_distance: p.advance_distance.unwrap_or(a.reminder_advance_distance),
        advance_days: p.advance_days.unwrap_or(a.reminder_advance_days),
        date_format: p.date_format.unwrap_or_else(|| a.date_format.clone()),
        number_format: p.number_format.unwrap_or_else(|| a.number_format.clone()),
        currency_display: p.currency_display.unwrap_or_else(|| a.currency_display.clone()),
        show_money_decimals: p.show_money_decimals.unwrap_or(a.show_money_decimals),
        three_decimal_volume: p.three_decimal_volume.unwrap_or(a.three_decimal_volume),
    };
    let settings = merged.checked()?;
    let mut tx = ctx.tx(&state.db).await?;
    if account::country(&mut tx, &settings.country_code).await?.is_none() {
        return Err(AppError::BadRequest("elige un país válido".into()).into());
    }
    account::update_settings(&mut tx, ctx.account.id, &settings).await?;
    tx.commit().await?;
    Ok(Json(json!({ "ok": true, "name": settings.name, "currency": settings.currency_code })))
}

// Re-export helpers for main.rs routing clarity.
pub use api::delete_attachment;
pub use api::upload as upload_attachment;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_english_and_spanish_catalog_slugs() {
        assert_eq!(parse_catalog_kind("fuels"), Some(CatalogKind::Fuel));
        assert_eq!(parse_catalog_kind("combustibles"), Some(CatalogKind::Fuel));
        assert_eq!(parse_catalog_kind("expense-types"), Some(CatalogKind::ExpenseType));
        assert_eq!(parse_catalog_kind("gastos"), Some(CatalogKind::ExpenseType));
        assert_eq!(parse_catalog_kind("service-types"), Some(CatalogKind::ServiceType));
        assert_eq!(parse_catalog_kind("servicios"), Some(CatalogKind::ServiceType));
        assert_eq!(parse_catalog_kind("payment-methods"), Some(CatalogKind::PaymentMethod));
        assert_eq!(parse_catalog_kind("pagos"), Some(CatalogKind::PaymentMethod));
        assert_eq!(parse_catalog_kind("unknown"), None);
    }

    #[test]
    fn calculates_missing_refuel_line_value() {
        let fuel = Uuid::now_v7();
        let line = resolve_refuel_line(&RefuelLineInput {
            tank: None,
            fuel_id: fuel,
            unit_price: Some(15_000.0),
            total: Some(45_000.0),
            quantity: None,
            full_tank: None,
            battery_start: None,
            battery_end: None,
            duration_minutes: None,
        })
        .unwrap();
        assert_eq!(line.tank, 1);
        assert!(line.full_tank);
        assert!((line.quantity - 3.0).abs() < 1e-9);

        let missing = resolve_refuel_line(&RefuelLineInput {
            tank: Some(1),
            fuel_id: fuel,
            unit_price: Some(15_000.0),
            total: None,
            quantity: None,
            full_tank: Some(false),
            battery_start: None,
            battery_end: None,
            duration_minutes: None,
        });
        assert!(missing.is_err());
    }

    #[test]
    fn null_clears_a_field_and_leaving_it_out_keeps_it() {
        let patch: PatchExpense = serde_json::from_str(r#"{"odometer":null}"#).unwrap();
        assert_eq!(patch.odometer, Some(None));
        assert!(patch.note.is_none());
        let patch: PatchContract = serde_json::from_str(r#"{"closedOn":null,"endsOn":"2027-01-31"}"#).unwrap();
        assert_eq!(patch.closed_on, Some(None));
        assert!(matches!(patch.ends_on, Some(Some(_))));
        assert!(patch.total_installments.is_none());
    }

    #[test]
    fn a_patch_completes_what_was_there() {
        let current = json!({ "name": "Taller", "permissions": { "refuel": { "view": true, "edit": false } }, "mine": true });
        let fields = ["name", "permissions"];
        let sent = json!({ "permissions": { "refuel": { "edit": true } } });
        let form: Value = completed(&current, &fields, sent).unwrap();
        assert_eq!(form, json!({ "name": "Taller", "permissions": { "refuel": { "view": true, "edit": true } } }));
        assert!(completed::<Value>(&current, &fields, json!({ "mine": false })).is_err());
        assert!(completed::<Value>(&current, &fields, json!({})).is_err());
    }

    #[test]
    fn a_visit_keeps_what_is_not_sent_of_its_services() {
        let log = MaintenanceLog {
            id: Uuid::now_v7(),
            entry_id: Some(Uuid::now_v7()),
            vehicle_id: Uuid::now_v7(),
            service: ServiceRef { service: ServiceType::OilChange, name: None },
            performed_on: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            odometer: 1000.0,
            cost: 90.0,
            price: Some(100.0),
            workshop: "Centro".into(),
            notes: Some("10W-40".into()),
        };
        let old = std::slice::from_ref(&log);
        let items = |v: Value| serde_json::from_value::<Vec<PatchMaintenanceItem>>(v).unwrap();
        let logs =
            patched_logs(old, items(json!([{ "id": log.id, "cost": 120 }, { "service": "brakes", "cost": 50 }]))).unwrap();
        assert_eq!((logs[0].service.service, logs[0].price), (ServiceType::OilChange, Some(120.0)));
        assert_eq!(logs[0].notes.as_deref(), Some("10W-40"));
        assert_eq!((logs[1].service.service, logs[1].notes.as_deref()), (ServiceType::Brakes, None));
        assert!(logs[1].same_visit(&log));
        // Sin precio nuevo, conserva el de antes del descuento.
        assert_eq!(patched_logs(old, items(json!([{ "id": log.id }]))).unwrap()[0].price, Some(100.0));
        assert!(patched_logs(old, items(json!([{ "id": Uuid::now_v7(), "cost": 1 }]))).is_err());
        assert!(patched_logs(old, items(json!([{ "service": "brakes" }]))).is_err());
        assert!(patched_logs(old, items(json!([]))).is_err());
    }

    #[test]
    fn parses_idempotency_key_header() {
        let mut headers = HeaderMap::new();
        assert_eq!(parse_idempotency_key(&headers).unwrap(), None);

        let key = Uuid::now_v7();
        headers.insert("idempotency-key", HeaderValue::from_str(&key.to_string()).unwrap());
        assert_eq!(parse_idempotency_key(&headers).unwrap(), Some(key));

        headers.insert("idempotency-key", HeaderValue::from_static("not-a-uuid"));
        assert!(parse_idempotency_key(&headers).is_err());
    }
}
