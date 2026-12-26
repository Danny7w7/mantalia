//! API JSON del panel de operación (`frontend/`).
//!
//! El panel carga todo con `GET /api/fleet` y envía cada cambio a
//! `POST /api/fleet/actions`. Lo que el usuario guarda de una vez llega como una
//! lista de acciones y se aplica en una sola transacción: todo o nada.

use std::collections::{HashMap, HashSet};

use axum::extract::rejection::JsonRejection;
use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use mantalia_core::checklist;
use mantalia_core::installments::Period;
use mantalia_core::odometer;
use mantalia_core::format::currency_symbol;
use mantalia_core::permissions::{Action as Can, Module, VehicleScope};
use mantalia_core::reminders::{self, RepeatUnit};
use mantalia_core::units::{DistanceUnit, FuelKind};
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::entries::{self, odometer_message, remove_files};
use super::members::require_manageable;
use crate::auth::Ctx;
use crate::db::Tx;
use crate::error::{sentence, AppError, AppResult};
use crate::models::catalog::{self, CatalogKind, NewItem};
use crate::models::entry::{Entry, EntryInput, EntryKind, LineInput, Target};
use crate::models::fleet::{
    self, Checklist, Contract, ContractKind, CostDetails, Document, DocumentType, Driver, Expense, ExtraCharge, FleetData, Frequency,
    Fuel, Installments, MaintenanceLog, MaintenancePlan, Payment, Period as Every, PlanTarget, Rate, RateException,
    Reading, Refuel, Scope, ServiceRef, ServiceType, Trip, Vehicle, VehicleDetails, Visit, VisitDetails,
};
use crate::models::vehicle::{CustomField, VehicleInput, VehicleRow, OWNERSHIP, VEHICLE_TYPES};
use crate::models::{account, attachment, entry, form, member, opt, reminder, vehicle};
use crate::views::Opt;
use crate::{stats, views, AppState};

// ---------------------------------------------------------------------------
// Errores
// ---------------------------------------------------------------------------

/// Como `AppError`, pero responde en JSON. `goto` dice a qué página ir cuando el
/// panel no puede seguir solo: iniciar sesión o crear la cuenta.
pub struct ApiError(AppError);

impl<E: Into<AppError>> From<E> for ApiError {
    fn from(e: E) -> Self {
        Self(e.into())
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    goto: Option<&'static str>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, goto) = match &self.0 {
            AppError::Unauthorized => (StatusCode::UNAUTHORIZED, Some("/login?next=/panel/")),
            AppError::UnauthorizedApi => (StatusCode::UNAUTHORIZED, None),
            AppError::NoAccount => (StatusCode::CONFLICT, Some("/accounts/new")),
            AppError::Forbidden => (StatusCode::FORBIDDEN, None),
            AppError::NotFound => (StatusCode::NOT_FOUND, None),
            AppError::Conflict(_) => (StatusCode::CONFLICT, None),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, None),
            AppError::TooMany => (StatusCode::TOO_MANY_REQUESTS, None),
            AppError::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, None),
        };
        let error = match &self.0 {
            AppError::Internal(e) => {
                tracing::error!(error = ?e, "error interno");
                "Ocurrió un error inesperado. Inténtalo de nuevo.".into()
            }
            other => sentence(&other.to_string()),
        };
        let mut res = (status, Json(ErrorBody { error, goto })).into_response();
        if matches!(self.0, AppError::UnauthorizedApi) {
            res.headers_mut().insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer realm=\"Mantalia\""));
        } else if matches!(self.0, AppError::TooMany) {
            res.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from_static("60"));
        }
        res
    }
}

impl ApiError {
    /// Para responder el mismo error con el formato de `/api/v1`.
    pub fn into_inner(self) -> AppError {
        self.0
    }
}

pub async fn not_found() -> ApiError {
    ApiError(AppError::NotFound)
}

pub fn body<T>(sent: Result<Json<T>, JsonRejection>) -> AppResult<T> {
    sent.map(|Json(value)| value).map_err(|e| {
        tracing::warn!(error = %e.body_text(), "el panel envió datos que no se entienden");
        AppError::BadRequest("los datos no tienen el formato esperado. Recarga la página".into())
    })
}

fn bad<T>(message: impl Into<String>) -> AppResult<T> {
    Err(AppError::BadRequest(message.into()))
}

// ---------------------------------------------------------------------------
// Carga
// ---------------------------------------------------------------------------

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    name: String,
    locale: String,
    currency: String,
    currency_symbol: String,
    currency_display: &'static str,
    number_format: &'static str,
    date_format: &'static str,
    money_decimals: u32,
    quantity_decimals: u32,
    time_zone: String,
    distance_unit: &'static str,
    /// Con cuánto se avisa antes de un vencimiento.
    alert_window_days: i32,
    alert_window_distance: i32,
    /// Mostrar los primeros pasos de una cuenta nueva.
    onboarding: bool,
    /// Lo que el perfil deja abrir en el menú.
    can_report: bool,
    can_see_members: bool,
    can_add_members: bool,
    can_edit_members: bool,
    can_delete_members: bool,
    can_see_profiles: bool,
    can_fill_checklists: bool,
    /// Los formularios, no los que ya se llenaron.
    can_see_checklists: bool,
    is_admin: bool,
    /// Las listas que puede abrir.
    lists: Vec<Opt>,
    /// Las cuentas del usuario: entre ellas se puede cambiar.
    accounts: Vec<AccountOption>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountOption {
    id: Uuid,
    name: String,
    is_owner: bool,
    /// Sin esto, le quitaron el acceso.
    active: bool,
    current: bool,
}

