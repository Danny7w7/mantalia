//! Datos del panel de operación (la app en `frontend/`), con la misma forma que
//! `frontend/src/types/fleet.ts`. Aquí se leen; los cambios entran por
//! `handlers::api`.

use std::collections::{BTreeMap, HashSet};

use chrono::{DateTime, Days, Months, NaiveDate, Utc};
use mantalia_core::checklist::Answers;
use mantalia_core::reminders::RepeatUnit;
use mantalia_core::units::DistanceUnit;
use rust_decimal::prelude::*;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::entry::Entry;
use super::member::DriverOption;
use super::vehicle::{CustomField, VehicleRow};
use crate::fmt::Fmt;

/// Uso diario que se supone mientras no haya lecturas suficientes.
fn default_daily(unit: DistanceUnit) -> f64 {
    match unit {
        DistanceUnit::Km => 100.0,
        DistanceUnit::Mi => 60.0,
        DistanceUnit::H => 8.0,
    }
}

// ---------------------------------------------------------------------------
// Códigos del panel y su nombre en las listas de la cuenta
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceType {
    OilChange,
    Brakes,
    Tires,
    Drivetrain,
    Battery,
    GeneralInspection,
    Other,
}

impl ServiceType {
    const KEYED: [Self; 6] =
        [Self::OilChange, Self::Brakes, Self::Tires, Self::Drivetrain, Self::Battery, Self::GeneralInspection];

    pub fn key(self) -> &'static str {
        match self {
            Self::OilChange => "oil_change",
            Self::Brakes => "brakes",
            Self::Tires => "tires",
            Self::Drivetrain => "drivetrain",
            Self::Battery => "battery",
            Self::GeneralInspection => "general_inspection",
            Self::Other => "other",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::OilChange => "Cambio de aceite",
            Self::Brakes => "Frenos",
            Self::Tires => "Llantas",
            Self::Drivetrain => "Kit de arrastre",
            Self::Battery => "Batería",
            Self::GeneralInspection => "Revisión general",
            Self::Other => "Otro servicio",
        }
    }
}