pub async fn show_account(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Account>, ApiError> {
    let ctx = ctx?;
    let mut tx = ctx.tx(&state.db).await?;
    let unit = distance_unit(&mut tx, &ctx).await?;
    tx.commit().await?;
    Ok(Json(Account {
        name: ctx.account.name.clone(),
        locale: format!("es-{}", ctx.account.country_code.trim()),
        currency: ctx.account.currency_code.trim().to_string(),
        currency_symbol: currency_symbol(ctx.fmt.currency()).to_string(),
        currency_display: ctx.fmt.money.display.as_str(),
        number_format: ctx.fmt.number.as_str(),
        date_format: ctx.fmt.date_format.as_str(),
        money_decimals: ctx.fmt.money.decimals(),
        quantity_decimals: if ctx.fmt.three_decimals { 3 } else { 2 },
        time_zone: ctx.fmt.tz.name().to_string(),
        distance_unit: unit.as_str(),
        alert_window_days: ctx.account.reminder_advance_days,
        alert_window_distance: ctx.account.reminder_advance_distance,
        onboarding: ctx.is_admin() && !ctx.account.onboarding_dismissed,
        can_report: ctx.can(Module::Report, Can::View),
        can_see_members: ctx.can(Module::Members, Can::View),
        can_add_members: ctx.can(Module::Members, Can::Create),
        can_edit_members: ctx.can(Module::Members, Can::Edit),
        can_delete_members: ctx.can(Module::Members, Can::Delete),
        can_see_profiles: ctx.can(Module::Profiles, Can::View),
        can_fill_checklists: ctx.can(Module::Checklist, Can::Create),
        can_see_checklists: ctx.can(Module::Forms, Can::View),
        is_admin: ctx.is_admin(),
        lists: CatalogKind::ALL
            .into_iter()
            .filter(|k| ctx.can(k.module(), Can::View))
            .map(|k| Opt::new(k.slug(), k.plural()))
            .collect(),
        accounts: ctx
            .accounts
            .iter()
            .map(|a| AccountOption {
                id: a.id,
                name: a.name.clone(),
                is_owner: a.is_owner,
                active: a.active,
                current: a.id == ctx.account.id,
            })
            .collect(),
    }))
}

pub async fn dismiss_onboarding(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let mut tx = ctx.tx(&state.db).await?;
    account::dismiss_onboarding(&mut tx, ctx.account.id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Con la que empieza un vehículo nuevo: la que más usa la cuenta o, si no hay, la del país.
pub(crate) async fn distance_unit(tx: &mut Tx, ctx: &Ctx) -> AppResult<DistanceUnit> {
    let mut count: HashMap<&str, usize> = HashMap::new();
    for v in ctx.active_vehicles() {
        *count.entry(v.distance_unit.as_str()).or_default() += 1;
    }
    if let Some(unit) = count.into_iter().max_by_key(|(_, n)| *n).and_then(|(u, _)| DistanceUnit::parse(u)) {
        return Ok(unit);
    }
    let country = account::country(tx, &ctx.account.country_code).await?;
    Ok(country.and_then(|c| DistanceUnit::parse(&c.distance_unit)).unwrap_or(DistanceUnit::Km))
}

pub async fn load(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<FleetData>, ApiError> {
    let ctx = ctx?;
    let mut tx = ctx.tx(&state.db).await?;
    let data = fleet_data(&mut tx, &ctx).await?;
    tx.commit().await?;
    Ok(Json(data))
}

/// Los registros de los vehículos activos que el perfil deja ver; lo demás llega vacío.
pub(crate) async fn fleet_data(tx: &mut Tx, ctx: &Ctx) -> AppResult<FleetData> {
    let ids: Vec<Uuid> = ctx.active_vehicles().iter().map(|v| v.id).collect();
    let scope = Scope { account_id: ctx.account.id, vehicles: &ids, own: ctx.own_scope(), timezone: ctx.fmt.tz.name() };
    let sees = |m| ctx.can(m, Can::View);
    let mut data = FleetData { services: fleet::services(tx).await?, ..Default::default() };
    if sees(Module::Income) {
        data.contracts = fleet::contracts(tx, &scope).await?;
        data.payments = fleet::payments(tx, &scope).await?;
    }
    if sees(Module::Service) {
        data.maintenance_logs = fleet::maintenance_logs(tx, &scope).await?;
        let entries = entry::list(tx, &costs(&ids, EntryKind::Service, ctx.own_scope())).await?;
        data.visits = entries.iter().map(|e| Visit::from_entry(e, &ctx.fmt)).collect();
    }
    if sees(Module::Reminder) {
        data.maintenance_plans = fleet::maintenance_plans(tx, &scope).await?;
    }
    if sees(Module::Expense) {
        data.documents = fleet::documents(tx, &scope).await?;
        data.expenses = expenses(tx, ctx, &ids).await?;
    }
    if sees(Module::Refuel) {
        data.refuels = refuels(tx, ctx, &ids).await?;
    }
    if sees(Module::Reading) {
        data.readings = fleet::readings(tx, &scope).await?;
    }
    if sees(Module::Route) {
        let routes = entry::list(tx, &costs(&ids, EntryKind::Route, ctx.own_scope())).await?;
        data.trips = routes.iter().filter(|e| e.is_plain_route()).map(|e| Trip::from_entry(e, &ctx.fmt)).collect();
    }
    let with_files: Vec<&str> = EntryKind::ALL
        .into_iter()
        .filter(|k| sees(k.module()))
        .map(EntryKind::as_str)
        .collect();
    data.attachments = fleet::attachments(tx, &scope, &with_files).await?;
    let mut lists = catalog::all(tx).await?;
    // El panel sugiere el primero de cada tipo: el más antiguo que no se promedia aparte.
    lists.sort_by_key(|i| (i.separate_average, i.id));
    for item in lists {
        if item.kind == CatalogKind::Fuel.as_str() {
            let kind = item.fuel();
            let unit = ctx.fmt.quantity_unit(kind).symbol();
            data.fuels.push(Fuel { id: item.id, name: item.name, kind: kind.as_str(), unit, active: item.active });
        } else if item.active {
            match CatalogKind::ALL.into_iter().find(|k| k.as_str() == item.kind) {
                Some(CatalogKind::ExpenseType) => data.expense_types.push(item.name),
                Some(CatalogKind::IncomeType) => data.income_types.push(item.name),
                Some(CatalogKind::Reason) => data.reasons.push(item.name),
                Some(CatalogKind::PaymentMethod) => data.payment_methods.push(item.name),
                _ => {}
            }
        }
    }
    // Con alcance propio, todo lo que se registra es de uno mismo.
    if ctx.own_scope().is_none() {
        data.people = member::drivers(tx, ctx.account.id).await?;
    }

    data.drivers = fleet::drivers(tx, &scope).await?;
    if !sees(Module::Members) {
        // Sin permiso para ver usuarios, de los demás solo se sabe el nombre.
        data.drivers.retain(|d| d.id == ctx.member.id || data.contracts.iter().any(|c| c.driver_id == d.id));
        for d in data.drivers.iter_mut().filter(|d| d.id != ctx.member.id) {
            *d = Driver {
                id: d.id,
                name: std::mem::take(&mut d.name),
                document_id: String::new(),
                phone: String::new(),
                license_category: String::new(),
                license_expires_on: None,
            };
        }
    }

    let open: HashMap<Uuid, Uuid> =
        data.contracts.iter().filter(|c| c.closed_on.is_none()).map(|c| (c.vehicle_id, c.driver_id)).collect();
    let mut readings: HashMap<Uuid, Vec<(DateTime<Utc>, f64)>> = HashMap::new();
    // Los inactivos solo salen en la lista de vehículos.
    let listed: Vec<Uuid> =
        ctx.vehicles.iter().filter(|v| v.active || sees(Module::Vehicles)).map(|v| v.id).collect();
    for (id, at, odo) in entry::odometer_points(tx, &listed).await? {
        readings.entry(id).or_default().push((at, odo.to_f64().unwrap_or(0.0)));
    }
    let locked = vehicle::with_records(tx, &listed).await?;
    let to_panel = |v: VehicleRow| {
        let own = readings.get(&v.id).map(Vec::as_slice).unwrap_or_default();
        let driver_id = open.get(&v.id).copied();
        Vehicle {
            id: v.id,
            details: ctx.can(Module::Vehicles, Can::Edit).then(|| VehicleDetails::from(&v)),
            unit_locked: locked.contains(&v.id),
            average_daily_km: fleet::average_daily(own, v.unit()),
            plate: v.plate.or(v.name).unwrap_or_else(|| format!("{} {}", v.brand, v.model)),
            vehicle_type: v.vehicle_type,
            brand: v.brand,
            model: v.model,
            year: v.year,
            color: v.color,
            status: if driver_id.is_some() { "active" } else { "idle" }.into(),
            odometer: own.iter().map(|(_, o)| *o).fold(0.0, f64::max),
            driver_id,
            fuel_kinds: [Some(v.fuel_kind), v.second_fuel_kind].into_iter().flatten().collect(),
            distance_unit: v.distance_unit,
        }
    };
    let (active, inactive): (Vec<_>, Vec<_>) =
        vehicle::rows(tx, &listed).await?.into_iter().partition(|v| v.active);
    data.vehicles = active.into_iter().map(to_panel).collect();
    data.inactive_vehicles = inactive.into_iter().map(to_panel).collect();
    Ok(data)
}

pub(crate) fn costs(vehicles: &[Uuid], kind: EntryKind, own_member: Option<Uuid>) -> entry::Filter {
    entry::Filter {
        vehicle_ids: vehicles.to_vec(),
        kinds: Some(vec![kind.as_str().into()]),
        own_member,
        ascending: true,
        ..Default::default()
    }
}

async fn expenses(tx: &mut Tx, ctx: &Ctx, vehicles: &[Uuid]) -> AppResult<Vec<Expense>> {
    let documents = fleet::document_entries(tx).await?;
    let entries = entry::list(tx, &costs(vehicles, EntryKind::Expense, ctx.own_scope())).await?;
    Ok(entries
        .iter()
        .map(|e| Expense::from_entry(e, &ctx.fmt, documents.contains(&e.row.id)))
        .collect())
}

async fn refuels(tx: &mut Tx, ctx: &Ctx, vehicles: &[Uuid]) -> AppResult<Vec<Refuel>> {
    // El consumo se mide entre repostajes, también los de otros conductores.
    let entries = entry::list(tx, &costs(vehicles, EntryKind::Refuel, None)).await?;
    let mut by_vehicle: HashMap<Uuid, Vec<&Entry>> = HashMap::new();
    for e in &entries {
        by_vehicle.entry(e.row.vehicle_id).or_default().push(e);
    }
    let mut insights = HashMap::new();
    for (id, own) in by_vehicle {
        let unit = ctx.vehicle(id)?.unit();
        insights.extend(views::refuel_insights(ctx, &stats::cycles_for_vehicle(&own, unit, &ctx.fmt), unit));
    }
    Ok(entries
        .iter()
        .filter(|e| visible(ctx, e))
        .map(|e| {
            let consumption = insights.remove(&e.row.id).map(|i| i.consumption).filter(|c| !c.is_empty());
            Refuel::from_entry(e, &ctx.fmt, consumption)
        })
        .collect())
}

/// Con alcance propio, solo los registros del miembro o creados por él.
pub fn visible(ctx: &Ctx, e: &Entry) -> bool {
    let own = ctx.own_scope();
    own.is_none() || e.row.member_id == own || e.row.created_by == own
}

// ---------------------------------------------------------------------------
// Adjuntos
// ---------------------------------------------------------------------------

pub async fn upload(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    files: Multipart,
) -> Result<StatusCode, ApiError> {
    entries::add_files(&state, &ctx?, id, files).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_attachment(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    entries::remove_file(&state, &ctx?, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Cambios
// ---------------------------------------------------------------------------

/// Las mismas acciones de `frontend/src/store/fleet-reducer.ts`.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum Action {
    #[serde(rename = "payment/added")]
    PaymentAdded { payment: Payment },
    #[serde(rename = "payment/removed")]
    PaymentRemoved { payment_id: Uuid },
    /// Pasa un pago a otro contrato del mismo vehículo, o lo deja sin contrato.
    #[serde(rename = "payment/moved")]
    PaymentMoved {
        payment_id: Uuid,
        contract_id: Option<Uuid>,
        #[serde(default)]
        is_deposit: bool,
    },
    #[serde(rename = "income/saved")]
    IncomeSaved { income: Payment },
    /// Los detalles son de la visita: se toman los del primer servicio.
    #[serde(rename = "maintenance/added")]
    MaintenanceAdded { log: MaintenanceLog, details: Option<VisitDetails> },
    /// Sin `details`, cada registro conserva los suyos.
    #[serde(rename = "visit/updated")]
    VisitUpdated { replaced: Vec<MaintenanceLog>, logs: Vec<MaintenanceLog>, details: Option<VisitDetails> },
    #[serde(rename = "visit/removed")]
    VisitRemoved { entry_ids: Vec<Uuid> },
    #[serde(rename = "service/added")]
    ServiceAdded { service: ServiceRef },
    #[serde(rename = "plan/saved")]
    PlanSaved { plan: MaintenancePlan },
    #[serde(rename = "plan/removed")]
    PlanRemoved { plan_id: Uuid },
    #[serde(rename = "document/added")]
    DocumentAdded { document: Document },
    /// Corrige solo lo que llega. El costo también corrige, crea o borra su gasto.
    #[serde(rename = "document/updated")]
    DocumentUpdated { document_id: Uuid, changes: DocumentChanges },
    /// Borra el documento y el gasto con lo que costó, salvo que se pida conservarlo.
    #[serde(rename = "document/removed")]
    DocumentRemoved {
        document_id: Uuid,
        #[serde(default)]
        keep_expense: bool,
    },
    #[serde(rename = "vehicle/added")]
    VehicleAdded { vehicle: Vehicle, plans: Vec<MaintenancePlan> },
    #[serde(rename = "vehicle/updated")]
    VehicleUpdated { vehicle: Vehicle },
    #[serde(rename = "vehicle/activated")]
    VehicleActivated { vehicle_id: Uuid, active: bool },
    #[serde(rename = "vehicle/removed")]
    VehicleRemoved { vehicle_id: Uuid },
    #[serde(rename = "driver/saved")]
    DriverSaved { driver: Driver },
    #[serde(rename = "contract/started")]
    ContractStarted { contract: Contract, deposit: Option<Payment> },
    #[serde(rename = "contract/closed")]
    ContractClosed { contract_id: Uuid, on: NaiveDate },
    #[serde(rename = "contracts/updated")]
    ContractsUpdated { contracts: Vec<Contract> },
    /// Corrige todos los datos de un contrato, menos el vehículo. Sin `closedOn`, queda abierto.
    #[serde(rename = "contract/corrected")]
    ContractCorrected { contract: Contract },
    /// Elimina un contrato que no tiene pagos.
    #[serde(rename = "contract/removed")]
    ContractRemoved { contract_id: Uuid },
    /// Agrega o corrige un cobro adicional en un contrato (abierto o cerrado).
    #[serde(rename = "charge/saved")]
    ChargeSaved { contract_id: Uuid, charge: ExtraCharge },
    /// Elimina un cobro adicional de un contrato (abierto o cerrado).
    #[serde(rename = "charge/removed")]
    ChargeRemoved { contract_id: Uuid, charge_id: String },
    #[serde(rename = "expense/saved")]
    ExpenseSaved { expense: Expense },
    #[serde(rename = "expense/removed")]
    ExpenseRemoved { expense_id: Uuid },
    #[serde(rename = "refuel/saved")]
    RefuelSaved { refuel: Refuel },
    #[serde(rename = "refuel/removed")]
    RefuelRemoved { refuel_id: Uuid },
    #[serde(rename = "reading/added")]
    ReadingAdded { reading: Reading },
    #[serde(rename = "reading/updated")]
    ReadingUpdated { reading: Reading },
    #[serde(rename = "reading/removed")]
    ReadingRemoved { reading_id: Uuid },
    #[serde(rename = "trip/saved")]
    TripSaved { trip: Trip },
    #[serde(rename = "trip/removed")]
    TripRemoved { trip_id: Uuid },
    #[serde(rename = "checklist/saved")]
    ChecklistSaved { checklist: Checklist },
    #[serde(rename = "checklist/removed")]
    ChecklistRemoved { checklist_id: Uuid },
}

/// Lo que se corrige de un documento; lo que no llega se conserva.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DocumentChanges {
    #[serde(rename = "type")]
    pub document_type: Option<DocumentType>,
    pub number: Option<String>,
    pub issuer: Option<String>,
    pub issued_on: Option<NaiveDate>,
    pub expires_on: Option<NaiveDate>,
    pub cost: Option<f64>,
}

pub async fn apply(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    body: Result<Json<Vec<Action>>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    let actions = self::body(body)?;
    apply_actions(&state, &ctx, actions).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Aplica un lote de acciones en una sola transacción y borra los adjuntos huérfanos.
pub(crate) async fn apply_actions(state: &AppState, ctx: &Ctx, actions: Vec<Action>) -> AppResult<()> {
    let tx = ctx.tx(&state.db).await?;
    let (tx, files) = apply_in_tx(ctx, tx, actions).await?;
    tx.commit().await?;
    remove_files(state, &files).await;
    Ok(())
}

/// Aplica un lote de acciones dentro de una transacción ya abierta (útil para idempotencia atómica).
pub(crate) async fn apply_in_tx(ctx: &Ctx, tx: Tx, actions: Vec<Action>) -> AppResult<(Tx, Vec<String>)> {
    let vehicles = ctx.active_vehicles().iter().map(|v| v.id).collect();
    let mut change = Change { ctx, tx, vehicles, files: vec![] };
    // Los servicios que llegan juntos y son de la misma visita van en un solo registro.
    let mut visit: Vec<MaintenanceLog> = vec![];
    let mut visit_details = None;
    for action in actions {
        match action {
            Action::MaintenanceAdded { log, details } => {
                if visit.first().is_some_and(|first| !first.same_visit(&log)) {
                    change.visit_added(&std::mem::take(&mut visit), visit_details.take()).await.map_err(repeated)?;
                }
                if visit.is_empty() {
                    visit_details = details;
                }
                visit.push(log);
            }
            other => {
                change.visit_added(&std::mem::take(&mut visit), visit_details.take()).await.map_err(repeated)?;
                change.run(other).await.map_err(repeated)?;
            }
        }
    }
    change.visit_added(&visit, visit_details).await.map_err(repeated)?;
    let Change { tx, files, .. } = change;
    Ok((tx, files))
}

/// Dos envíos iguales, o dos personas asignando el mismo vehículo a la vez.
fn repeated(e: AppError) -> AppError {
    if let AppError::Internal(inner) = &e {
        let code = inner.downcast_ref::<sqlx::Error>().and_then(|e| e.as_database_error()).and_then(|d| d.code());
        if code.as_deref() == Some("23505") {
            return AppError::BadRequest("esto ya se había registrado".into());
        }
    }
    e
}

/// Una petición en curso: quién la hace, su transacción y los vehículos que puede tocar.
struct Change<'a> {
    ctx: &'a Ctx,
    tx: Tx,
    vehicles: HashSet<Uuid>,
    /// Adjuntos de registros borrados, para quitarlos del disco al confirmar.
    files: Vec<String>,
}

/// Un registro nuevo del histórico; lo que no aplica queda en `Default`.
#[derive(Default)]
struct NewEntry {
    id: Uuid,
    vehicle_id: Uuid,
    kind: &'static str,
    occurred_at: DateTime<Utc>,
    odometer: Option<Decimal>,
    amount: Decimal,
    member_id: Option<Uuid>,
    place_id: Option<Uuid>,
    payment_method_id: Option<Uuid>,
    income_type_id: Option<Uuid>,
    notes: Option<String>,
    contract_id: Option<Uuid>,
    is_deposit: bool,
    reference: Option<String>,
}

impl Change<'_> {
    async fn run(&mut self, action: Action) -> AppResult<()> {
        match action {
            Action::PaymentAdded { payment } => self.payment_added(payment).await,
            Action::PaymentRemoved { payment_id } => self.entry_removed(payment_id, EntryKind::Income).await,
            Action::PaymentMoved { payment_id, contract_id, is_deposit } => {
                self.payment_moved(payment_id, contract_id, is_deposit).await
            }
            Action::IncomeSaved { income } => self.income_saved(income).await,
            Action::MaintenanceAdded { log, details } => self.visit_added(&[log], details).await,
            Action::VisitUpdated { replaced, logs, details } => self.visit_updated(&replaced, &logs, details).await,
            Action::VisitRemoved { entry_ids } => self.visit_removed(&entry_ids).await,
            Action::ServiceAdded { service } => self.service_item(&service).await.map(drop),
            Action::PlanSaved { plan } => self.plan_saved(plan).await,
            Action::PlanRemoved { plan_id } => self.plan_removed(plan_id).await,
            Action::DocumentAdded { document } => self.document_added(document).await,
            Action::DocumentUpdated { document_id, changes } => self.document_updated(document_id, changes).await,
            Action::DocumentRemoved { document_id, keep_expense } => {
                self.document_removed(document_id, keep_expense).await
            }
            Action::VehicleAdded { vehicle, plans } => self.vehicle_added(vehicle, plans).await,
            Action::VehicleUpdated { vehicle } => self.vehicle_updated(vehicle).await,
            Action::VehicleActivated { vehicle_id, active } => self.vehicle_activated(vehicle_id, active).await,
            Action::VehicleRemoved { vehicle_id } => self.vehicle_removed(vehicle_id).await,
            Action::DriverSaved { driver } => self.driver_saved(driver).await,
            Action::ContractStarted { contract, deposit } => self.contract_started(contract, deposit).await,
            Action::ContractClosed { contract_id, on } => self.contract_closed(contract_id, on).await,
            Action::ContractsUpdated { contracts } => self.contracts_updated(contracts).await,
            Action::ContractCorrected { contract } => self.contract_corrected(contract).await,
            Action::ContractRemoved { contract_id } => self.contract_removed(contract_id).await,
            Action::ChargeSaved { contract_id, charge } => self.charge_saved(contract_id, charge).await,
            Action::ChargeRemoved { contract_id, charge_id } => self.charge_removed(contract_id, charge_id).await,
            Action::ExpenseSaved { expense } => self.expense_saved(expense).await,
            Action::ExpenseRemoved { expense_id } => self.entry_removed(expense_id, EntryKind::Expense).await,
            Action::RefuelSaved { refuel } => self.refuel_saved(refuel).await,
            Action::RefuelRemoved { refuel_id } => self.entry_removed(refuel_id, EntryKind::Refuel).await,
            Action::ReadingAdded { reading } => self.reading_added(reading).await,
            Action::ReadingUpdated { reading } => self.reading_updated(reading).await,
            Action::ReadingRemoved { reading_id } => self.entry_removed(reading_id, EntryKind::Reading).await,
            Action::TripSaved { trip } => self.trip_saved(trip).await,
            Action::TripRemoved { trip_id } => self.entry_removed(trip_id, EntryKind::Route).await,
            Action::ChecklistSaved { checklist } => self.checklist_saved(checklist).await,
            Action::ChecklistRemoved { checklist_id } => self.entry_removed(checklist_id, EntryKind::Checklist).await,
        }
    }

    // --- Comprobaciones -----------------------------------------------------

    fn vehicle(&self, id: Uuid) -> AppResult<()> {
        if self.vehicles.contains(&id) {
            Ok(())
        } else {
            Err(AppError::NotFound)
        }
    }

    /// Los contratos son de toda la flota: quien solo ve lo suyo no los cambia.
    fn manages_contracts(&self, action: Can) -> AppResult<()> {
        self.ctx.require(Module::Income, action)?;
        if self.ctx.own_scope().is_some() {
            Err(AppError::Forbidden)
        } else {
            Ok(())
        }
    }

    fn not_future(&self, date: NaiveDate) -> AppResult<()> {
        valid_date(date)?;
        if date > self.ctx.fmt.today() {
            return bad("la fecha no puede ser futura");
        }
        Ok(())
    }

    fn noon(&self, date: NaiveDate) -> DateTime<Utc> {
        self.ctx.fmt.to_utc(date.and_time(NaiveTime::from_hms_opt(12, 0, 0).unwrap_or_default()))
    }

    /// El panel solo pide la fecha: hoy toma la hora actual y otro día, el mediodía.
    fn moment(&self, date: NaiveDate) -> DateTime<Utc> {
        if date == self.ctx.fmt.today() {
            Utc::now()
        } else {
            self.noon(date)
        }
    }

    /// Como el panel no pide la hora, las lecturas del mismo día no se comparan.
    async fn check_odometer(&mut self, vehicle_id: Uuid, date: NaiveDate, value: f64, editing: &[Uuid]) -> AppResult<()> {
        let fmt = &self.ctx.fmt;
        let at = self.noon(date).naive_utc();
        let readings: Vec<_> = entry::readings(&mut self.tx, vehicle_id, None)
            .await?
            .into_iter()
            .filter(|r| !editing.contains(&r.entry_id) && fmt.local_date(&r.at.and_utc()) != date)
            .collect();
        match odometer::validate(&readings, at, value) {
            Ok(()) => Ok(()),
            Err(e) => {
                let unit = self.ctx.vehicle(vehicle_id).map(|v| v.unit()).unwrap_or(DistanceUnit::Km);
                bad(format!("odómetro: {}", odometer_message(fmt, unit, &e)))
            }
        }
    }

    /// La llave foránea no distingue cuentas, así que se comprueba aquí.
    async fn check_member(&mut self, id: Uuid) -> AppResult<()> {
        member::get(&mut self.tx, self.ctx.account.id, id).await?;
        Ok(())
    }

    // --- Listas de la cuenta ------------------------------------------------

    async fn find_item(&mut self, kind: CatalogKind, key: Option<&str>, name: &str) -> AppResult<Option<Uuid>> {
        Ok(sqlx::query_scalar(
            "SELECT id FROM catalog_items WHERE kind = $1 AND (system_key = $2 OR lower(name) = lower($3))
             ORDER BY system_key = $2 DESC NULLS LAST LIMIT 1",
        )
        .bind(kind.as_str())
        .bind(key)
        .bind(name)
        .fetch_optional(&mut *self.tx)
        .await?)
    }

    /// Un elemento que el panel da por hecho: si la cuenta no lo tiene, se crea.
    async fn keyed_item(&mut self, kind: CatalogKind, (key, name): (&str, &str)) -> AppResult<Uuid> {
        if let Some(id) = self.find_item(kind, Some(key), name).await? {
            return Ok(id);
        }
        let item = NewItem { kind, name, address: None, fuel_kind: None, separate_average: false, system_key: Some(key) };
        Ok(catalog::insert(&mut self.tx, self.ctx.account.id, item).await?)
    }

    /// Un elemento que escribió el usuario: crearlo requiere permiso.
    async fn named_item(&mut self, kind: CatalogKind, name: &str) -> AppResult<Uuid> {
        if let Some(id) = self.find_item(kind, None, name).await? {
            return Ok(id);
        }
        self.ctx.require(kind.module(), Can::Create)?;
        Ok(catalog::find_or_create(&mut self.tx, self.ctx.account.id, kind, name).await?)
    }

    async fn service_item(&mut self, service: &ServiceRef) -> AppResult<Uuid> {
        let kind = CatalogKind::ServiceType;
        match service.keyed() {
            Some(ServiceType::Other) => self.named_item(kind, ServiceType::Other.label()).await,
            Some(known) => self.keyed_item(kind, (known.key(), known.label())).await,
            None => {
                let name = required(service.name.as_deref().unwrap_or_default(), 120, "el nombre del servicio")?;
                self.named_item(kind, &name).await
            }
        }
    }

    // --- Registros ----------------------------------------------------------

    async fn insert_entry(&mut self, e: NewEntry) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO entries (id, account_id, vehicle_id, kind, occurred_at, odometer, amount, member_id, place_id,
                payment_method_id, income_type_id, notes, contract_id, is_deposit, reference, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)",
        )
        .bind(e.id)
        .bind(self.ctx.account.id)
        .bind(e.vehicle_id)
        .bind(e.kind)
        .bind(e.occurred_at)
        .bind(e.odometer)
        .bind(e.amount)
        .bind(e.member_id)
        .bind(e.place_id)
        .bind(e.payment_method_id)
        .bind(e.income_type_id)
        .bind(e.notes)
        .bind(e.contract_id)
        .bind(e.is_deposit)
        .bind(e.reference)
        .bind(self.ctx.member.id)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn insert_item(
        &mut self,
        id: Uuid,
        entry_id: Uuid,
        type_id: Uuid,
        amount: Decimal,
        position: usize,
        notes: Option<String>,
    ) -> AppResult<()> {
        sqlx::query(
            "INSERT INTO entry_items (id, account_id, entry_id, type_id, amount, position, notes)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(self.ctx.account.id)
        .bind(entry_id)
        .bind(type_id)
        .bind(amount)
        .bind(position as i32)
        .bind(notes)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    // --- Pagos --------------------------------------------------------------

    async fn payment_added(&mut self, p: Payment) -> AppResult<()> {
        self.ctx.require(Module::Income, Can::Create)?;
        self.vehicle(p.vehicle_id)?;
        self.not_future(p.paid_on)?;
        let amount = money(p.amount)?;
        if amount.is_zero() {
            return bad("escribe el valor del pago");
        }
        let own = self.ctx.own_scope();
        match p.contract_id {
            Some(id) => {
                let contract = fleet::contract(&mut self.tx, id).await?;
                if contract.vehicle_id != p.vehicle_id || own.is_some_and(|me| me != contract.driver_id) {
                    return Err(AppError::NotFound);
                }
            }
            None if p.is_deposit => return bad("el depósito necesita un contrato"),
            None => {}
        }
        let member_id = own.or(p.driver_id);
        if let Some(id) = member_id {
            self.check_member(id).await?;
        }
        let odometer = p.odometer.map(distance).transpose()?;
        if let Some(value) = p.odometer {
            self.check_odometer(p.vehicle_id, p.paid_on, value, &[]).await?;
        }
        let payment_method_id = match p.method {
            Some(m) => Some(self.keyed_item(CatalogKind::PaymentMethod, m.item()).await?),
            None => None,
        };
        let income_type_id = Some(self.keyed_item(CatalogKind::IncomeType, fleet::RENTAL).await?);
        self.insert_entry(NewEntry {
            id: p.id,
            vehicle_id: p.vehicle_id,
            kind: "income",
            occurred_at: self.moment(p.paid_on),
            odometer,
            amount,
            member_id,
            payment_method_id,
            income_type_id,
            notes: optional(p.note.as_deref(), 2000, "la nota")?,
            contract_id: p.contract_id,
            is_deposit: p.is_deposit,
            reference: optional(p.reference.as_deref(), 120, "la referencia")?,
            ..Default::default()
        })
        .await
    }

    /// Un ingreso que no es la cuota de un contrato, o la corrección de cualquiera.
    /// A qué contrato cubre y si es un depósito no cambian.
    async fn income_saved(&mut self, p: Payment) -> AppResult<()> {
        let current = self.editing(p.id, p.vehicle_id, EntryKind::Income).await?;
        let contract: Option<Uuid> = sqlx::query_scalar("SELECT contract_id FROM entries WHERE id = $1")
            .bind(p.id)
            .fetch_optional(&mut *self.tx)
            .await?
            .flatten();
        let before = current.as_ref().map(|e| &e.row);
        let details = CostDetails {
            time: p.time.clone(),
            // El pago de un contrato es de su conductor.
            driver_id: if contract.is_some() { before.and_then(|r| r.member_id) } else { p.driver_id },
            reason: before.and_then(|r| r.reason_name.clone()).unwrap_or_default(),
            payment_method: p.payment_method.clone(),
            discount: 0.0,
        };
        let mut input =
            self.draft(current.as_ref(), p.vehicle_id, EntryKind::Income, p.paid_on, &details).await?;
        input.amount = money(p.amount)?;
        if input.amount.is_zero() {
            return bad("escribe el valor del ingreso");
        }
        input.income_type_id = self.optional_item(CatalogKind::IncomeType, &p.income_type, "el tipo de ingreso").await?;
        input.installments = parts(p.installments.as_ref())?;
        input.odometer = p.odometer.map(distance).transpose()?;
        if let Some(value) = p.odometer {
            self.check_odometer(p.vehicle_id, p.paid_on, value, &[p.id]).await?;
        }
        input.notes = optional(p.note.as_deref(), 2000, "la nota")?;
        self.store(p.id, current.as_ref(), &input).await?;
        sqlx::query("UPDATE entries SET reference = $2 WHERE id = $1")
            .bind(p.id)
            .bind(optional(p.reference.as_deref(), 120, "la referencia")?)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    async fn payment_moved(&mut self, id: Uuid, contract_id: Option<Uuid>, is_deposit: bool) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        let e = entry::get(&mut self.tx, id).await?;
        self.vehicle(e.row.vehicle_id)?;
        if e.kind() != EntryKind::Income {
            return Err(AppError::NotFound);
        }
        let driver_id = match contract_id {
            Some(contract_id) => {
                let k = fleet::contract(&mut self.tx, contract_id).await?;
                if k.vehicle_id != e.row.vehicle_id {
                    return bad("ese contrato es de otro vehículo");
                }
                Some(k.driver_id)
            }
            None if is_deposit => return bad("el depósito necesita un contrato"),
            None => None,
        };
        // El pago de un contrato es de su conductor.
        sqlx::query(
            "UPDATE entries SET contract_id = $2, is_deposit = $3, member_id = COALESCE($4, member_id), updated_at = now()
             WHERE id = $1",
        )
        .bind(id)
        .bind(contract_id)
        .bind(is_deposit)
        .bind(driver_id)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    async fn entry_removed(&mut self, id: Uuid, kind: EntryKind) -> AppResult<()> {
        self.ctx.require(kind.module(), Can::Delete)?;
        let vehicles: Vec<Uuid> = self.vehicles.iter().copied().collect();
        let files = attachment::storage_keys_for_entry(&mut self.tx, id).await?;
        let removed = sqlx::query(
            "DELETE FROM entries WHERE id = $1 AND kind = $4 AND vehicle_id = ANY($2)
               AND ($3::uuid IS NULL OR member_id = $3 OR created_by = $3)",
        )
        .bind(id)
        .bind(vehicles)
        .bind(self.ctx.own_scope())
        .bind(kind.as_str())
        .execute(&mut *self.tx)
        .await?;
        if removed.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
        self.files.extend(files);
        Ok(())
    }

    // --- Gastos, repostajes y lecturas --------------------------------------

    /// El registro que se corrige, con permiso para hacerlo, o `None` si es nuevo.
    async fn editing(&mut self, id: Uuid, vehicle_id: Uuid, kind: EntryKind) -> AppResult<Option<Entry>> {
        self.vehicle(vehicle_id)?;
        let current = match entry::get(&mut self.tx, id).await {
            Ok(e) => e,
            Err(sqlx::Error::RowNotFound) => {
                self.ctx.require(kind.module(), Can::Create)?;
                return Ok(None);
            }
            Err(e) => return Err(e.into()),
        };
        if current.kind() != kind || current.row.vehicle_id != vehicle_id || !visible(self.ctx, &current) {
            return Err(AppError::NotFound);
        }
        self.ctx.require(kind.module(), Can::Edit)?;
        Ok(Some(current))
    }

    /// Lo que ya tenía el registro, con la fecha y los detalles nuevos.
    async fn draft(
        &mut self,
        current: Option<&Entry>,
        vehicle_id: Uuid,
        kind: EntryKind,
        on: NaiveDate,
        details: &CostDetails,
    ) -> AppResult<EntryInput> {
        let time = match details.time.as_deref() {
            Some(t) => match NaiveTime::parse_from_str(t, "%H:%M") {
                Ok(t) => Some(t),
                Err(_) => return bad("la hora no es válida"),
            },
            None => None,
        };
        let mut input = match current {
            Some(e) => EntryInput::from_cost(e),
            None => {
                let mut input = EntryInput::new(vehicle_id, kind, self.moment(on));
                input.member_id = self.ctx.own_scope();
                input
            }
        };
        // Sin cambios se conserva tal cual, hasta los segundos.
        let fmt = &self.ctx.fmt;
        let same = current.is_some()
            && fmt.local_date(&input.occurred_at) == on
            && time.is_none_or(|t| fmt.input_time(&input.occurred_at) == t.format("%H:%M").to_string());
        if !same {
            self.not_future(on)?;
            input.occurred_at = time.map_or_else(|| self.moment(on), |t| fmt.to_utc(on.and_time(t)));
            if input.occurred_at > Utc::now() {
                return bad("la hora no puede ser futura");
            }
        }
        if self.ctx.own_scope().is_none() && input.member_id != details.driver_id {
            if let Some(id) = details.driver_id {
                self.check_member(id).await?;
            }
            input.member_id = details.driver_id;
        }
        input.reason_id = self.optional_item(CatalogKind::Reason, &details.reason, "el motivo").await?;
        input.payment_method_id =
            self.optional_item(CatalogKind::PaymentMethod, &details.payment_method, "el método de pago").await?;
        input.discount = money(details.discount)?;
        Ok(input)
    }

    async fn store(&mut self, id: Uuid, current: Option<&Entry>, input: &EntryInput) -> AppResult<()> {
        let target = if current.is_some() { Target::Existing(id) } else { Target::New(id) };
        entry::save(&mut self.tx, self.ctx.account.id, target, self.ctx.member.id, input).await?;
        Ok(())
    }

    async fn expense_saved(&mut self, x: Expense) -> AppResult<()> {
        let current = self.editing(x.id, x.vehicle_id, EntryKind::Expense).await?;
        let mut input = self.draft(current.as_ref(), x.vehicle_id, EntryKind::Expense, x.spent_on, &x.details).await?;
        if x.items.is_empty() || x.items.len() > 50 {
            return bad("agrega entre 1 y 50 conceptos");
        }
        input.items.clear();
        for item in &x.items {
            let name = required(&item.name, 120, "el tipo de gasto")?;
            let type_id = self.named_item(CatalogKind::ExpenseType, &name).await?;
            input.items.push((type_id, money(item.amount)?));
        }
        input.amount = net(input.items.iter().map(|(_, amount)| *amount).sum(), input.discount)?;
        input.installments = parts(x.installments.as_ref())?;
        input.odometer = x.odometer.map(distance).transpose()?;
        if let Some(value) = x.odometer {
            self.check_odometer(x.vehicle_id, x.spent_on, value, &[x.id]).await?;
        }
        input.place_id = self.optional_item(CatalogKind::Place, &x.place, "el lugar").await?;
        input.notes = optional(x.note.as_deref(), 2000, "la nota")?;
        self.store(x.id, current.as_ref(), &input).await?;
        if current.is_none() {
            let types: Vec<Uuid> = input.items.iter().map(|(id, _)| *id).collect();
            reminder::fulfil(&mut self.tx, x.vehicle_id, "expense", &types, input.odometer, x.spent_on).await?;
        }
        Ok(())
    }

    async fn refuel_saved(&mut self, x: Refuel) -> AppResult<()> {
        let current = self.editing(x.id, x.vehicle_id, EntryKind::Refuel).await?;
        let mut input = self.draft(current.as_ref(), x.vehicle_id, EntryKind::Refuel, x.filled_on, &x.details).await?;
        let tanks: Vec<i16> = x.lines.iter().map(|l| l.tank).collect();
        if !matches!(tanks[..], [1] | [2] | [1, 2]) {
            return bad("revisa los tanques del repostaje");
        }
        let had_second = input.lines.iter().any(|l| l.tank == 2);
        if tanks.contains(&2) && !had_second && self.ctx.vehicle(x.vehicle_id)?.second_fuel().is_none() {
            return bad("este vehículo tiene un solo tanque");
        }
        let before = std::mem::take(&mut input.lines);
        for l in &x.lines {
            let fuel = catalog::get(&mut self.tx, l.fuel_id).await?;
            if fuel.kind != CatalogKind::Fuel.as_str() {
                return Err(AppError::NotFound);
            }
            let quantity = money(l.quantity)?;
            if quantity.is_zero() {
                return bad("escribe cuánto combustible se puso");
            }
            let electric = fuel.fuel() == FuelKind::Electric;
            if l.duration_minutes.is_some_and(|m| !(0..=100_000).contains(&m)) {
                return bad("la duración de la carga no es válida");
            }
            // La unidad se conserva si es el mismo combustible.
            let same = before.iter().find(|b| b.tank == l.tank && b.fuel_id == l.fuel_id);
            input.lines.push(LineInput {
                fuel_id: fuel.id,
                tank: l.tank,
                unit_price: money(l.unit_price)?,
                total: money(l.total)?,
                quantity,
                quantity_unit: same.map_or_else(
                    || self.ctx.fmt.quantity_unit(fuel.fuel()).as_str().to_string(),
                    |b| b.quantity_unit.clone(),
                ),
                full_tank: l.full_tank,
                battery_start_pct: l.battery_start.filter(|_| electric).map(percent).transpose()?,
                battery_end_pct: l.battery_end.filter(|_| electric).map(percent).transpose()?,
                duration_minutes: l.duration_minutes.filter(|_| electric),
            });
        }
        input.amount = net(input.lines.iter().map(|l| l.total).sum(), input.discount)?;
        let odometer = distance(x.odometer)?;
        self.check_odometer(x.vehicle_id, x.filled_on, x.odometer, &[x.id]).await?;
        if entry::refuel_at_odometer(&mut self.tx, x.vehicle_id, odometer, Some(x.id)).await? {
            return bad("ya hay un repostaje con este mismo odómetro");
        }
        input.odometer = Some(odometer);
        input.missed_previous = x.missed_previous;
        input.place_id = self.optional_item(CatalogKind::GasStation, &x.station, "la estación").await?;
        input.notes = optional(x.note.as_deref(), 2000, "la nota")?;
        self.store(x.id, current.as_ref(), &input).await
    }

    async fn reading_added(&mut self, r: Reading) -> AppResult<()> {
        self.ctx.require(Module::Reading, Can::Create)?;
        self.vehicle(r.vehicle_id)?;
        self.not_future(r.read_on)?;
        self.check_odometer(r.vehicle_id, r.read_on, r.odometer, &[]).await?;
        self.insert_entry(NewEntry {
            id: r.id,
            vehicle_id: r.vehicle_id,
            kind: "reading",
            occurred_at: self.moment(r.read_on),
            odometer: Some(distance(r.odometer)?),
            member_id: self.ctx.own_scope(),
            ..Default::default()
        })
        .await
    }

    async fn reading_updated(&mut self, r: Reading) -> AppResult<()> {
        let Some(current) = self.editing(r.id, r.vehicle_id, EntryKind::Reading).await? else {
            return Err(AppError::NotFound);
        };
        // Sin cambiar el día se conserva la hora.
        let occurred_at = if self.ctx.fmt.local_date(&current.row.occurred_at) == r.read_on {
            current.row.occurred_at
        } else {
            self.not_future(r.read_on)?;
            self.moment(r.read_on)
        };
        self.check_odometer(r.vehicle_id, r.read_on, r.odometer, &[r.id]).await?;
        sqlx::query("UPDATE entries SET occurred_at = $2, odometer = $3, updated_at = now() WHERE id = $1")
            .bind(r.id)
            .bind(occurred_at)
            .bind(distance(r.odometer)?)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Suma lo recorrido a lo que marcaba el vehículo ese día.
    async fn trip_saved(&mut self, x: Trip) -> AppResult<()> {
        let current = self.editing(x.id, x.vehicle_id, EntryKind::Route).await?;
        if current.as_ref().is_some_and(|e| !e.is_plain_route()) {
            return bad("esta ruta tiene trayecto, carga o valor y ya no se puede corregir");
        }
        let driven = distance(x.distance)?;
        if driven.is_zero() {
            return bad("escribe cuánto se recorrió");
        }
        let fmt = &self.ctx.fmt;
        let same_day = current.as_ref().filter(|e| fmt.local_date(&e.row.occurred_at) == x.made_on);
        if same_day.is_none() {
            self.not_future(x.made_on)?;
        }
        let readings: Vec<(NaiveDate, f64)> = entry::readings(&mut self.tx, x.vehicle_id, Some(x.id))
            .await?
            .into_iter()
            .map(|r| (fmt.local_date(&r.at.and_utc()), r.odometer))
            .collect();
        let kept = same_day.and_then(|e| e.row.odometer.zip(e.row.end_odometer)).map(|(a, b)| (float(a), float(b)));
        let Some((start, limit)) = trip_room(&readings, x.made_on, kept) else {
            return bad("no hay ninguna lectura del odómetro hasta esa fecha para sumarle la ruta");
        };
        let start = distance(start)?;
        let end = start + driven;
        if let Some((on, max)) = limit {
            let max = distance(max)?;
            if end > max {
                let unit = self.ctx.vehicle(x.vehicle_id)?.unit().label();
                if max <= start {
                    return bad(format!(
                        "el {} el vehículo ya marcaba {} {unit}: ese registro ya incluye lo recorrido hasta entonces",
                        fmt.date(&on),
                        fmt.odo(&max),
                    ));
                }
                return bad(format!(
                    "la ruta empezó en {} {unit} y el {} el vehículo marcaba {} {unit}: como máximo recorrió {} {unit}",
                    fmt.odo(&start),
                    fmt.date(&on),
                    fmt.odo(&max),
                    fmt.odo(&(max - start)),
                ));
            }
        }
        let occurred_at = same_day.map_or_else(|| self.moment(x.made_on), |e| e.row.occurred_at);
        let mut input = EntryInput::new(x.vehicle_id, EntryKind::Route, occurred_at);
        input.member_id = current.as_ref().map_or_else(|| self.ctx.own_scope(), |e| e.row.member_id);
        input.reason_id = current.as_ref().and_then(|e| e.row.reason_id);
        input.odometer = Some(start);
        input.end_odometer = Some(distance(float(end))?);
        input.notes = optional(x.note.as_deref(), 2000, "la nota")?;
        self.store(x.id, current.as_ref(), &input).await
    }

    /// Al corregirlo se conservan las preguntas que tenía, aunque el formulario haya cambiado.
    async fn checklist_saved(&mut self, x: Checklist) -> AppResult<()> {
        let current = self.editing(x.id, x.vehicle_id, EntryKind::Checklist).await?;
        let details = CostDetails { time: x.time, driver_id: x.driver_id, ..Default::default() };
        let mut input = self.draft(current.as_ref(), x.vehicle_id, EntryKind::Checklist, x.done_on, &details).await?;
        let questions = match &current {
            Some(e) => {
                input.form_id = e.row.form_id;
                e.row.form_snapshot.as_ref().map(|s| s.0.clone()).unwrap_or_default()
            }
            None => {
                let forms = form::list(&mut self.tx, true).await?;
                let Some(form) = forms.into_iter().find(|f| Some(f.id) == x.form_id) else {
                    return bad("este formulario ya no está disponible");
                };
                input.form_id = Some(form.id);
                if !checklist::fits(&form.questions.0, &x.answers) {
                    return bad("el formulario cambió mientras lo llenabas. Ciérralo y ábrelo otra vez");
                }
                form.questions.0
            }
        };
        let answers = checklist::clean(&questions, &x.answers);
        if answers.values().flatten().any(|v| v.chars().count() > 2000) {
            return bad("una respuesta es demasiado larga");
        }
        if let Some(label) = checklist::missing_required(&questions, &answers).first() {
            return bad(format!("falta responder «{label}»"));
        }
        input.form_snapshot = Some(questions);
        input.answers = Some(answers);
        input.odometer = x.odometer.map(distance).transpose()?;
        if let Some(value) = x.odometer {
            self.check_odometer(x.vehicle_id, x.done_on, value, &[x.id]).await?;
        }
        input.notes = optional(x.note.as_deref(), 2000, "la nota")?;
        self.store(x.id, current.as_ref(), &input).await
    }

    /// Un elemento opcional de una lista, por su nombre; vacío es ninguno.
    async fn optional_item(&mut self, kind: CatalogKind, name: &str, what: &str) -> AppResult<Option<Uuid>> {
        match optional(Some(name), 120, what)? {
            Some(name) => Ok(Some(self.named_item(kind, &name).await?)),
            None => Ok(None),
        }
    }

    // --- Mantenimiento ------------------------------------------------------

    /// Los datos comunes de una visita ya revisados: odómetro y taller.
    async fn check_visit(&mut self, logs: &[MaintenanceLog], editing: &[Uuid]) -> AppResult<(Decimal, Option<Uuid>)> {
        let Some(first) = logs.first() else { return bad("agrega al menos un servicio") };
        if !logs.iter().all(|l| l.same_visit(first)) {
            return bad("los servicios no son de la misma visita");
        }
        self.vehicle(first.vehicle_id)?;
        self.not_future(first.performed_on)?;
        let odometer = distance(first.odometer)?;
        self.check_odometer(first.vehicle_id, first.performed_on, first.odometer, editing).await?;
        let place = self.optional_item(CatalogKind::Place, &first.workshop, "el taller").await?;
        Ok((odometer, place))
    }

    /// Guarda los servicios de un registro. La nota del primero va en el registro.
    async fn insert_logs(&mut self, entry_id: Uuid, logs: &[&MaintenanceLog]) -> AppResult<Vec<Uuid>> {
        let mut types = vec![];
        for (position, log) in logs.iter().enumerate() {
            let type_id = self.service_item(&log.service).await?;
            let notes = if position == 0 { None } else { optional(log.notes.as_deref(), 2000, "la nota")? };
            self.insert_item(log.id, entry_id, type_id, price(log)?, position, notes).await?;
            types.push(type_id);
        }
        Ok(types)
    }

    /// El panel manda el id del registro para poder subirle archivos.
    async fn visit_added(&mut self, logs: &[MaintenanceLog], details: Option<VisitDetails>) -> AppResult<()> {
        let Some(first) = logs.first() else { return Ok(()) };
        self.ctx.require(Module::Service, Can::Create)?;
        let (odometer, place_id) = self.check_visit(logs, &[]).await?;
        let logs: Vec<&MaintenanceLog> = logs.iter().collect();
        let id = first.entry_id.unwrap_or_else(Uuid::now_v7);
        let details = details.unwrap_or_default();
        let mut input =
            self.draft(None, first.vehicle_id, EntryKind::Service, first.performed_on, &details.cost).await?;
        input.installments = parts(details.installments.as_ref())?;
        input.odometer = Some(odometer);
        input.place_id = place_id;
        input.notes = optional(first.notes.as_deref(), 2000, "la nota")?;
        input.amount = net(total(&logs)?, input.discount)?;
        self.store(id, None, &input).await?;
        let types = self.insert_logs(id, &logs).await?;
        reminder::fulfil(&mut self.tx, first.vehicle_id, "service", &types, Some(odometer), first.performed_on).await?;
        self.reschedule(first.vehicle_id, &types).await
    }

    /// Corrige una visita. En el panel puede juntar varios registros: cada
    /// servicio sigue en el suyo y los nuevos van al primero.
    async fn visit_updated(
        &mut self,
        replaced: &[MaintenanceLog],
        logs: &[MaintenanceLog],
        details: Option<VisitDetails>,
    ) -> AppResult<()> {
        self.ctx.require(Module::Service, Can::Edit)?;
        let old: Vec<Uuid> = replaced.iter().map(|l| l.id).collect();
        let owner: HashMap<Uuid, Uuid> =
            sqlx::query_as::<_, (Uuid, Uuid)>("SELECT id, entry_id FROM entry_items WHERE id = ANY($1)")
                .bind(&old)
                .fetch_all(&mut *self.tx)
                .await?
                .into_iter()
                .collect();
        let mut ids: Vec<Uuid> = owner.values().copied().collect();
        ids.sort();
        ids.dedup();
        let (Some(&main), Some(first)) = (ids.first(), logs.first()) else { return Err(AppError::NotFound) };
        if details.is_some() && ids.len() > 1 {
            return bad("esta visita reúne varios registros: cada uno conserva sus detalles");
        }

        let mut types = vec![];
        let mut entries = vec![];
        for id in &ids {
            let e = entry::get(&mut self.tx, *id).await?;
            if e.row.vehicle_id != first.vehicle_id || e.row.kind != "service" || !visible(self.ctx, &e) {
                return Err(AppError::NotFound);
            }
            if e.items.len() != owner.values().filter(|o| *o == id).count() {
                return bad("esta visita cambió en otra ventana. Revisa los datos y corrígela otra vez");
            }
            types.extend(e.items.iter().map(|i| i.type_id));
            entries.push(e);
        }
        let (odometer, place_id) = self.check_visit(logs, &ids).await?;

        for e in entries {
            let id = e.row.id;
            let mine: Vec<&MaintenanceLog> =
                logs.iter().filter(|l| owner.get(&l.id).copied().unwrap_or(main) == id).collect();
            let Some(head) = mine.first() else {
                self.files.extend(attachment::storage_keys_for_entry(&mut self.tx, id).await?);
                entry::delete(&mut self.tx, id).await?;
                continue;
            };
            let kept = VisitDetails {
                installments: None,
                // Sin hora: se conserva si la fecha no cambió.
                cost: CostDetails { time: None, ..CostDetails::from_entry(&e, &self.ctx.fmt) },
            };
            let own = details.as_ref().unwrap_or(&kept);
            let mut input =
                self.draft(Some(&e), first.vehicle_id, EntryKind::Service, first.performed_on, &own.cost).await?;
            if let Some(d) = &details {
                input.installments = parts(d.installments.as_ref())?;
            }
            input.odometer = Some(odometer);
            input.place_id = place_id;
            input.notes = optional(head.notes.as_deref(), 2000, "la nota")?;
            input.amount = net(total(&mine)?, input.discount)?;
            input.items.clear();
            self.store(id, Some(&e), &input).await?;
            types.extend(self.insert_logs(id, &mine).await?);
        }
        self.reschedule(first.vehicle_id, &types).await
    }

    async fn visit_removed(&mut self, ids: &[Uuid]) -> AppResult<()> {
        for id in ids {
            let e = entry::get(&mut self.tx, *id).await?;
            self.entry_removed(*id, EntryKind::Service).await?;
            let types: Vec<Uuid> = e.items.iter().map(|i| i.type_id).collect();
            self.reschedule(e.row.vehicle_id, &types).await?;
        }
        Ok(())
    }

    /// Recalcula cuándo toca cada servicio: desde la última vez que se hizo o,
    /// si no hay ninguna, desde el punto de partida.
    async fn reschedule(&mut self, vehicle_id: Uuid, types: &[Uuid]) -> AppResult<()> {
        #[derive(sqlx::FromRow)]
        struct Row {
            id: Uuid,
            type_id: Uuid,
            repeat_distance: Option<Decimal>,
            repeat_every: Option<i32>,
            repeat_unit: Option<String>,
            baseline_odometer: Option<Decimal>,
            baseline_date: Option<NaiveDate>,
        }
        let plans = sqlx::query_as::<_, Row>(
            "SELECT id, type_id, repeat_distance, repeat_every, repeat_unit, baseline_odometer, baseline_date
             FROM reminders WHERE vehicle_id = $1 AND type_id = ANY($2) AND target_kind = 'service' AND repeat
               AND completed_at IS NULL",
        )
        .bind(vehicle_id)
        .bind(types)
        .fetch_all(&mut *self.tx)
        .await?;
        for p in plans {
            let (km, on) = match entry::last_of_type(&mut self.tx, vehicle_id, p.type_id).await? {
                Some((at, odo)) => (odo, Some(self.ctx.fmt.local_date(&at))),
                None => (p.baseline_odometer, p.baseline_date),
            };
            let Some(on) = on else { continue };
            let (due_odometer, due_date) = next_due(km, on, p.repeat_distance, p.repeat_every, p.repeat_unit.as_deref());
            sqlx::query(
                "UPDATE reminders SET due_odometer = COALESCE($2, due_odometer), due_date = COALESCE($3, due_date),
                    last_notified_at = NULL, updated_at = now()
                 WHERE id = $1 AND (due_odometer, due_date)
                       IS DISTINCT FROM (COALESCE($2, due_odometer), COALESCE($3, due_date))",
            )
            .bind(p.id)
            .bind(due_odometer)
            .bind(due_date)
            .execute(&mut *self.tx)
            .await?;
        }
        Ok(())
    }

    async fn plan_saved(&mut self, p: MaintenancePlan) -> AppResult<()> {
        self.vehicle(p.vehicle_id)?;
        valid_date(p.baseline_on)?;
        let every_km = p.every_km.map(distance).transpose()?.filter(|d| !d.is_zero());
        let every = match &p.every {
            Some(Every { count, unit }) => match RepeatUnit::parse(unit).filter(|_| (1..=10_000).contains(count)) {
                Some(unit) => Some((*count, unit.as_str())),
                None => return bad("el intervalo de tiempo no es válido"),
            },
            None => None,
        };
        let (count, unit) = every.unzip();
        let repeat = every_km.is_some() || every.is_some();
        let known = sqlx::query_scalar::<_, Uuid>("SELECT vehicle_id FROM reminders WHERE id = $1")
            .bind(p.id)
            .fetch_optional(&mut *self.tx)
            .await?;
        if known.is_some_and(|v| v != p.vehicle_id) {
            return Err(AppError::NotFound);
        }
        self.ctx.require(Module::Reminder, if known.is_some() { Can::Edit } else { Can::Create })?;
        let type_id = match p.target {
            PlanTarget::Service => self.service_item(&p.service).await?,
            PlanTarget::Expense => {
                let name = required(p.service.name.as_deref().unwrap_or_default(), 120, "el tipo de gasto")?;
                self.named_item(CatalogKind::ExpenseType, &name).await?
            }
        };
        let baseline = distance(p.baseline_km)?;
        let (due_odometer, due_date) = if repeat && p.target == PlanTarget::Service {
            next_due(Some(baseline), p.baseline_on, every_km, count, unit)
        } else {
            if let Some(date) = p.due_on {
                valid_date(date)?;
            }
            (p.due_km.map(distance).transpose()?, p.due_on)
        };
        if due_odometer.is_none() && due_date.is_none() {
            return bad("escribe cuándo toca");
        }
        let notes = optional(p.note.as_deref(), 2000, "la nota")?;
        sqlx::query(
            "INSERT INTO reminders (id, account_id, vehicle_id, type_id, due_odometer, due_date,
                repeat_distance, repeat_every, repeat_unit, baseline_odometer, baseline_date, created_by,
                target_kind, repeat, notes)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
             ON CONFLICT (id) DO UPDATE SET type_id = $4, due_odometer = $5, due_date = $6, repeat_distance = $7,
                repeat_every = $8, repeat_unit = $9, baseline_odometer = $10, baseline_date = $11,
                target_kind = $13, repeat = $14, notes = $15, completed_at = NULL, last_notified_at = NULL,
                updated_at = now()",
        )
        .bind(p.id)
        .bind(self.ctx.account.id)
        .bind(p.vehicle_id)
        .bind(type_id)
        .bind(due_odometer)
        .bind(due_date)
        .bind(every_km)
        .bind(count)
        .bind(unit)
        .bind(baseline)
        .bind(p.baseline_on)
        .bind(self.ctx.member.id)
        .bind(p.target.as_str())
        .bind(repeat)
        .bind(notes)
        .execute(&mut *self.tx)
        .await?;
        self.reschedule(p.vehicle_id, &[type_id]).await
    }

    async fn plan_removed(&mut self, id: Uuid) -> AppResult<()> {
        self.ctx.require(Module::Reminder, Can::Delete)?;
        let plan = reminder::get(&mut self.tx, id).await?;
        self.vehicle(plan.vehicle_id)?;
        reminder::delete(&mut self.tx, id).await?;
        Ok(())
    }

    // --- Documentos ---------------------------------------------------------

    async fn document_added(&mut self, d: Document) -> AppResult<()> {
        self.ctx.require(Module::Expense, Can::Create)?;
        self.vehicle(d.vehicle_id)?;
        check_document_dates(d.issued_on, d.expires_on)?;
        let cost = money(d.cost)?;
        let type_id = self.keyed_item(CatalogKind::ExpenseType, d.document_type.item()).await?;
        let entry_id =
            if cost.is_zero() { None } else { Some(self.document_expense(&d, type_id, cost).await?) };
        sqlx::query(
            "INSERT INTO vehicle_documents (id, account_id, vehicle_id, type, number, issuer, issued_on, expires_on,
                entry_id, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
        )
        .bind(d.id)
        .bind(self.ctx.account.id)
        .bind(d.vehicle_id)
        .bind(d.document_type)
        .bind(optional(Some(&d.number), 120, "el número")?.unwrap_or_default())
        .bind(optional(Some(&d.issuer), 120, "la entidad")?.unwrap_or_default())
        .bind(d.issued_on)
        .bind(d.expires_on)
        .bind(entry_id)
        .bind(self.ctx.member.id)
        .execute(&mut *self.tx)
        .await?;
        reminder::fulfil(&mut self.tx, d.vehicle_id, "expense", &[type_id], None, d.issued_on).await?;
        Ok(())
    }

    /// El gasto con lo que costó un documento.
    async fn document_expense(&mut self, d: &Document, type_id: Uuid, cost: Decimal) -> AppResult<Uuid> {
        let id = Uuid::now_v7();
        self.insert_entry(NewEntry {
            id,
            vehicle_id: d.vehicle_id,
            kind: "expense",
            occurred_at: self.moment(d.issued_on),
            amount: cost,
            member_id: self.ctx.own_scope(),
            ..Default::default()
        })
        .await?;
        self.insert_item(Uuid::now_v7(), id, type_id, cost, 0, None).await?;
        Ok(id)
    }

    async fn document_updated(&mut self, id: Uuid, x: DocumentChanges) -> AppResult<()> {
        self.ctx.require(Module::Expense, Can::Edit)?;
        let (old, mut entry_id) = fleet::document(&mut self.tx, id).await?;
        self.vehicle(old.vehicle_id)?;
        let d = Document {
            document_type: x.document_type.unwrap_or(old.document_type),
            number: x.number.unwrap_or_else(|| old.number.clone()),
            issuer: x.issuer.unwrap_or_else(|| old.issuer.clone()),
            issued_on: x.issued_on.unwrap_or(old.issued_on),
            expires_on: x.expires_on.unwrap_or(old.expires_on),
            ..old.clone()
        };
        check_document_dates(d.issued_on, d.expires_on)?;
        let cost = x.cost.map(money).transpose()?;
        let type_id = self.keyed_item(CatalogKind::ExpenseType, d.document_type.item()).await?;
        match (entry_id, cost) {
            (Some(expense), Some(cost)) if cost.is_zero() => {
                self.entry_removed(expense, EntryKind::Expense).await?;
                entry_id = None;
            }
            (Some(expense), cost) => self.document_expense_updated(expense, &old, &d, type_id, cost).await?,
            (None, Some(cost)) if !cost.is_zero() => {
                self.ctx.require(Module::Expense, Can::Create)?;
                entry_id = Some(self.document_expense(&d, type_id, cost).await?);
            }
            (None, _) => {}
        }
        sqlx::query(
            "UPDATE vehicle_documents SET type = $2, number = $3, issuer = $4, issued_on = $5, expires_on = $6,
                entry_id = $7
             WHERE id = $1",
        )
        .bind(id)
        .bind(d.document_type)
        .bind(optional(Some(&d.number), 120, "el número")?.unwrap_or_default())
        .bind(optional(Some(&d.issuer), 120, "la entidad")?.unwrap_or_default())
        .bind(d.issued_on)
        .bind(d.expires_on)
        .bind(entry_id)
        .execute(&mut *self.tx)
        .await?;
        Ok(())
    }

    /// Lleva al gasto lo que cambió en su documento: el valor, el tipo y la fecha.
    async fn document_expense_updated(
        &mut self,
        id: Uuid,
        old: &Document,
        new: &Document,
        type_id: Uuid,
        cost: Option<Decimal>,
    ) -> AppResult<()> {
        let e = entry::get(&mut self.tx, id).await?;
        let cost = cost.filter(|c| *c != e.row.amount);
        let retyped = new.document_type != old.document_type;
        let moved = new.issued_on != old.issued_on;
        if cost.is_none() && !retyped && !moved {
            return Ok(());
        }
        if !visible(self.ctx, &e) {
            return Err(AppError::Forbidden);
        }
        let mut input = EntryInput::from_cost(&e);
        if cost.is_some() || retyped {
            let [(item_type, amount)] = input.items.as_mut_slice() else {
                return bad("el gasto de este documento tiene varios conceptos: corrígelo desde los gastos");
            };
            *item_type = type_id;
            if let Some(cost) = cost {
                *amount = cost;
                input.amount = cost;
                input.discount = Decimal::ZERO;
            }
        }
        // Si se pagó otro día, esa fecha se conserva.
        if moved && self.ctx.fmt.local_date(&e.row.occurred_at) == old.issued_on {
            input.occurred_at = self.moment(new.issued_on);
        }
        self.store(id, Some(&e), &input).await
    }

    async fn document_removed(&mut self, id: Uuid, keep_expense: bool) -> AppResult<()> {
        self.ctx.require(Module::Expense, Can::Delete)?;
        let (d, entry_id) = fleet::document(&mut self.tx, id).await?;
        self.vehicle(d.vehicle_id)?;
        if let Some(expense) = entry_id.filter(|_| !keep_expense) {
            self.entry_removed(expense, EntryKind::Expense).await?;
        }
        sqlx::query("DELETE FROM vehicle_documents WHERE id = $1").bind(id).execute(&mut *self.tx).await?;
        Ok(())
    }

    // --- Vehículos y conductores --------------------------------------------

    async fn vehicle_added(&mut self, v: Vehicle, plans: Vec<MaintenancePlan>) -> AppResult<()> {
        self.ctx.require(Module::Vehicles, Can::Create)?;
        vehicle::insert(&mut self.tx, self.ctx.account.id, v.id, &vehicle_input(&v)?).await?;
        if self.ctx.profile.vehicle_scope() == VehicleScope::Assigned {
            vehicle::assign(&mut self.tx, self.ctx.account.id, self.ctx.member.id, v.id).await?;
        }
        self.vehicles.insert(v.id);
        self.insert_entry(NewEntry {
            id: Uuid::now_v7(),
            vehicle_id: v.id,
            kind: "reading",
            occurred_at: Utc::now(),
            odometer: Some(distance(v.odometer)?),
            member_id: self.ctx.own_scope(),
            ..Default::default()
        })
        .await?;
        for plan in plans {
            self.plan_saved(plan).await?;
        }
        Ok(())
    }

    async fn vehicle_updated(&mut self, v: Vehicle) -> AppResult<()> {
        self.ctx.require(Module::Vehicles, Can::Edit)?;
        let current = self.ctx.vehicle(v.id)?.unit();
        let input = vehicle_input(&v)?;
        if input.distance_unit != current && !vehicle::with_records(&mut self.tx, &[v.id]).await?.is_empty() {
            return bad("el vehículo ya tiene registros en su unidad: no se puede cambiar");
        }
        vehicle::update(&mut self.tx, v.id, &input).await?;
        Ok(())
    }

    /// Inactivo sale del panel, pero conserva todo lo registrado.
    async fn vehicle_activated(&mut self, id: Uuid, active: bool) -> AppResult<()> {
        self.ctx.require(Module::Vehicles, Can::Edit)?;
        self.ctx.vehicle(id)?;
        if active {
            self.vehicles.insert(id);
        } else {
            let rented: bool =
                sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM contracts WHERE vehicle_id = $1 AND closed_on IS NULL)")
                    .bind(id)
                    .fetch_one(&mut *self.tx)
                    .await?;
            if rented {
                return bad("el vehículo tiene un contrato abierto. Ciérralo antes de desactivarlo");
            }
            self.vehicles.remove(&id);
        }
        vehicle::set_active(&mut self.tx, id, active).await?;
        Ok(())
    }

    /// Borra también todos sus registros, contratos, documentos y archivos.
    async fn vehicle_removed(&mut self, id: Uuid) -> AppResult<()> {
        self.ctx.require(Module::Vehicles, Can::Delete)?;
        self.ctx.vehicle(id)?;
        self.files.extend(attachment::storage_keys_for_vehicle(&mut self.tx, id).await?);
        vehicle::delete(&mut self.tx, id).await?;
        self.vehicles.remove(&id);
        Ok(())
    }

    async fn driver_saved(&mut self, d: Driver) -> AppResult<()> {
        let account_id = self.ctx.account.id;
        let known = match member::get(&mut self.tx, account_id, d.id).await {
            Ok(m) => Some(m),
            Err(sqlx::Error::RowNotFound) => None,
            Err(e) => return Err(e.into()),
        };
        let sql = if let Some(m) = &known {
            self.ctx.require(Module::Members, Can::Edit)?;
            require_manageable(&mut self.tx, self.ctx, m).await?;
            "UPDATE members SET name = $3, document_id = $4, phone = $5, license_category = $6,
                license_expires_on = $7, updated_at = now()
             WHERE id = $1 AND account_id = $2"
        } else {
            self.ctx.require(Module::Members, Can::Create)?;
            let profile = member::profile_by_key(&mut self.tx, "driver").await?;
            if !self.ctx.can_grant(&profile) {
                return Err(AppError::Forbidden);
            }
            "INSERT INTO members (id, account_id, name, document_id, phone, license_category, license_expires_on,
                profile_id)
             SELECT $1, $2, $3, $4, $5, $6, $7, p.id FROM profiles p WHERE p.system_key = 'driver'"
        };
        sqlx::query(sql)
            .bind(d.id)
            .bind(account_id)
            .bind(required(&d.name, 120, "el nombre")?)
            .bind(optional(Some(&d.document_id), 40, "el documento")?)
            .bind(optional(Some(&d.phone), 40, "el teléfono")?)
            .bind(optional(Some(&d.license_category), 40, "la categoría")?)
            .bind(d.license_expires_on)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    // --- Contratos ----------------------------------------------------------

    async fn contract_started(&mut self, k: Contract, deposit: Option<Payment>) -> AppResult<()> {
        self.manages_contracts(Can::Create)?;
        self.vehicle(k.vehicle_id)?;
        self.check_member(k.driver_id).await?;
        let (charges, deposit_target) = check_contract(&k)?;
        let (open, last) = sqlx::query_as::<_, (bool, Option<NaiveDate>)>(
            "SELECT COALESCE(bool_or(closed_on IS NULL), false), max(closed_on) FROM contracts WHERE vehicle_id = $1",
        )
        .bind(k.vehicle_id)
        .fetch_one(&mut *self.tx)
        .await?;
        if open {
            return bad("este vehículo ya tiene un contrato abierto");
        }
        if let Some(last) = last.filter(|last| k.starts_on <= *last) {
            return bad(format!("el contrato anterior cobró hasta el {}", self.ctx.fmt.date(&last)));
        }
        sqlx::query(
            "INSERT INTO contracts (id, account_id, vehicle_id, driver_id, kind, frequency, starts_on, ends_on,
                total_installments, rates, exceptions, charges, deposit_target, created_by)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        )
        .bind(k.id)
        .bind(self.ctx.account.id)
        .bind(k.vehicle_id)
        .bind(k.driver_id)
        .bind(k.kind)
        .bind(k.frequency)
        .bind(k.starts_on)
        .bind(k.ends_on)
        .bind(k.total_installments)
        .bind(&k.rates)
        .bind(&k.exceptions)
        .bind(sqlx::types::Json(charges))
        .bind(deposit_target)
        .bind(self.ctx.member.id)
        .execute(&mut *self.tx)
        .await?;
        match deposit {
            Some(payment) => self.payment_added(payment).await,
            None => Ok(()),
        }
    }

    async fn contract_closed(&mut self, id: Uuid, on: NaiveDate) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        self.not_future(on)?;
        let k = fleet::contract(&mut self.tx, id).await?;
        self.vehicle(k.vehicle_id)?;
        if k.closed_on.is_some() {
            return bad("este contrato ya estaba cerrado");
        }
        // El día anterior al inicio lo deja sin ninguna cuota.
        if k.starts_on.pred_opt().is_some_and(|earliest| on < earliest) {
            return bad(format!("el contrato empezó el {}", self.ctx.fmt.date(&k.starts_on)));
        }
        sqlx::query("UPDATE contracts SET closed_on = $2, updated_at = now() WHERE id = $1")
            .bind(id)
            .bind(on)
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    /// Cambian las tarifas, excepciones, cobros adicionales y depósito acordado (en contratos abiertos o cerrados).
    async fn contracts_updated(&mut self, contracts: Vec<Contract>) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        for k in contracts {
            check_rates(&k.rates, &k.exceptions)?;
            let charges = check_charges(&k.charges)?;
            let deposit_target = check_deposit_target(k.deposit_target)?;
            let current = fleet::contract(&mut self.tx, k.id).await?;
            self.vehicle(current.vehicle_id)?;
            sqlx::query(
                "UPDATE contracts SET rates = $2, exceptions = $3, charges = $4, deposit_target = $5, updated_at = now()
                 WHERE id = $1",
            )
            .bind(k.id)
            .bind(&k.rates)
            .bind(&k.exceptions)
            .bind(sqlx::types::Json(charges))
            .bind(deposit_target)
            .execute(&mut *self.tx)
            .await?;
        }
        Ok(())
    }

    async fn contract_corrected(&mut self, k: Contract) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        let current = fleet::contract(&mut self.tx, k.id).await?;
        self.vehicle(current.vehicle_id)?;
        if k.vehicle_id != current.vehicle_id {
            return bad("un contrato no puede cambiar de vehículo");
        }
        let (charges, deposit_target) = check_contract(&k)?;
        if k.driver_id != current.driver_id {
            self.check_member(k.driver_id).await?;
        }
        if let Some(on) = k.closed_on {
            if current.closed_on != k.closed_on {
                self.not_future(on)?;
            }
            // El día anterior al inicio lo deja sin ninguna cuota.
            if k.starts_on.pred_opt().is_some_and(|earliest| on < earliest) {
                return bad(format!("el contrato empieza el {}", self.ctx.fmt.date(&k.starts_on)));
            }
        }
        if (k.starts_on, k.closed_on) != (current.starts_on, current.closed_on) {
            let overlaps: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM contracts WHERE vehicle_id = $1 AND id <> $2
                   AND starts_on <= COALESCE($4, 'infinity'::date) AND COALESCE(closed_on, 'infinity'::date) >= $3)",
            )
            .bind(k.vehicle_id)
            .bind(k.id)
            .bind(k.starts_on)
            .bind(k.closed_on)
            .fetch_one(&mut *self.tx)
            .await?;
            if overlaps {
                return bad("en esas fechas el vehículo ya tiene otro contrato");
            }
        }
        sqlx::query(
            "UPDATE contracts SET driver_id = $2, kind = $3, frequency = $4, starts_on = $5, ends_on = $6,
                closed_on = $7, total_installments = $8, rates = $9, exceptions = $10, charges = $11,
                deposit_target = $12, updated_at = now()
             WHERE id = $1",
        )
        .bind(k.id)
        .bind(k.driver_id)
        .bind(k.kind)
        .bind(k.frequency)
        .bind(k.starts_on)
        .bind(k.ends_on)
        .bind(k.closed_on)
        .bind(k.total_installments)
        .bind(&k.rates)
        .bind(&k.exceptions)
        .bind(sqlx::types::Json(charges))
        .bind(deposit_target)
        .execute(&mut *self.tx)
        .await?;
        if k.driver_id != current.driver_id {
            // El pago de un contrato es de su conductor.
            sqlx::query("UPDATE entries SET member_id = $2, updated_at = now() WHERE contract_id = $1")
                .bind(k.id)
                .bind(k.driver_id)
                .execute(&mut *self.tx)
                .await?;
        }
        Ok(())
    }

    /// Con pagos no se borra: quedarían como ingresos sueltos y se perdería la cuenta.
    async fn contract_removed(&mut self, id: Uuid) -> AppResult<()> {
        self.manages_contracts(Can::Delete)?;
        let k = fleet::contract(&mut self.tx, id).await?;
        self.vehicle(k.vehicle_id)?;
        let payments: i64 = sqlx::query_scalar("SELECT count(*) FROM entries WHERE contract_id = $1")
            .bind(id)
            .fetch_one(&mut *self.tx)
            .await?;
        if payments > 0 {
            return bad(format!(
                "el contrato tiene pagos registrados ({payments}): bórralos o pásalos a otro contrato primero"
            ));
        }
        sqlx::query("DELETE FROM contracts WHERE id = $1").bind(id).execute(&mut *self.tx).await?;
        Ok(())
    }

    async fn charge_saved(&mut self, contract_id: Uuid, charge: ExtraCharge) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        let current = fleet::contract(&mut self.tx, contract_id).await?;
        self.vehicle(current.vehicle_id)?;
        let mut list = current.charges.0;
        let id = charge.id.trim().to_string();
        if let Some(existing) = list.iter_mut().find(|c| c.id == id) {
            *existing = charge;
        } else {
            list.push(charge);
        }
        let checked = check_charges(&list)?;
        sqlx::query("UPDATE contracts SET charges = $2, updated_at = now() WHERE id = $1")
            .bind(contract_id)
            .bind(sqlx::types::Json(checked))
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }

    async fn charge_removed(&mut self, contract_id: Uuid, charge_id: String) -> AppResult<()> {
        self.manages_contracts(Can::Edit)?;
        let current = fleet::contract(&mut self.tx, contract_id).await?;
        self.vehicle(current.vehicle_id)?;
        let mut list = current.charges.0;
        let before = list.len();
        list.retain(|c| c.id != charge_id);
        if list.len() == before {
            return Err(AppError::NotFound);
        }
        sqlx::query("UPDATE contracts SET charges = $2, updated_at = now() WHERE id = $1")
            .bind(contract_id)
            .bind(sqlx::types::Json(list))
            .execute(&mut *self.tx)
            .await?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// Valores
// ---------------------------------------------------------------------------

/// La ficha que llega del panel, ya revisada.
fn vehicle_input(v: &Vehicle) -> AppResult<VehicleInput> {
    if !VEHICLE_TYPES.iter().any(|(code, _)| *code == v.vehicle_type) {
        return bad("elige el tipo de vehículo");
    }
    if v.year.is_some_and(|y| !(1900..=2100).contains(&y)) {
        return bad("el año no es válido");
    }
    let Some(distance_unit) = DistanceUnit::parse(&v.distance_unit) else {
        return bad("elige en qué se mide el vehículo");
    };
    let mut fuels = Vec::new();
    for kind in &v.fuel_kinds {
        match FuelKind::parse(kind) {
            Some(fuel) if !fuels.contains(&fuel) => fuels.push(fuel),
            _ => return bad("los dos tanques deben ser de combustibles distintos"),
        }
    }
    let (fuel_kind, second_fuel_kind) = match fuels.as_slice() {
        [only] => (*only, None),
        [first, second] => (*first, Some(*second)),
        _ => return bad("elige el combustible del vehículo"),
    };
    let d = v.details.clone().unwrap_or_else(|| VehicleDetails {
        plate: v.plate.clone(),
        ownership: "own".into(),
        ..Default::default()
    });
    let plate = optional(Some(&d.plate), 40, "la placa")?.map(|p| p.to_uppercase());
    let name = optional(Some(&d.name), 80, "el apodo")?;
    if plate.is_none() && name.is_none() {
        return bad("escribe la placa o un apodo");
    }
    if !OWNERSHIP.iter().any(|(code, _)| *code == d.ownership) {
        return bad("elige de quién es el vehículo");
    }
    if d.speed_limit.is_some_and(|s| !(0..=1000).contains(&s)) {
        return bad("el límite de velocidad no es válido");
    }
    if d.custom_fields.len() > 50 {
        return bad("son demasiados datos propios");
    }
    let mut custom_fields = Vec::new();
    for f in &d.custom_fields {
        custom_fields.push(CustomField {
            label: required(&f.label, 120, "el nombre de cada dato propio")?,
            value: optional(Some(&f.value), 500, "un dato propio")?.unwrap_or_default(),
        });
    }
    let second_tank = d.second_tank_capacity.filter(|_| second_fuel_kind.is_some());
    Ok(VehicleInput {
        vehicle_type: v.vehicle_type.clone(),
        brand: required(&v.brand, 120, "la marca")?,
        model: required(&v.model, 120, "el modelo")?,
        year: v.year,
        name,
        plate,
        chassis: optional(Some(&d.chassis), 120, "el chasis")?,
        vin: optional(Some(&d.vin), 40, "el VIN")?.map(|s| s.to_uppercase()),
        distance_unit,
        fuel_kind,
        tank_capacity: d.tank_capacity.map(capacity).transpose()?,
        second_fuel_kind,
        second_tank_capacity: second_tank.map(capacity).transpose()?,
        owner_name: optional(Some(&d.owner_name), 120, "el propietario")?,
        ownership: d.ownership,
        purchase_price: d.purchase_price.map(money).transpose()?,
        sale_price: d.sale_price.map(money).transpose()?,
        speed_limit: d.speed_limit,
        custom_fields,
        notes: optional(Some(&d.notes), 2000, "la nota")?,
        color: v.color.as_deref().map(hex_color).transpose()?.flatten(),
    })
}

/// `#rrggbb` en minúsculas; vacío es sin color.
fn hex_color(value: &str) -> AppResult<Option<String>> {
    let value = value.trim().to_lowercase();
    if value.is_empty() {
        return Ok(None);
    }
    match value.strip_prefix('#') {
        Some(hex) if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) => Ok(Some(value)),
        _ => bad("el color debe tener la forma #rrggbb"),
    }
}

fn float(value: Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

/// Desde dónde se cuenta una ruta de ese día y, si hay lecturas posteriores, hasta dónde
/// puede llegar. Al corregirla sin cambiar el día, `kept` es su inicio y su final: el
/// inicio se conserva y lo que siguió ese mismo día también la limita.
fn trip_room(readings: &[(NaiveDate, f64)], on: NaiveDate, kept: Option<(f64, f64)>) -> Option<(f64, Option<(NaiveDate, f64)>)> {
    let start = match kept {
        Some((start, _)) => start,
        None => readings.iter().filter(|(day, _)| *day <= on).map(|(_, odo)| *odo).max_by(f64::total_cmp)?,
    };
    let limit = readings
        .iter()
        .filter(|(day, odo)| *day > on || (*day == on && kept.is_some_and(|(_, end)| *odo >= end)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .copied();
    Some((start, limit))
}

fn capacity(value: f64) -> AppResult<Decimal> {
    match Decimal::from_f64(value) {
        Some(d) if (0.0..1e8).contains(&value) => Ok(d.round_dp(3)),
        _ => bad("la capacidad del tanque no es válida"),
    }
}

fn money(value: f64) -> AppResult<Decimal> {
    match Decimal::from_f64(value) {
        Some(d) if (0.0..1e13).contains(&value) => Ok(d.round_dp(4)),
        _ => bad("hay un valor que no es válido"),
    }
}

fn distance(value: f64) -> AppResult<Decimal> {
    match Decimal::from_f64(value) {
        Some(d) if (0.0..1e10).contains(&value) => Ok(d.round_dp(1)),
        _ => bad("el odómetro no es válido"),
    }
}

fn percent(value: f64) -> AppResult<Decimal> {
    match Decimal::from_f64(value) {
        Some(d) if (0.0..=100.0).contains(&value) => Ok(d.round_dp(2)),
        _ => bad("la batería debe estar entre 0 y 100"),
    }
}

/// Lo que se pagó, ya con el descuento.
fn net(gross: Decimal, discount: Decimal) -> AppResult<Decimal> {
    if discount > gross {
        return bad("el descuento es mayor que el total");
    }
    Ok(gross - discount)
}

fn total(logs: &[&MaintenanceLog]) -> AppResult<Decimal> {
    logs.iter().map(|l| price(l)).sum()
}

/// Lo que valía un servicio antes del descuento.
fn price(log: &MaintenanceLog) -> AppResult<Decimal> {
    money(log.price.unwrap_or(log.cost))
}

fn parts(x: Option<&Installments>) -> AppResult<Option<(i32, NaiveDate, Period)>> {
    let Some(x) = x else { return Ok(None) };
    let Some(period) = Period::parse(&x.period).filter(|_| (2..=99).contains(&x.count)) else {
        return bad("escribe entre 2 y 99 cuotas");
    };
    valid_date(x.first_on)?;
    Ok(Some((x.count, x.first_on, period)))
}

pub fn valid_date(date: NaiveDate) -> AppResult<()> {
    if !(1900..=2200).contains(&date.year()) {
        return bad("la fecha no es válida");
    }
    Ok(())
}

pub fn optional(value: Option<&str>, max: usize, what: &str) -> AppResult<Option<String>> {
    let value = value.and_then(opt);
    if value.as_ref().is_some_and(|v| v.chars().count() > max) {
        return bad(format!("{what} no puede pasar de {max} caracteres"));
    }
    Ok(value)
}

pub fn required(value: &str, max: usize, what: &str) -> AppResult<String> {
    optional(Some(value), max, what)?.ok_or_else(|| AppError::BadRequest(format!("escribe {what}")))
}

fn next_due(
    km: Option<Decimal>,
    on: NaiveDate,
    every_km: Option<Decimal>,
    every: Option<i32>,
    unit: Option<&str>,
) -> (Option<Decimal>, Option<NaiveDate>) {
    let (odometer, date) = reminders::next_due(
        km.and_then(|d| d.to_f64()),
        on,
        every_km.and_then(|d| d.to_f64()),
        every,
        unit.and_then(RepeatUnit::parse),
    );
    (odometer.and_then(Decimal::from_f64).map(|d| d.round_dp(1)), date)
}

fn check_document_dates(issued_on: NaiveDate, expires_on: NaiveDate) -> AppResult<()> {
    valid_date(issued_on)?;
    valid_date(expires_on)?;
    if expires_on < issued_on {
        return bad("el documento no puede vencer antes de expedirse");
    }
    Ok(())
}

/// Los términos de un contrato. Devuelve los cobros adicionales y el depósito ya revisados.
fn check_contract(k: &Contract) -> AppResult<(Vec<ExtraCharge>, Option<Decimal>)> {
    valid_date(k.starts_on)?;
    if let Some(on) = k.ends_on {
        valid_date(on)?;
    }
    check_rates(&k.rates, &k.exceptions)?;
    let charges = check_charges(&k.charges)?;
    let deposit_target = check_deposit_target(k.deposit_target)?;
    if k.kind == ContractKind::DailyRental && k.frequency != Frequency::Daily {
        return bad("el alquiler diario se cobra por día");
    }
    if k.kind == ContractKind::RentToOwn && !k.total_installments.is_some_and(|n| n > 0) {
        return bad("escribe cuántas cuotas son");
    }
    Ok((charges, deposit_target))
}

fn check_rates(rates: &[Rate], exceptions: &[RateException]) -> AppResult<()> {
    if rates.is_empty() {
        return bad("el contrato necesita una tarifa");
    }
    if !rates.is_sorted_by(|a, b| a.from < b.from) {
        return bad("las tarifas no están en orden");
    }
    for rate in rates {
        valid_date(rate.from)?;
        money(rate.amount)?;
        for (day, amount) in &rate.by_weekday {
            if !matches!(day.as_str(), "0" | "1" | "2" | "3" | "4" | "5" | "6") {
                return bad("el día de la semana no es válido");
            }
            money(*amount)?;
        }
    }
    for e in exceptions {
        valid_date(e.from)?;
        valid_date(e.to)?;
        money(e.amount)?;
        optional(e.reason.as_deref(), 200, "el motivo")?;
        if e.to < e.from {
            return bad("las fechas de la excepción están al revés");
        }
    }
    Ok(())
}

fn check_charges(charges: &[ExtraCharge]) -> AppResult<Vec<ExtraCharge>> {
    if charges.len() > 500 {
        return bad("son demasiados cobros adicionales en un contrato");
    }
    let mut seen = HashSet::with_capacity(charges.len());
    let mut out = Vec::with_capacity(charges.len());
    for c in charges {
        let id = required(&c.id, 120, "el identificador del cobro")?;
        if !seen.insert(id.clone()) {
            return bad("hay dos cobros adicionales con el mismo identificador");
        }
        valid_date(c.date)?;
        let amount = money(c.amount)?;
        if amount.is_zero() {
            return bad("escribe el valor del cobro");
        }
        let reason = required(&c.reason, 200, "el motivo del cobro")?;
        out.push(ExtraCharge { id, date: c.date, amount: float(amount), reason });
    }
    Ok(out)
}

fn check_deposit_target(target: Option<f64>) -> AppResult<Option<Decimal>> {
    match target {
        None => Ok(None),
        Some(value) => {
            let d = money(value)?;
            if d.is_zero() {
                return bad("escribe el valor del depósito acordado");
            }
            Ok(Some(d))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_actions_the_panel_sends() {
        let json = r#"[
          {"type":"payment/added","payment":{"id":"018f0000-0000-7000-8000-000000000001",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","contractId":null,"driverId":null,"amount":25000,
            "paidOn":"2026-12-15","method":"cash","reference":null}},
          {"type":"payment/removed","paymentId":"018f0000-0000-7000-8000-000000000001","previousOdometer":10},
          {"type":"income/saved","income":{"id":"018f0000-0000-7000-8000-000000000001",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","contractId":null,"driverId":null,"amount":90000,
            "paidOn":"2026-12-15","method":null,"reference":null,"incomeType":"Publicidad","paymentMethod":"Nequi",
            "time":null,"installments":null}},
          {"type":"maintenance/added","log":{"id":"018f0000-0000-7000-8000-000000000009",
            "entryId":"018f0000-0000-7000-8000-00000000000a","vehicleId":"018f0000-0000-7000-8000-000000000002",
            "service":"brakes","performedOn":"2026-12-16","odometer":1200,"cost":90000,"price":100000,"workshop":"",
            "notes":null},"details":{"time":null,"driverId":null,"reason":"","paymentMethod":"","discount":10000,
            "installments":null}},
          {"type":"service/added","service":{"service":"other","name":"Bujías"}},
          {"type":"expense/saved","expense":{"id":"018f0000-0000-7000-8000-000000000004",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","spentOn":"2026-12-16",
            "items":[{"name":"Peaje","amount":12000}],"odometer":null,"place":"","note":null,"time":null,
            "driverId":null,"reason":"","paymentMethod":"Efectivo","discount":0,"forDocument":false,
            "installments":{"count":3,"firstOn":"2026-12-16","period":"monthly"}}},
          {"type":"refuel/saved","refuel":{"id":"018f0000-0000-7000-8000-000000000005",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","filledOn":"2026-12-16","odometer":1100,
            "lines":[{"tank":1,"fuelId":"018f0000-0000-7000-8000-000000000006","unitPrice":16000,"total":50000,
              "quantity":3.125,"unit":"gal","fullTank":true,"batteryStart":null,"batteryEnd":null,"durationMinutes":null}],
            "time":"08:30","driverId":null,"reason":"","paymentMethod":"","discount":500,"station":"",
            "missedPrevious":false,"note":null,"consumption":null}},
          {"type":"plan/saved","plan":{"id":"018f0000-0000-7000-8000-000000000008",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","target":"expense","service":"other","name":"Impuestos",
            "everyKm":null,"every":{"count":1,"unit":"year"},"dueKm":null,"dueOn":"2027-03-01","baselineKm":0,
            "baselineOn":"2026-12-16","note":null}},
          {"type":"vehicle/activated","vehicleId":"018f0000-0000-7000-8000-000000000002","active":false},
          {"type":"reading/removed","readingId":"018f0000-0000-7000-8000-000000000007"},
          {"type":"trip/saved","trip":{"id":"018f0000-0000-7000-8000-00000000000d",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","madeOn":"2026-12-16","distance":45.5,"odometer":null,
            "note":null}},
          {"type":"trip/removed","tripId":"018f0000-0000-7000-8000-00000000000d"},
          {"type":"checklist/saved","checklist":{"id":"018f0000-0000-7000-8000-00000000000b",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","formId":"018f0000-0000-7000-8000-00000000000c",
            "doneOn":"2026-12-16","time":null,"odometer":null,"driverId":null,"note":null,"answers":{"q1":["Sí"]}}},
          {"type":"contracts/updated","contracts":[{"id":"018f0000-0000-7000-8000-000000000003",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","driverId":"018f0000-0000-7000-8000-000000000004",
            "kind":"daily_rental","frequency":"daily","startsOn":"2026-12-01","closedOn":null,
            "rates":[{"from":"2026-12-01","amount":25000,"byWeekday":{"0":10000}}],"exceptions":[],
            "charges":[{"id":"ch-1","date":"2026-04-16","amount":127000,"reason":"Patios"}],
            "depositTarget":50000}]},
          {"type":"charge/saved","contractId":"018f0000-0000-7000-8000-000000000003",
            "charge":{"id":"ch-2","date":"2026-11-04","amount":12000,"reason":"Direccional partido"}},
          {"type":"charge/removed","contractId":"018f0000-0000-7000-8000-000000000003","chargeId":"ch-2"}
        ]"#;
        let actions: Vec<Action> = serde_json::from_str(json).unwrap();
        let Some(Action::ContractsUpdated { contracts }) = actions.get(actions.len() - 3) else { panic!("{actions:?}") };
        assert_eq!(contracts[0].rates[0].by_weekday["0"], 10_000.0);
        assert_eq!(contracts[0].charges.len(), 1);
        assert_eq!(contracts[0].deposit_target, Some(50_000.0));
        assert!(check_rates(&contracts[0].rates, &contracts[0].exceptions).is_ok());
        assert!(check_charges(&contracts[0].charges).is_ok());
        assert!(check_deposit_target(contracts[0].deposit_target).is_ok());
        assert!(matches!(actions.get(actions.len() - 2), Some(Action::ChargeSaved { .. })));
        assert!(matches!(actions.last(), Some(Action::ChargeRemoved { .. })));
    }

    #[test]
    fn reads_the_corrections_the_api_sends() {
        let json = r#"[
          {"type":"document/updated","documentId":"018f0000-0000-7000-8000-000000000001","changes":{"cost":261200}},
          {"type":"document/removed","documentId":"018f0000-0000-7000-8000-000000000001"},
          {"type":"reading/updated","reading":{"id":"018f0000-0000-7000-8000-000000000001",
            "vehicleId":"018f0000-0000-7000-8000-000000000002","readOn":"2026-12-16","odometer":1200}},
          {"type":"payment/moved","paymentId":"018f0000-0000-7000-8000-000000000001","contractId":null},
          {"type":"contract/removed","contractId":"018f0000-0000-7000-8000-000000000003"}
        ]"#;
        let actions: Vec<Action> = serde_json::from_str(json).unwrap();
        let Action::DocumentUpdated { changes, .. } = &actions[0] else { panic!("{actions:?}") };
        assert_eq!((changes.cost, changes.expires_on), (Some(261_200.0), None));
        assert!(matches!(actions[1], Action::DocumentRemoved { keep_expense: false, .. }));
        // Un nombre mal escrito no pasa como si nada hubiera cambiado.
        assert!(serde_json::from_str::<DocumentChanges>(r#"{"costo":1}"#).is_err());
    }

    #[test]
    fn a_document_expires_after_it_is_issued() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        assert!(check_document_dates(day(5), day(5)).is_ok());
        assert!(check_document_dates(day(5), day(4)).is_err());
    }

    #[test]
    fn a_trip_fits_between_the_readings_around_it() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let readings = [(day(10), 1000.0), (day(12), 1100.0), (day(15), 1500.0)];
        assert_eq!(trip_room(&readings, day(9), None), None);
        assert_eq!(trip_room(&readings, day(16), None), Some((1500.0, None)));
        assert_eq!(trip_room(&readings, day(12), None), Some((1100.0, Some((day(15), 1500.0)))));
        // Al corregir la de 1000 a 1100, la limita lo que siguió ese mismo día.
        assert_eq!(trip_room(&readings, day(12), Some((1000.0, 1100.0))), Some((1000.0, Some((day(12), 1100.0)))));
    }

    #[test]
    fn a_vehicle_needs_a_plate_or_a_name_and_different_tanks() {
        let vehicle = |plate: &str, name: &str, fuels: &[&str]| Vehicle {
            id: Uuid::nil(),
            plate: String::new(),
            vehicle_type: "tractor".into(),
            brand: "John Deere".into(),
            model: "5075E".into(),
            year: None,
            color: None,
            status: "idle".into(),
            odometer: 0.0,
            average_daily_km: 0.0,
            driver_id: None,
            fuel_kinds: fuels.iter().map(|f| f.to_string()).collect(),
            distance_unit: "h".into(),
            unit_locked: false,
            details: Some(VehicleDetails {
                plate: plate.into(),
                name: name.into(),
                ownership: "own".into(),
                second_tank_capacity: Some(20.0),
                ..Default::default()
            }),
        };
        let ok = vehicle_input(&vehicle("abc123", "", &["liquid"])).unwrap();
        assert_eq!(ok.plate.as_deref(), Some("ABC123"));
        assert_eq!(ok.second_tank_capacity, None);
        assert!(vehicle_input(&vehicle("", "El viejo", &["liquid", "lpg"])).is_ok());
        assert!(vehicle_input(&vehicle("", " ", &["liquid"])).is_err());
        assert!(vehicle_input(&vehicle("A", "", &["lpg", "lpg"])).is_err());
        assert!(vehicle_input(&vehicle("A", "", &[])).is_err());
    }

    #[test]
    fn colors_are_stored_as_lowercase_hex() {
        assert_eq!(hex_color(" #DC2626 ").unwrap().as_deref(), Some("#dc2626"));
        assert_eq!(hex_color("").unwrap(), None);
        for wrong in ["rojo", "dc2626", "#dc262", "#dc26zz", "#dc2626ff"] {
            assert!(hex_color(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn rejects_impossible_values() {
        assert!(money(-1.0).is_err());
        assert!(money(1e20).is_err());
        assert_eq!(money(25_000.5).unwrap().to_string(), "25000.5");
        assert!(check_rates(&[], &[]).is_err());
        let day = NaiveDate::from_ymd_opt(2026, 4, 16).unwrap();
        assert!(check_charges(&[ExtraCharge { id: "c1".into(), date: day, amount: 0.0, reason: "Patios".into() }]).is_err());
        assert!(check_charges(&[ExtraCharge { id: "c1".into(), date: day, amount: 12000.0, reason: "  ".into() }]).is_err());
        assert!(check_charges(&[
            ExtraCharge { id: "dup".into(), date: day, amount: 12000.0, reason: "A".into() },
            ExtraCharge { id: "dup".into(), date: day, amount: 5000.0, reason: "B".into() },
        ]).is_err());
        assert!(check_deposit_target(Some(0.0)).is_err());
        assert!(check_deposit_target(Some(-10.0)).is_err());
        assert!(check_deposit_target(Some(50_000.0)).is_ok());
        assert!(check_deposit_target(None).is_ok());
    }
}