/// Un servicio del catálogo del panel o, con `name`, uno propio de la cuenta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServiceRef {
    pub service: ServiceType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ServiceRef {
    /// A partir de un tipo de servicio de la cuenta.
    fn from_item(key: Option<&str>, name: &str) -> Self {
        let known = ServiceType::KEYED
            .into_iter()
            .find(|s| key == Some(s.key()) || same_name(name, s.label()));
        match known {
            Some(service) => Self { service, name: None },
            None => Self { service: ServiceType::Other, name: Some(name.to_string()) },
        }
    }

    /// El código del catálogo, o `None` si lo que lo identifica es su nombre.
    pub fn keyed(&self) -> Option<ServiceType> {
        let named = self.name.as_deref().is_some_and(|n| !same_name(n, self.service.label()));
        (!named).then_some(self.service)
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.to_lowercase()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaymentMethod {
    Cash,
    Transfer,
}

impl PaymentMethod {
    pub fn item(self) -> (&'static str, &'static str) {
        match self {
            Self::Cash => ("cash", "Efectivo"),
            Self::Transfer => ("transfer", "Transferencia"),
        }
    }
    fn from_item(key: Option<&str>, name: &str) -> Option<Self> {
        [Self::Cash, Self::Transfer].into_iter().find(|m| key == Some(m.item().0) || same_name(name, m.item().1))
    }
}

/// Tipo de ingreso de los pagos del panel.
pub const RENTAL: (&str, &str) = ("rental", "Alquiler");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum DocumentType {
    Soat,
    TechnicalInspection,
    Insurance,
    OperationCard,
}

impl DocumentType {
    /// Tipo de gasto con el que se registra lo que costó.
    pub fn item(self) -> (&'static str, &'static str) {
        match self {
            Self::Soat => ("soat", "SOAT"),
            Self::TechnicalInspection => ("technical_inspection", "Revisión técnico-mecánica"),
            Self::Insurance => ("insurance", "Seguro"),
            Self::OperationCard => ("operation_card", "Tarjeta de operación"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum ContractKind {
    DailyRental,
    RentToOwn,
    Lease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, sqlx::Type)]
#[serde(rename_all = "snake_case")]
#[sqlx(type_name = "text", rename_all = "snake_case")]
pub enum Frequency {
    Daily,
    Weekly,
    Biweekly,
    Monthly,
}

// ---------------------------------------------------------------------------
// Formas que viajan en JSON
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Vehicle {
    pub id: Uuid,
    pub plate: String,
    #[serde(rename = "type")]
    pub vehicle_type: String,
    pub brand: String,
    pub model: String,
    pub year: Option<i32>,
    /// `#rrggbb`: identifica al vehículo en el panel. `None` si no se ha elegido.
    #[serde(default)]
    pub color: Option<String>,
    pub status: String,
    pub odometer: f64,
    pub average_daily_km: f64,
    pub driver_id: Option<Uuid>,
    /// Tipo de combustible de cada tanque: uno o dos.
    #[serde(default)]
    pub fuel_kinds: Vec<String>,
    /// `km`, `mi` o `h`, para maquinaria con horómetro.
    #[serde(default)]
    pub distance_unit: String,
    /// Ya tiene registros en esa unidad: no se puede cambiar.
    #[serde(default)]
    pub unit_locked: bool,
    /// Lo que se ve al editar; `None` si el usuario no puede hacerlo.
    #[serde(default)]
    pub details: Option<VehicleDetails>,
}

/// La ficha completa de un vehículo. Los textos vacíos son datos sin llenar.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VehicleDetails {
    pub plate: String,
    pub name: String,
    pub chassis: String,
    pub vin: String,
    pub tank_capacity: Option<f64>,
    pub second_tank_capacity: Option<f64>,
    /// Un código de `vehicle::OWNERSHIP`.
    pub ownership: String,
    pub owner_name: String,
    pub purchase_price: Option<f64>,
    pub sale_price: Option<f64>,
    pub speed_limit: Option<i32>,
    pub custom_fields: Vec<CustomField>,
    pub notes: String,
}

impl From<&VehicleRow> for VehicleDetails {
    fn from(r: &VehicleRow) -> Self {
        let text = |value: &Option<String>| value.clone().unwrap_or_default();
        Self {
            plate: text(&r.plate),
            name: text(&r.name),
            chassis: text(&r.chassis),
            vin: text(&r.vin),
            tank_capacity: r.tank_capacity.map(float),
            second_tank_capacity: r.second_tank_capacity.map(float),
            ownership: r.ownership.clone(),
            owner_name: text(&r.owner_name),
            purchase_price: r.purchase_price.map(float),
            sale_price: r.sale_price.map(float),
            speed_limit: r.speed_limit,
            custom_fields: r.custom_fields.0.clone(),
            notes: text(&r.notes),
        }
    }
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Driver {
    pub id: Uuid,
    pub name: String,
    pub document_id: String,
    pub phone: String,
    pub license_category: String,
    pub license_expires_on: Option<NaiveDate>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rate {
    pub from: NaiveDate,
    pub amount: f64,
    /// Por día de la semana: "0" es domingo.
    #[serde(default)]
    pub by_weekday: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RateException {
    pub id: String,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub amount: f64,
    pub reason: Option<String>,
}

/// Un cobro adicional ligado al contrato (daños, patios, multas, repuestos, etc.).
/// Suma a la deuda del conductor sin alterar las tarifas ni contar como ingreso hasta que se pague.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtraCharge {
    pub id: String,
    pub date: NaiveDate,
    pub amount: f64,
    pub reason: String,
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contract {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub driver_id: Uuid,
    pub kind: ContractKind,
    pub frequency: Frequency,
    pub starts_on: NaiveDate,
    #[serde(default)]
    pub ends_on: Option<NaiveDate>,
    pub closed_on: Option<NaiveDate>,
    #[serde(default)]
    pub total_installments: Option<i32>,
    pub rates: Json<Vec<Rate>>,
    #[serde(default)]
    pub exceptions: Json<Vec<RateException>>,
    #[serde(default)]
    pub charges: Json<Vec<ExtraCharge>>,
    /// Depósito acordado como garantía reembolsable; `None` si no se pactó un tope.
    #[serde(default)]
    pub deposit_target: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Payment {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub contract_id: Option<Uuid>,
    pub driver_id: Option<Uuid>,
    pub amount: f64,
    pub paid_on: NaiveDate,
    pub method: Option<PaymentMethod>,
    pub reference: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub odometer: Option<f64>,
    #[serde(default)]
    pub is_deposit: bool,
    /// Nombre en la lista de tipos de ingreso; vacío es ninguno.
    #[serde(default)]
    pub income_type: String,
    /// Nombre en la lista de la cuenta: `method` solo distingue efectivo y transferencia.
    #[serde(default)]
    pub payment_method: String,
    #[serde(default)]
    pub time: Option<String>,
    #[serde(default)]
    pub installments: Option<Installments>,
    /// Es el flete de una ruta: se corrige en ella.
    #[serde(default)]
    pub freight: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlanTarget {
    Service,
    Expense,
}

impl PlanTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Service => "service",
            Self::Expense => "expense",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Period {
    pub count: i32,
    /// `day`, `week`, `month` o `year`.
    pub unit: String,
}

/// Un recordatorio. Sin `every_km` ni `every` es de una sola vez.
///
/// Un servicio que se repite se cuenta desde la última vez que se hizo o, si no
/// hay ninguna, desde el punto de partida. Los demás tocan en `due_km` o `due_on`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenancePlan {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub target: PlanTarget,
    /// En un gasto, `name` es el tipo de gasto.
    #[serde(flatten)]
    pub service: ServiceRef,
    pub every_km: Option<f64>,
    pub every: Option<Period>,
    pub due_km: Option<f64>,
    pub due_on: Option<NaiveDate>,
    pub baseline_km: f64,
    pub baseline_on: NaiveDate,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceLog {
    pub id: Uuid,
    /// Registro al que pertenece. Lo asigna el servidor.
    #[serde(default)]
    pub entry_id: Option<Uuid>,
    pub vehicle_id: Uuid,
    #[serde(flatten)]
    pub service: ServiceRef,
    pub performed_on: NaiveDate,
    pub odometer: f64,
    /// Lo que se pagó, con el descuento de la visita ya repartido.
    pub cost: f64,
    /// Lo que valía antes del descuento. Sin él, es igual a `cost`.
    #[serde(default)]
    pub price: Option<f64>,
    pub workshop: String,
    pub notes: Option<String>,
}

/// Lo que se sabe de una visita al taller además de sus servicios.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VisitDetails {
    pub installments: Option<Installments>,
    #[serde(flatten)]
    pub cost: CostDetails,
}

/// Los detalles de un registro de servicio, con su id.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub entry_id: Uuid,
    #[serde(flatten)]
    pub details: VisitDetails,
}

impl Visit {
    pub fn from_entry(e: &Entry, fmt: &Fmt) -> Self {
        let details = VisitDetails { installments: Installments::from_entry(e), cost: CostDetails::from_entry(e, fmt) };
        Self { entry_id: e.row.id, details }
    }
}

impl MaintenanceLog {
    /// Los servicios que se hicieron juntos forman un solo registro.
    pub fn same_visit(&self, other: &Self) -> bool {
        self.vehicle_id == other.vehicle_id
            && self.performed_on == other.performed_on
            && self.odometer == other.odometer
            && self.workshop == other.workshop
    }
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    #[serde(rename = "type")]
    #[sqlx(rename = "type")]
    pub document_type: DocumentType,
    #[serde(default)]
    pub number: String,
    #[serde(default)]
    pub issuer: String,
    pub issued_on: NaiveDate,
    pub expires_on: NaiveDate,
    pub cost: f64,
}

/// Lo que comparten los gastos, los repostajes y los servicios.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CostDetails {
    /// `HH:MM`. Sin ella se toma la hora actual o, en otro día, el mediodía.
    pub time: Option<String>,
    pub driver_id: Option<Uuid>,
    /// Nombres de las listas de la cuenta; vacío es ninguno.
    pub reason: String,
    pub payment_method: String,
    pub discount: f64,
}

impl CostDetails {
    pub fn from_entry(e: &Entry, fmt: &Fmt) -> Self {
        Self {
            time: Some(fmt.input_time(&e.row.occurred_at)),
            driver_id: e.row.member_id,
            reason: e.row.reason_name.clone().unwrap_or_default(),
            payment_method: e.row.payment_name.clone().unwrap_or_default(),
            discount: float(e.row.discount),
        }
    }
}

/// Cuotas en las que se reparte un gasto o un ingreso.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Installments {
    pub count: i32,
    pub first_on: NaiveDate,
    /// `monthly`, `biweekly` o `weekly`.
    pub period: String,
}

impl Installments {
    fn from_entry(e: &Entry) -> Option<Self> {
        let r = &e.row;
        Self::from_parts(r.installments_count, r.installment_first, r.installment_period.clone())
    }
    fn from_parts(count: Option<i32>, first_on: Option<NaiveDate>, period: Option<String>) -> Option<Self> {
        Some(Self { count: count?, first_on: first_on?, period: period? })
    }
}

/// Un gasto que no es servicio, con uno o varios conceptos.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Expense {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub spent_on: NaiveDate,
    pub items: Vec<ExpenseItem>,
    pub odometer: Option<f64>,
    pub place: String,
    pub note: Option<String>,
    pub installments: Option<Installments>,
    /// Pagó un documento: el panel lo muestra con él y no como otro gasto.
    #[serde(default)]
    pub for_document: bool,
    #[serde(flatten)]
    pub details: CostDetails,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExpenseItem {
    pub name: String,
    pub amount: f64,
}

impl Expense {
    pub fn from_entry(e: &Entry, fmt: &Fmt, for_document: bool) -> Self {
        let r = &e.row;
        Self {
            id: e.row.id,
            vehicle_id: e.row.vehicle_id,
            spent_on: fmt.local_date(&e.row.occurred_at),
            items: e.items.iter().map(|i| ExpenseItem { name: i.type_name.clone(), amount: float(i.amount) }).collect(),
            odometer: r.odometer.map(float),
            place: r.place_name.clone().unwrap_or_default(),
            note: r.notes.clone(),
            installments: Installments::from_entry(e),
            for_document,
            details: CostDetails::from_entry(e, fmt),
        }
    }
}

/// Un combustible de la lista de la cuenta.
#[derive(Debug, Clone, Serialize)]
pub struct Fuel {
    pub id: Uuid,
    pub name: String,
    /// `liquid`, `lpg`, `cng` o `electric`.
    pub kind: &'static str,
    pub unit: &'static str,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Refuel {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub filled_on: NaiveDate,
    pub odometer: f64,
    /// Uno por tanque.
    pub lines: Vec<RefuelLine>,
    pub station: String,
    /// No se registró el repostaje anterior: el consumo se vuelve a contar desde aquí.
    pub missed_previous: bool,
    pub note: Option<String>,
    /// Ya con su unidad. Lo calcula el servidor.
    #[serde(default)]
    pub consumption: Option<String>,
    #[serde(flatten)]
    pub details: CostDetails,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefuelLine {
    pub tank: i16,
    pub fuel_id: Uuid,
    pub unit_price: f64,
    pub total: f64,
    pub quantity: f64,
    #[serde(default)]
    pub unit: String,
    pub full_tank: bool,
    /// Solo en una carga eléctrica: batería al empezar y al terminar, y lo que tardó.
    pub battery_start: Option<f64>,
    pub battery_end: Option<f64>,
    pub duration_minutes: Option<i32>,
}

impl Refuel {
    pub fn from_entry(e: &Entry, fmt: &Fmt, consumption: Option<String>) -> Self {
        Self {
            id: e.row.id,
            vehicle_id: e.row.vehicle_id,
            filled_on: fmt.local_date(&e.row.occurred_at),
            odometer: e.row.odometer.map(float).unwrap_or_default(),
            lines: e
                .lines
                .iter()
                .map(|l| RefuelLine {
                    tank: l.tank,
                    fuel_id: l.fuel_id,
                    unit_price: float(l.unit_price),
                    total: float(l.total),
                    quantity: float(l.quantity),
                    unit: l.unit().symbol().into(),
                    full_tank: l.full_tank,
                    battery_start: l.battery_start_pct.map(float),
                    battery_end: l.battery_end_pct.map(float),
                    duration_minutes: l.duration_minutes,
                })
                .collect(),
            station: e.row.place_name.clone().unwrap_or_default(),
            missed_previous: e.row.missed_previous,
            note: e.row.notes.clone(),
            consumption,
            details: CostDetails::from_entry(e, fmt),
        }
    }
}

fn float(value: Decimal) -> f64 {
    value.to_f64().unwrap_or_default()
}

#[derive(Debug, Clone, FromRow, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub read_on: NaiveDate,
    pub odometer: f64,
}

/// Una ruta: lo que recorrió el vehículo, que se suma a su odómetro.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Trip {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub made_on: NaiveDate,
    pub distance: f64,
    /// Lo que marcaba al terminar. Lo calcula el servidor: lo que se envíe no cuenta.
    pub odometer: Option<f64>,
    pub note: Option<String>,
}

impl Trip {
    pub fn from_entry(e: &Entry, fmt: &Fmt) -> Self {
        let r = &e.row;
        Self {
            id: r.id,
            vehicle_id: r.vehicle_id,
            made_on: fmt.local_date(&r.occurred_at),
            distance: e.route_distance().map(float).unwrap_or_default(),
            odometer: r.end_odometer.map(float),
            note: r.notes.clone(),
        }
    }
}

/// Un checklist lleno. No viene con la flota: se pide cada uno.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checklist {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    /// `None` si el formulario ya no existe: el checklist guarda sus preguntas.
    pub form_id: Option<Uuid>,
    pub done_on: NaiveDate,
    /// `HH:MM`. Sin ella se toma la hora actual o, en otro día, el mediodía.
    pub time: Option<String>,
    pub odometer: Option<f64>,
    pub driver_id: Option<Uuid>,
    pub note: Option<String>,
    pub answers: Answers,
}

impl Checklist {
    pub fn from_entry(e: &Entry, fmt: &Fmt) -> Self {
        let r = &e.row;
        Self {
            id: r.id,
            vehicle_id: r.vehicle_id,
            form_id: r.form_id,
            done_on: fmt.local_date(&r.occurred_at),
            time: Some(fmt.input_time(&r.occurred_at)),
            odometer: r.odometer.map(float),
            driver_id: r.member_id,
            note: r.notes.clone(),
            answers: r.answers.as_ref().map(|a| a.0.clone()).unwrap_or_default(),
        }
    }
}

/// Un archivo adjunto. Se abre en `/attachments/{id}`.
#[derive(Debug, Clone, FromRow, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attachment {
    pub id: Uuid,
    pub entry_id: Uuid,
    pub name: String,
    pub size_bytes: i64,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FleetData {
    pub vehicles: Vec<Vehicle>,
    /// Fuera de servicio: solo su ficha, sin lo que tienen registrado.
    pub inactive_vehicles: Vec<Vehicle>,
    pub drivers: Vec<Driver>,
    pub contracts: Vec<Contract>,
    pub payments: Vec<Payment>,
    pub services: Vec<ServiceRef>,
    pub maintenance_plans: Vec<MaintenancePlan>,
    pub maintenance_logs: Vec<MaintenanceLog>,
    /// Los detalles de cada registro de servicio.
    pub visits: Vec<Visit>,
    pub documents: Vec<Document>,
    pub expenses: Vec<Expense>,
    /// Nombres de los tipos de gasto de la cuenta.
    pub expense_types: Vec<String>,
    pub income_types: Vec<String>,
    pub reasons: Vec<String>,
    pub payment_methods: Vec<String>,
    /// A quién se le puede anotar un gasto: cualquier miembro activo.
    pub people: Vec<DriverOption>,
    pub fuels: Vec<Fuel>,
    pub refuels: Vec<Refuel>,
    pub readings: Vec<Reading>,
    pub trips: Vec<Trip>,
    pub attachments: Vec<Attachment>,
}

// ---------------------------------------------------------------------------
// Consultas. `own` es el miembro cuando solo puede ver sus propios registros.
// ---------------------------------------------------------------------------

/// Lo que comparten las consultas: qué vehículos, de quién y en qué zona horaria.
pub struct Scope<'a> {
    pub account_id: Uuid,
    pub vehicles: &'a [Uuid],
    pub own: Option<Uuid>,
    pub timezone: &'a str,
}

const CONTRACT_COLUMNS: &str = "id, vehicle_id, driver_id, kind, frequency, starts_on, ends_on, closed_on,
    total_installments, rates, exceptions, charges, deposit_target::float8 AS deposit_target";

pub async fn contracts(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<Contract>> {
    sqlx::query_as::<_, Contract>(&format!(
        "SELECT {CONTRACT_COLUMNS} FROM contracts
         WHERE vehicle_id = ANY($1) AND ($2::uuid IS NULL OR driver_id = $2) ORDER BY starts_on, created_at"
    ))
    .bind(s.vehicles)
    .bind(s.own)
    .fetch_all(c)
    .await
}

pub async fn contract(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Contract> {
    sqlx::query_as::<_, Contract>(&format!("SELECT {CONTRACT_COLUMNS} FROM contracts WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

/// Miembros con perfil de conductor y los que tienen o tuvieron un contrato.
pub async fn drivers(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<Driver>> {
    sqlx::query_as::<_, Driver>(
        "SELECT m.id, m.name, COALESCE(m.document_id, '') AS document_id, COALESCE(m.phone, '') AS phone,
                COALESCE(m.license_category, '') AS license_category, m.license_expires_on
         FROM members m JOIN profiles p ON p.id = m.profile_id
         WHERE m.account_id = $1 AND ($2::uuid IS NULL OR m.id = $2)
           AND ((m.active AND p.system_key = 'driver') OR EXISTS (SELECT 1 FROM contracts k WHERE k.driver_id = m.id))
         ORDER BY lower(m.name)",
    )
    .bind(s.account_id)
    .bind(s.own)
    .fetch_all(c)
    .await
}

#[derive(FromRow)]
struct PaymentRow {
    id: Uuid,
    vehicle_id: Uuid,
    contract_id: Option<Uuid>,
    member_id: Option<Uuid>,
    amount: f64,
    paid_on: NaiveDate,
    method_key: Option<String>,
    method_name: Option<String>,
    reference: Option<String>,
    type_name: Option<String>,
    notes: Option<String>,
    odometer: Option<f64>,
    is_deposit: bool,
    freight: bool,
    time: String,
    installments_count: Option<i32>,
    installment_first: Option<NaiveDate>,
    installment_period: Option<String>,
}

/// Todo lo que entra: pagos, otros ingresos y fletes terminados.
pub async fn payments(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<Payment>> {
    let rows = sqlx::query_as::<_, PaymentRow>(
        "SELECT e.id, e.vehicle_id, e.contract_id, e.member_id, e.amount::float8 AS amount,
                (e.occurred_at AT TIME ZONE $3)::date AS paid_on, pm.system_key AS method_key, pm.name AS method_name,
                e.reference, e.kind = 'route' AS freight, to_char(e.occurred_at AT TIME ZONE $3, 'HH24:MI') AS time,
                e.installments_count, e.installment_first, e.installment_period,
                CASE WHEN e.kind = 'route' THEN 'Flete' ELSE it.name END AS type_name, e.notes,
                COALESCE(e.end_odometer, e.odometer)::float8 AS odometer, e.is_deposit
         FROM entries e
         LEFT JOIN catalog_items pm ON pm.id = e.payment_method_id
         LEFT JOIN catalog_items it ON it.id = e.income_type_id
         WHERE e.vehicle_id = ANY($1) AND ($2::uuid IS NULL OR e.member_id = $2 OR e.created_by = $2)
           AND (e.kind = 'income' OR (e.kind = 'route' AND e.is_freight AND e.end_odometer IS NOT NULL))
         ORDER BY e.occurred_at, e.created_at",
    )
    .bind(s.vehicles)
    .bind(s.own)
    .bind(s.timezone)
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            let payment_method = r.method_name.unwrap_or_default();
            Payment {
                id: r.id,
                vehicle_id: r.vehicle_id,
                contract_id: r.contract_id,
                driver_id: r.member_id,
                amount: r.amount,
                paid_on: r.paid_on,
                method: PaymentMethod::from_item(r.method_key.as_deref(), &payment_method),
                reference: r.reference,
                note: r.notes,
                odometer: r.odometer,
                is_deposit: r.is_deposit,
                income_type: r.type_name.unwrap_or_default(),
                payment_method,
                time: Some(r.time),
                installments: Installments::from_parts(
                    r.installments_count,
                    r.installment_first,
                    r.installment_period,
                ),
                freight: r.freight,
            }
        })
        .collect())
}

/// Valor de cada tipo dentro de un registro, con el descuento repartido.
const ITEM_COST: &str = "(CASE WHEN e.discount > 0
        THEN round(i.amount * e.amount / NULLIF(sum(i.amount) OVER (PARTITION BY e.id), 0), 2)
        ELSE i.amount END)::float8";

#[derive(FromRow)]
struct LogRow {
    id: Uuid,
    entry_id: Uuid,
    vehicle_id: Uuid,
    type_key: Option<String>,
    type_name: String,
    performed_on: NaiveDate,
    odometer: f64,
    cost: Option<f64>,
    price: f64,
    workshop: String,
    notes: Option<String>,
}

pub async fn maintenance_logs(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<MaintenanceLog>> {
    // Un servicio sin odómetro toma la última lectura que había en su fecha.
    let rows = sqlx::query_as::<_, LogRow>(&format!(
        "SELECT i.id, e.id AS entry_id, e.vehicle_id, t.system_key AS type_key, t.name AS type_name,
                (e.occurred_at AT TIME ZONE $3)::date AS performed_on,
                COALESCE(e.odometer, (SELECT max(GREATEST(x.odometer, x.end_odometer)) FROM entries x
                    WHERE x.vehicle_id = e.vehicle_id AND x.occurred_at <= e.occurred_at), 0)::float8 AS odometer,
                {ITEM_COST} AS cost, i.amount::float8 AS price, COALESCE(p.name, '') AS workshop,
                CASE WHEN i.position = 0 THEN e.notes ELSE i.notes END AS notes
         FROM entries e
         JOIN entry_items i ON i.entry_id = e.id
         JOIN catalog_items t ON t.id = i.type_id
         LEFT JOIN catalog_items p ON p.id = e.place_id
         WHERE e.kind = 'service' AND e.vehicle_id = ANY($1)
           AND ($2::uuid IS NULL OR e.member_id = $2 OR e.created_by = $2)
         ORDER BY e.occurred_at, e.created_at, i.position"
    ))
    .bind(s.vehicles)
    .bind(s.own)
    .bind(s.timezone)
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| MaintenanceLog {
            id: r.id,
            entry_id: Some(r.entry_id),
            vehicle_id: r.vehicle_id,
            service: ServiceRef::from_item(r.type_key.as_deref(), &r.type_name),
            performed_on: r.performed_on,
            odometer: r.odometer,
            cost: r.cost.unwrap_or(0.0),
            price: Some(r.price),
            workshop: r.workshop,
            notes: r.notes,
        })
        .collect())
}

/// Registros que pagaron un documento: salen con él y no como otro gasto.
pub async fn document_entries(c: &mut PgConnection) -> sqlx::Result<HashSet<Uuid>> {
    let ids = sqlx::query_scalar::<_, Uuid>("SELECT entry_id FROM vehicle_documents WHERE entry_id IS NOT NULL")
        .fetch_all(c)
        .await?;
    Ok(ids.into_iter().collect())
}

/// Lecturas de odómetro sueltas, sin otro registro.
pub async fn readings(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<Reading>> {
    sqlx::query_as::<_, Reading>(
        "SELECT id, vehicle_id, (occurred_at AT TIME ZONE $3)::date AS read_on, odometer::float8 AS odometer
         FROM entries
         WHERE kind = 'reading' AND odometer IS NOT NULL AND vehicle_id = ANY($1)
           AND ($2::uuid IS NULL OR member_id = $2 OR created_by = $2)
         ORDER BY occurred_at, created_at",
    )
    .bind(s.vehicles)
    .bind(s.own)
    .bind(s.timezone)
    .fetch_all(c)
    .await
}

/// Archivos de los registros de esos tipos.
pub async fn attachments(c: &mut PgConnection, s: &Scope<'_>, kinds: &[&str]) -> sqlx::Result<Vec<Attachment>> {
    sqlx::query_as::<_, Attachment>(
        "SELECT a.id, a.entry_id, a.file_name AS name, a.size_bytes
         FROM attachments a JOIN entries e ON e.id = a.entry_id
         WHERE e.kind = ANY($3) AND e.vehicle_id = ANY($1)
           AND ($2::uuid IS NULL OR e.member_id = $2 OR e.created_by = $2)
         ORDER BY a.created_at",
    )
    .bind(s.vehicles)
    .bind(s.own)
    .bind(kinds)
    .fetch_all(c)
    .await
}

/// Los vencimientos se ven siempre; lo que costó, solo si el registro es visible.
pub async fn documents(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<Document>> {
    sqlx::query_as::<_, Document>(
        "SELECT d.id, d.vehicle_id, d.type, d.number, d.issuer, d.issued_on, d.expires_on,
                CASE WHEN $2::uuid IS NULL OR e.member_id = $2 OR e.created_by = $2
                     THEN COALESCE(e.amount, 0) ELSE 0 END::float8 AS cost
         FROM vehicle_documents d LEFT JOIN entries e ON e.id = d.entry_id
         WHERE d.vehicle_id = ANY($1) ORDER BY d.issued_on, d.created_at",
    )
    .bind(s.vehicles)
    .bind(s.own)
    .fetch_all(c)
    .await
}

/// Un documento, con lo que costó, y el gasto donde quedó ese valor.
pub async fn document(c: &mut PgConnection, id: Uuid) -> sqlx::Result<(Document, Option<Uuid>)> {
    let document = sqlx::query_as::<_, Document>(
        "SELECT d.id, d.vehicle_id, d.type, d.number, d.issuer, d.issued_on, d.expires_on,
                COALESCE(e.amount, 0)::float8 AS cost
         FROM vehicle_documents d LEFT JOIN entries e ON e.id = d.entry_id WHERE d.id = $1",
    )
    .bind(id)
    .fetch_one(&mut *c)
    .await?;
    let entry_id = sqlx::query_scalar("SELECT entry_id FROM vehicle_documents WHERE id = $1").bind(id).fetch_one(c).await?;
    Ok((document, entry_id))
}

#[derive(FromRow)]
struct PlanRow {
    id: Uuid,
    vehicle_id: Uuid,
    target_kind: String,
    type_key: Option<String>,
    type_name: String,
    notes: Option<String>,
    repeat: bool,
    repeat_distance: Option<f64>,
    repeat_every: Option<i32>,
    repeat_unit: Option<String>,
    due_odometer: Option<f64>,
    due_date: Option<NaiveDate>,
    baseline_odometer: Option<f64>,
    baseline_date: Option<NaiveDate>,
    created_on: NaiveDate,
}

impl PlanRow {
    fn into_plan(self) -> MaintenancePlan {
        let unit = self.repeat_unit.as_deref().and_then(RepeatUnit::parse);
        let period = self.repeat_every.filter(|n| self.repeat && *n > 0).zip(unit);
        let start = period.zip(self.due_date).and_then(|((n, unit), due)| sub_period(due, n, unit));
        let every_km = self.repeat_distance.filter(|d| self.repeat && *d > 0.0);
        let (target, service) = if self.target_kind == PlanTarget::Service.as_str() {
            (PlanTarget::Service, ServiceRef::from_item(self.type_key.as_deref(), &self.type_name))
        } else {
            (PlanTarget::Expense, ServiceRef { service: ServiceType::Other, name: Some(self.type_name) })
        };
        MaintenancePlan {
            id: self.id,
            vehicle_id: self.vehicle_id,
            target,
            service,
            every_km,
            every: period.map(|(count, unit)| Period { count, unit: unit.as_str().into() }),
            due_km: self.due_odometer,
            due_on: self.due_date,
            note: self.notes,
            baseline_km: self
                .baseline_odometer
                .or_else(|| Some((self.due_odometer? - every_km?).max(0.0)))
                .unwrap_or(0.0),
            baseline_on: self.baseline_date.or(start).unwrap_or(self.created_on),
        }
    }
}

fn sub_period(date: NaiveDate, n: i32, unit: RepeatUnit) -> Option<NaiveDate> {
    let n = n.clamp(1, 10_000) as u32;
    match unit {
        RepeatUnit::Day => date.checked_sub_days(Days::new(n as u64)),
        RepeatUnit::Week => date.checked_sub_days(Days::new(7 * n as u64)),
        RepeatUnit::Month => date.checked_sub_months(Months::new(n)),
        RepeatUnit::Year => date.checked_sub_months(Months::new(12 * n)),
    }
}

/// Los recordatorios que faltan por cumplir.
pub async fn maintenance_plans(c: &mut PgConnection, s: &Scope<'_>) -> sqlx::Result<Vec<MaintenancePlan>> {
    let rows = sqlx::query_as::<_, PlanRow>(
        "SELECT r.id, r.vehicle_id, r.target_kind, t.system_key AS type_key, t.name AS type_name, r.notes, r.repeat,
                r.repeat_distance::float8 AS repeat_distance, r.repeat_every, r.repeat_unit,
                r.due_odometer::float8 AS due_odometer, r.due_date, r.baseline_odometer::float8 AS baseline_odometer,
                r.baseline_date, (r.created_at AT TIME ZONE $2)::date AS created_on
         FROM reminders r JOIN catalog_items t ON t.id = r.type_id
         WHERE r.vehicle_id = ANY($1) AND r.completed_at IS NULL
         ORDER BY r.created_at",
    )
    .bind(s.vehicles)
    .bind(s.timezone)
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().map(PlanRow::into_plan).collect())
}

/// Servicios propios de la cuenta, además de los del catálogo del panel.
pub async fn services(c: &mut PgConnection) -> sqlx::Result<Vec<ServiceRef>> {
    let rows = sqlx::query_as::<_, (Option<String>, String)>(
        "SELECT system_key, name FROM catalog_items WHERE kind = 'service_type' AND active ORDER BY lower(name)",
    )
    .fetch_all(c)
    .await?;
    Ok(rows
        .iter()
        .map(|(key, name)| ServiceRef::from_item(key.as_deref(), name))
        .filter(|s| s.name.is_some())
        .collect())
}

/// Promedio diario según las lecturas de los 30 días anteriores a la última.
pub fn average_daily(readings: &[(DateTime<Utc>, f64)], unit: DistanceUnit) -> f64 {
    let default = default_daily(unit);
    let Some(last) = readings.iter().max_by_key(|(at, _)| *at) else { return default };
    let since = last.0 - chrono::Duration::days(30);
    let recent = || readings.iter().filter(|(at, _)| *at >= since);
    let Some(first) = recent().min_by_key(|(at, _)| *at) else { return default };
    let days = (last.0 - first.0).num_hours() as f64 / 24.0;
    // Con menos de una semana, un viaje largo daría un promedio exagerado.
    if days < 7.0 {
        return default;
    }
    ((last.1 - first.1).max(0.0) / days).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn services_match_by_key_or_name() {
        let battery = ServiceRef::from_item(None, "batería");
        assert_eq!(battery, ServiceRef { service: ServiceType::Battery, name: None });
        let renamed = ServiceRef::from_item(Some("oil_change"), "Aceite y filtro");
        assert_eq!(renamed.service, ServiceType::OilChange);
        let own = ServiceRef::from_item(None, "Lavado");
        assert_eq!(own.keyed(), None);
        assert_eq!(own.name.as_deref(), Some("Lavado"));
    }

    #[test]
    fn plans_keep_their_period_and_due_date() {
        let row = || PlanRow {
            id: Uuid::nil(),
            vehicle_id: Uuid::nil(),
            target_kind: "service".into(),
            type_key: None,
            type_name: "Lavado".into(),
            notes: None,
            repeat: true,
            repeat_distance: Some(5_000.0),
            repeat_every: Some(1),
            repeat_unit: Some("month".into()),
            due_odometer: Some(25_000.0),
            due_date: Some(d(2026, 3, 15)),
            baseline_odometer: None,
            baseline_date: None,
            created_on: d(2026, 1, 1),
        };
        let plan = row().into_plan();
        assert_eq!(plan.every, Some(Period { count: 1, unit: "month".into() }));
        assert_eq!(plan.baseline_on, d(2026, 2, 15));
        assert_eq!(plan.baseline_km, 20_000.0);

        let once = PlanRow { repeat: false, target_kind: "expense".into(), ..row() }.into_plan();
        assert_eq!(once.target, PlanTarget::Expense);
        assert_eq!(once.service.name.as_deref(), Some("Lavado"));
        assert_eq!((once.every_km, once.every), (None, None));
        assert_eq!(once.due_on, Some(d(2026, 3, 15)));
    }

    #[test]
    fn average_needs_a_week_of_readings() {
        let at = |day| Utc.with_ymd_and_hms(2026, 12, day, 12, 0, 0).unwrap();
        let km = DistanceUnit::Km;
        assert_eq!(average_daily(&[], km), 100.0);
        assert_eq!(average_daily(&[], DistanceUnit::H), 8.0);
        assert_eq!(average_daily(&[(at(1), 1_000.0), (at(3), 5_000.0)], km), 100.0);
        assert_eq!(average_daily(&[(at(11), 2_500.0), (at(1), 1_000.0)], km), 150.0);
    }
}
