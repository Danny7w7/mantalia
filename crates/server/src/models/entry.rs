//! Registros de un vehículo: repostaje, gasto, servicio, ingreso, lectura,
//! ruta y checklist.

use std::collections::HashMap;

use chrono::{DateTime, NaiveDate, Utc};
use mantalia_core::checklist::{Answers, Question};
use mantalia_core::installments;
use mantalia_core::odometer::Reading;
use mantalia_core::permissions::Module;
use rust_decimal::prelude::*;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryKind {
    Refuel,
    Expense,
    Service,
    Income,
    Reading,
    Route,
    Checklist,
}

impl EntryKind {
    pub const ALL: [EntryKind; 7] =
        [Self::Refuel, Self::Expense, Self::Service, Self::Income, Self::Route, Self::Reading, Self::Checklist];

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Refuel => "refuel",
            Self::Expense => "expense",
            Self::Service => "service",
            Self::Income => "income",
            Self::Reading => "reading",
            Self::Route => "route",
            Self::Checklist => "checklist",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Refuel => "Repostaje",
            Self::Expense => "Gasto",
            Self::Service => "Servicio",
            Self::Income => "Ingreso",
            Self::Reading => "Lectura",
            Self::Route => "Ruta",
            Self::Checklist => "Checklist",
        }
    }
    /// Concordancia de género: «Ruta registrada», «Gasto registrado».
    pub fn agree(self, participle: &str) -> String {
        match self {
            Self::Reading | Self::Route => format!("{}a", participle.trim_end_matches('o')),
            _ => participle.to_string(),
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            Self::Refuel => "Repostajes",
            Self::Expense => "Gastos",
            Self::Service => "Servicios",
            Self::Income => "Ingresos",
            Self::Reading => "Lecturas",
            Self::Route => "Rutas",
            Self::Checklist => "Checklists",
        }
    }
    pub fn hint(self) -> &'static str {
        match self {
            Self::Refuel => "Combustible o carga eléctrica",
            Self::Expense => "Seguros, impuestos, peajes, multas…",
            Self::Service => "Mantenimiento y reparaciones",
            Self::Income => "Alquiler, fletes, aplicaciones…",
            Self::Reading => "Solo el odómetro de hoy",
            Self::Route => "Trayecto, reembolso o flete",
            Self::Checklist => "Inspección del vehículo",
        }
    }
    pub fn module(self) -> Module {
        match self {
            Self::Refuel => Module::Refuel,
            Self::Expense => Module::Expense,
            Self::Service => Module::Service,
            Self::Income => Module::Income,
            Self::Reading => Module::Reading,
            Self::Route => Module::Route,
            Self::Checklist => Module::Checklist,
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct EntryRow {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub kind: String,
    pub occurred_at: DateTime<Utc>,
    pub odometer: Option<Decimal>,
    pub title: Option<String>,
    pub amount: Decimal,
    pub discount: Decimal,
    pub member_id: Option<Uuid>,
    pub member_name: Option<String>,
    pub place_id: Option<Uuid>,
    pub place_name: Option<String>,
    pub reason_id: Option<Uuid>,
    pub reason_name: Option<String>,
    pub payment_method_id: Option<Uuid>,
    pub payment_name: Option<String>,
    pub income_type_id: Option<Uuid>,
    pub income_type_name: Option<String>,
    pub notes: Option<String>,
    pub missed_previous: bool,
    pub installments_count: Option<i32>,
    pub installment_first: Option<NaiveDate>,
    pub installment_period: Option<String>,
    pub ended_at: Option<DateTime<Utc>>,
    pub end_odometer: Option<Decimal>,
    pub origin_id: Option<Uuid>,
    pub origin_name: Option<String>,
    pub destination_id: Option<Uuid>,
    pub destination_name: Option<String>,
    pub rate_per_distance: Option<Decimal>,
    pub is_freight: bool,
    pub cargo_type: Option<String>,
    pub contractor: Option<String>,
    pub cargo_quantity: Option<Decimal>,
    pub cargo_unit: Option<String>,
    pub cargo_weight_kg: Option<Decimal>,
    pub cargo_volume_m3: Option<Decimal>,
    pub form_id: Option<Uuid>,
    pub form_title: Option<String>,
    pub form_snapshot: Option<Json<Vec<Question>>>,
    pub answers: Option<Json<Answers>>,
    pub created_by: Option<Uuid>,
    pub attachment_count: i64,
}

impl EntryRow {
    pub fn kind(&self) -> EntryKind {
        EntryKind::parse(&self.kind).unwrap_or(EntryKind::Expense)
    }
    pub fn in_progress(&self) -> bool {
        self.kind() == EntryKind::Route && self.end_odometer.is_none()
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct ItemRow {
    pub entry_id: Uuid,
    pub type_id: Uuid,
    pub type_name: String,
    pub amount: Decimal,
}

#[derive(Debug, Clone, FromRow)]
pub struct RefuelLineRow {
    pub entry_id: Uuid,
    pub fuel_id: Uuid,
    pub fuel_name: String,
    pub fuel_kind: String,
    pub separate_average: bool,
    pub tank: i16,
    pub unit_price: Decimal,
    pub total: Decimal,
    pub quantity: Decimal,
    pub quantity_unit: String,
    pub full_tank: bool,
    pub battery_start_pct: Option<Decimal>,
    pub battery_end_pct: Option<Decimal>,
    pub duration_minutes: Option<i32>,
}

impl RefuelLineRow {
    pub fn unit(&self) -> mantalia_core::units::QuantityUnit {
        mantalia_core::units::QuantityUnit::parse(&self.quantity_unit).unwrap_or(mantalia_core::units::QuantityUnit::L)
    }
    pub fn fuel(&self) -> mantalia_core::units::FuelKind {
        mantalia_core::units::FuelKind::parse(&self.fuel_kind).unwrap_or(mantalia_core::units::FuelKind::Liquid)
    }
    /// Cantidad en la unidad base (litros, unidad de gas o kWh).
    pub fn base_quantity(&self) -> f64 {
        self.unit().to_base(self.quantity.to_f64().unwrap_or(0.0))
    }
    /// Grupo para calcular el consumo: los combustibles con promedio aparte
    /// van solos; el resto se agrupa por tipo (líquido, GLP, GNC, eléctrico).
    pub fn group_key(&self) -> String {
        if self.separate_average {
            self.fuel_id.to_string()
        } else {
            self.fuel_kind.clone()
        }
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct StopRow {
    pub entry_id: Uuid,
    pub place_id: Option<Uuid>,
    pub place_name: Option<String>,
    pub odometer: Option<Decimal>,
}

#[derive(Debug, Clone, FromRow)]
pub struct InstallmentRow {
    pub entry_id: Uuid,
    pub number: i32,
    pub due_date: NaiveDate,
    pub amount: Decimal,
}

/// Registro con todos sus detalles.
#[derive(Debug, Clone)]
pub struct Entry {
    pub row: EntryRow,
    pub items: Vec<ItemRow>,
    pub lines: Vec<RefuelLineRow>,
    pub stops: Vec<StopRow>,
    pub installments: Vec<InstallmentRow>,
}

impl Entry {
    pub fn kind(&self) -> EntryKind {
        self.row.kind()
    }

    /// Título para mostrar en el histórico.
    pub fn headline(&self) -> String {
        if let Some(t) = self.row.title.as_deref().filter(|t| !t.trim().is_empty()) {
            return t.trim().to_string();
        }
        match self.kind() {
            EntryKind::Refuel => {
                let names: Vec<&str> = self.lines.iter().map(|l| l.fuel_name.as_str()).collect();
                if names.is_empty() { "Repostaje".into() } else { names.join(" + ") }
            }
            EntryKind::Expense | EntryKind::Service => {
                let names: Vec<&str> = self.items.iter().map(|i| i.type_name.as_str()).collect();
                match names.len() {
                    0 => self.kind().label().into(),
                    1 => names[0].into(),
                    n => format!("{} +{}", names[0], n - 1),
                }
            }
            EntryKind::Income => self.row.income_type_name.clone().unwrap_or_else(|| "Ingreso".into()),
            EntryKind::Reading => "Lectura del odómetro".into(),
            EntryKind::Route => {
                let o = self.row.origin_name.as_deref().unwrap_or("Origen");
                let d = self.row.destination_name.as_deref().unwrap_or("…");
                format!("{o} → {d}")
            }
            EntryKind::Checklist => self.row.form_title.clone().unwrap_or_else(|| "Checklist".into()),
        }
    }

    pub fn total_quantity_text(&self) -> Option<(Decimal, String)> {
        let line = self.lines.first()?;
        Some((self.lines.iter().map(|l| l.quantity).sum(), line.unit().symbol().to_string()))
    }

    /// Distancia de una ruta terminada.
    pub fn route_distance(&self) -> Option<Decimal> {
        match (self.row.odometer, self.row.end_odometer) {
            (Some(a), Some(b)) => Some(b - a),
            _ => None,
        }
    }
}

const SELECT: &str = "SELECT e.id, e.vehicle_id, e.kind, e.occurred_at, e.odometer, e.title, e.amount, e.discount,
        e.member_id, m.name AS member_name, e.place_id, pl.name AS place_name, e.reason_id, rs.name AS reason_name,
        e.payment_method_id, pm.name AS payment_name, e.income_type_id, it.name AS income_type_name, e.notes,
        e.missed_previous, e.installments_count, e.installment_first, e.installment_period, e.ended_at,
        e.end_odometer, e.origin_id, o.name AS origin_name, e.destination_id, d.name AS destination_name,
        e.rate_per_distance, e.is_freight, e.cargo_type, e.contractor, e.cargo_quantity, e.cargo_unit,
        e.cargo_weight_kg, e.cargo_volume_m3, e.form_id, f.title AS form_title, e.form_snapshot, e.answers,
        e.created_by,
        (SELECT count(*) FROM attachments a WHERE a.entry_id = e.id) AS attachment_count
    FROM entries e
    LEFT JOIN members m ON m.id = e.member_id
    LEFT JOIN catalog_items pl ON pl.id = e.place_id
    LEFT JOIN catalog_items rs ON rs.id = e.reason_id
    LEFT JOIN catalog_items pm ON pm.id = e.payment_method_id
    LEFT JOIN catalog_items it ON it.id = e.income_type_id
    LEFT JOIN catalog_items o ON o.id = e.origin_id
    LEFT JOIN catalog_items d ON d.id = e.destination_id
    LEFT JOIN checklist_forms f ON f.id = e.form_id";

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub vehicle_ids: Vec<Uuid>,
    pub kinds: Option<Vec<String>>,
    pub from: Option<DateTime<Utc>>,
    pub to: Option<DateTime<Utc>>,
    /// Alcance "registros propios": solo los del miembro o creados por él.
    pub own_member: Option<Uuid>,
    pub member_id: Option<Uuid>,
    pub reason_id: Option<Uuid>,
    pub place_id: Option<Uuid>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub ascending: bool,
}

pub async fn list(c: &mut PgConnection, f: &Filter) -> sqlx::Result<Vec<Entry>> {
    let order = if f.ascending { "ASC" } else { "DESC" };
    let sql = format!(
        "{SELECT}
         WHERE e.vehicle_id = ANY($1)
           AND ($2::text[] IS NULL OR e.kind = ANY($2))
           AND ($3::timestamptz IS NULL OR e.occurred_at >= $3)
           AND ($4::timestamptz IS NULL OR e.occurred_at < $4)
           AND ($5::uuid IS NULL OR e.member_id = $5 OR e.created_by = $5)
           AND ($6::uuid IS NULL OR e.member_id = $6)
           AND ($7::uuid IS NULL OR e.reason_id = $7)
           AND ($8::uuid IS NULL OR e.place_id = $8 OR e.origin_id = $8 OR e.destination_id = $8)
           AND ($9::text IS NULL OR concat_ws(' ', e.title, e.notes, pl.name, it.name, o.name, d.name, f.title,
                    e.contractor, m.name,
                    (SELECT string_agg(c.name, ' ') FROM entry_items ei JOIN catalog_items c ON c.id = ei.type_id
                      WHERE ei.entry_id = e.id),
                    (SELECT string_agg(c.name, ' ') FROM refuel_lines rl JOIN catalog_items c ON c.id = rl.fuel_id
                      WHERE rl.entry_id = e.id)) ILIKE '%' || $9 || '%')
         ORDER BY e.occurred_at {order}, e.created_at {order}
         LIMIT $10"
    );
    let rows = sqlx::query_as::<_, EntryRow>(&sql)
        .bind(&f.vehicle_ids)
        .bind(&f.kinds)
        .bind(f.from)
        .bind(f.to)
        .bind(f.own_member)
        .bind(f.member_id)
        .bind(f.reason_id)
        .bind(f.place_id)
        .bind(f.search.as_deref().map(|s| s.replace('%', "").replace('_', "")))
        .bind(f.limit.unwrap_or(100_000))
        .fetch_all(&mut *c)
        .await?;
    hydrate(c, rows).await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Entry> {
    let row = sqlx::query_as::<_, EntryRow>(&format!("{SELECT} WHERE e.id = $1")).bind(id).fetch_one(&mut *c).await?;
    let mut v = hydrate(c, vec![row]).await?;
    Ok(v.remove(0))
}

/// Carga los detalles (tipos, combustibles, paradas y cuotas) de varios registros.
async fn hydrate(c: &mut PgConnection, rows: Vec<EntryRow>) -> sqlx::Result<Vec<Entry>> {
    if rows.is_empty() {
        return Ok(vec![]);
    }
    let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let items = sqlx::query_as::<_, ItemRow>(
        "SELECT ei.entry_id, ei.type_id, c.name AS type_name, ei.amount
         FROM entry_items ei JOIN catalog_items c ON c.id = ei.type_id
         WHERE ei.entry_id = ANY($1) ORDER BY ei.position",
    )
    .bind(&ids)
    .fetch_all(&mut *c)
    .await?;
    let lines = sqlx::query_as::<_, RefuelLineRow>(
        "SELECT rl.entry_id, rl.fuel_id, c.name AS fuel_name, c.fuel_kind, c.separate_average, rl.tank, rl.unit_price,
                rl.total, rl.quantity, rl.quantity_unit, rl.full_tank, rl.battery_start_pct, rl.battery_end_pct,
                rl.duration_minutes
         FROM refuel_lines rl JOIN catalog_items c ON c.id = rl.fuel_id
         WHERE rl.entry_id = ANY($1) ORDER BY rl.tank",
    )
    .bind(&ids)
    .fetch_all(&mut *c)
    .await?;
    let stops = sqlx::query_as::<_, StopRow>(
        "SELECT s.entry_id, s.place_id, c.name AS place_name, s.odometer
         FROM route_stops s LEFT JOIN catalog_items c ON c.id = s.place_id
         WHERE s.entry_id = ANY($1) ORDER BY s.position",
    )
    .bind(&ids)
    .fetch_all(&mut *c)
    .await?;
    let installments = sqlx::query_as::<_, InstallmentRow>(
        "SELECT entry_id, number, due_date, amount FROM entry_installments WHERE entry_id = ANY($1) ORDER BY number",
    )
    .bind(&ids)
    .fetch_all(&mut *c)
    .await?;

    let mut by_items: HashMap<Uuid, Vec<ItemRow>> = HashMap::new();
    for i in items {
        by_items.entry(i.entry_id).or_default().push(i);
    }
    let mut by_lines: HashMap<Uuid, Vec<RefuelLineRow>> = HashMap::new();
    for l in lines {
        by_lines.entry(l.entry_id).or_default().push(l);
    }
    let mut by_stops: HashMap<Uuid, Vec<StopRow>> = HashMap::new();
    for s in stops {
        by_stops.entry(s.entry_id).or_default().push(s);
    }
    let mut by_inst: HashMap<Uuid, Vec<InstallmentRow>> = HashMap::new();
    for i in installments {
        by_inst.entry(i.entry_id).or_default().push(i);
    }
    Ok(rows
        .into_iter()
        .map(|row| Entry {
            items: by_items.remove(&row.id).unwrap_or_default(),
            lines: by_lines.remove(&row.id).unwrap_or_default(),
            stops: by_stops.remove(&row.id).unwrap_or_default(),
            installments: by_inst.remove(&row.id).unwrap_or_default(),
            row,
        })
        .collect())
}

#[derive(Debug, Clone)]
pub struct LineInput {
    pub fuel_id: Uuid,
    pub tank: i16,
    pub unit_price: Decimal,
    pub total: Decimal,
    pub quantity: Decimal,
    pub quantity_unit: String,
    pub full_tank: bool,
    pub battery_start_pct: Option<Decimal>,
    pub battery_end_pct: Option<Decimal>,
    pub duration_minutes: Option<i32>,
}

#[derive(Debug, Clone)]
pub struct StopInput {
    pub place_id: Option<Uuid>,
    pub odometer: Option<Decimal>,
}

#[derive(Debug, Clone)]
pub struct EntryInput {
    pub vehicle_id: Uuid,
    pub kind: EntryKind,
    pub occurred_at: DateTime<Utc>,
    pub odometer: Option<Decimal>,
    pub title: Option<String>,
    pub amount: Decimal,
    pub discount: Decimal,
    pub member_id: Option<Uuid>,
    pub place_id: Option<Uuid>,
    pub reason_id: Option<Uuid>,
    pub payment_method_id: Option<Uuid>,
    pub income_type_id: Option<Uuid>,
    pub notes: Option<String>,
    pub missed_previous: bool,
    pub installments: Option<(i32, NaiveDate, installments::Period)>,
    pub ended_at: Option<DateTime<Utc>>,
    pub end_odometer: Option<Decimal>,
    pub origin_id: Option<Uuid>,
    pub destination_id: Option<Uuid>,
    pub rate_per_distance: Option<Decimal>,
    pub is_freight: bool,
    pub cargo_type: Option<String>,
    pub contractor: Option<String>,
    pub cargo_quantity: Option<Decimal>,
    pub cargo_unit: Option<String>,
    pub cargo_weight_kg: Option<Decimal>,
    pub cargo_volume_m3: Option<Decimal>,
    pub form_id: Option<Uuid>,
    pub form_snapshot: Option<Vec<Question>>,
    pub answers: Option<Answers>,
    pub items: Vec<(Uuid, Decimal)>,
    pub lines: Vec<LineInput>,
    pub stops: Vec<StopInput>,
}

impl EntryInput {
    /// Un registro sin más datos que su vehículo y su fecha.
    pub fn new(vehicle_id: Uuid, kind: EntryKind, occurred_at: DateTime<Utc>) -> Self {
        Self {
            vehicle_id,
            kind,
            occurred_at,
            odometer: None,
            title: None,
            amount: Decimal::ZERO,
            discount: Decimal::ZERO,
            member_id: None,
            place_id: None,
            reason_id: None,
            payment_method_id: None,
            income_type_id: None,
            notes: None,
            missed_previous: false,
            installments: None,
            ended_at: None,
            end_odometer: None,
            origin_id: None,
            destination_id: None,
            rate_per_distance: None,
            is_freight: false,
            cargo_type: None,
            contractor: None,
            cargo_quantity: None,
            cargo_unit: None,
            cargo_weight_kg: None,
            cargo_volume_m3: None,
            form_id: None,
            form_snapshot: None,
            answers: None,
            items: vec![],
            lines: vec![],
            stops: vec![],
        }
    }

    /// Lo que ya tiene un gasto o repostaje, para cambiar solo una parte.
    pub fn from_cost(e: &Entry) -> Self {
        let r = &e.row;
        let period = r.installment_period.as_deref().and_then(installments::Period::parse);
        Self {
            odometer: r.odometer,
            title: r.title.clone(),
            amount: r.amount,
            discount: r.discount,
            member_id: r.member_id,
            place_id: r.place_id,
            reason_id: r.reason_id,
            payment_method_id: r.payment_method_id,
            notes: r.notes.clone(),
            missed_previous: r.missed_previous,
            installments: r.installments_count.zip(r.installment_first).zip(period).map(|((n, first), p)| (n, first, p)),
            items: e.items.iter().map(|i| (i.type_id, i.amount)).collect(),
            lines: e
                .lines
                .iter()
                .map(|l| LineInput {
                    fuel_id: l.fuel_id,
                    tank: l.tank,
                    unit_price: l.unit_price,
                    total: l.total,
                    quantity: l.quantity,
                    quantity_unit: l.quantity_unit.clone(),
                    full_tank: l.full_tank,
                    battery_start_pct: l.battery_start_pct,
                    battery_end_pct: l.battery_end_pct,
                    duration_minutes: l.duration_minutes,
                })
                .collect(),
            ..Self::new(r.vehicle_id, e.kind(), r.occurred_at)
        }
    }
}

/// Dónde guardar: un registro nuevo, con su id, o uno que ya existe.
#[derive(Debug, Clone, Copy)]
pub enum Target {
    New(Uuid),
    Existing(Uuid),
}

/// Crea o actualiza un registro con todos sus detalles.
pub async fn save(
    c: &mut PgConnection,
    account_id: Uuid,
    target: Target,
    created_by: Uuid,
    e: &EntryInput,
) -> sqlx::Result<Uuid> {
    let (count, first, period) = match &e.installments {
        Some((n, d, p)) => (Some(*n), Some(*d), Some(p.as_str())),
        None => (None, None, None),
    };
    let snapshot = e.form_snapshot.as_ref().map(Json);
    let answers = e.answers.as_ref().map(Json);
    // El formulario no muestra la nota de cada servicio: se conserva la que tenga.
    let mut item_notes: HashMap<Uuid, String> = HashMap::new();
    let id = match target {
        Target::New(id) => {
            sqlx::query(
                "INSERT INTO entries (id, account_id, vehicle_id, kind, occurred_at, odometer, title, amount, discount,
                    member_id, place_id, reason_id, payment_method_id, income_type_id, notes, missed_previous,
                    installments_count, installment_first, installment_period, ended_at, end_odometer, origin_id,
                    destination_id, rate_per_distance, is_freight, cargo_type, contractor, cargo_quantity, cargo_unit,
                    cargo_weight_kg, cargo_volume_m3, form_id, form_snapshot, answers, created_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20,
                    $21, $22, $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33, $34, $35)",
            )
            .bind(id)
            .bind(account_id)
            .bind(e.vehicle_id)
            .bind(e.kind.as_str())
            .bind(e.occurred_at)
            .bind(e.odometer)
            .bind(&e.title)
            .bind(e.amount)
            .bind(e.discount)
            .bind(e.member_id)
            .bind(e.place_id)
            .bind(e.reason_id)
            .bind(e.payment_method_id)
            .bind(e.income_type_id)
            .bind(&e.notes)
            .bind(e.missed_previous)
            .bind(count)
            .bind(first)
            .bind(period)
            .bind(e.ended_at)
            .bind(e.end_odometer)
            .bind(e.origin_id)
            .bind(e.destination_id)
            .bind(e.rate_per_distance)
            .bind(e.is_freight)
            .bind(&e.cargo_type)
            .bind(&e.contractor)
            .bind(e.cargo_quantity)
            .bind(&e.cargo_unit)
            .bind(e.cargo_weight_kg)
            .bind(e.cargo_volume_m3)
            .bind(e.form_id)
            .bind(&snapshot)
            .bind(&answers)
            .bind(created_by)
            .execute(&mut *c)
            .await?;
            id
        }
        Target::Existing(id) => {
            sqlx::query(
                "UPDATE entries SET vehicle_id = $2, occurred_at = $3, odometer = $4, title = $5, amount = $6,
                    discount = $7, member_id = $8, place_id = $9, reason_id = $10, payment_method_id = $11,
                    income_type_id = $12, notes = $13, missed_previous = $14, installments_count = $15,
                    installment_first = $16, installment_period = $17, ended_at = $18, end_odometer = $19,
                    origin_id = $20, destination_id = $21, rate_per_distance = $22, is_freight = $23, cargo_type = $24,
                    contractor = $25, cargo_quantity = $26, cargo_unit = $27, cargo_weight_kg = $28,
                    cargo_volume_m3 = $29, form_id = $30, form_snapshot = COALESCE($31, form_snapshot),
                    answers = $32, updated_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .bind(e.vehicle_id)
            .bind(e.occurred_at)
            .bind(e.odometer)
            .bind(&e.title)
            .bind(e.amount)
            .bind(e.discount)
            .bind(e.member_id)
            .bind(e.place_id)
            .bind(e.reason_id)
            .bind(e.payment_method_id)
            .bind(e.income_type_id)
            .bind(&e.notes)
            .bind(e.missed_previous)
            .bind(count)
            .bind(first)
            .bind(period)
            .bind(e.ended_at)
            .bind(e.end_odometer)
            .bind(e.origin_id)
            .bind(e.destination_id)
            .bind(e.rate_per_distance)
            .bind(e.is_freight)
            .bind(&e.cargo_type)
            .bind(&e.contractor)
            .bind(e.cargo_quantity)
            .bind(&e.cargo_unit)
            .bind(e.cargo_weight_kg)
            .bind(e.cargo_volume_m3)
            .bind(e.form_id)
            .bind(&snapshot)
            .bind(&answers)
            .execute(&mut *c)
            .await?;
            item_notes = sqlx::query_as::<_, (Uuid, String)>(
                "SELECT type_id, notes FROM entry_items WHERE entry_id = $1 AND notes IS NOT NULL",
            )
            .bind(id)
            .fetch_all(&mut *c)
            .await?
            .into_iter()
            .collect();
            for table in ["entry_items", "refuel_lines", "route_stops", "entry_installments"] {
                sqlx::query(&format!("DELETE FROM {table} WHERE entry_id = $1")).bind(id).execute(&mut *c).await?;
            }
            id
        }
    };

    for (pos, (type_id, amount)) in e.items.iter().enumerate() {
        sqlx::query(
            "INSERT INTO entry_items (id, account_id, entry_id, type_id, amount, position, notes)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(Uuid::now_v7())
        .bind(account_id)
        .bind(id)
        .bind(type_id)
        .bind(amount)
        .bind(pos as i32)
        .bind(item_notes.get(type_id))
        .execute(&mut *c)
        .await?;
    }
    for l in &e.lines {
        sqlx::query(
            "INSERT INTO refuel_lines (id, account_id, entry_id, fuel_id, tank, unit_price, total, quantity,
                quantity_unit, full_tank, battery_start_pct, battery_end_pct, duration_minutes)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
        )
        .bind(Uuid::now_v7())
        .bind(account_id)
        .bind(id)
        .bind(l.fuel_id)
        .bind(l.tank)
        .bind(l.unit_price)
        .bind(l.total)
        .bind(l.quantity)
        .bind(&l.quantity_unit)
        .bind(l.full_tank)
        .bind(l.battery_start_pct)
        .bind(l.battery_end_pct)
        .bind(l.duration_minutes)
        .execute(&mut *c)
        .await?;
    }
    for (pos, s) in e.stops.iter().enumerate() {
        sqlx::query(
            "INSERT INTO route_stops (id, account_id, entry_id, place_id, odometer, position) VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(Uuid::now_v7())
        .bind(account_id)
        .bind(id)
        .bind(s.place_id)
        .bind(s.odometer)
        .bind(pos as i32)
        .execute(&mut *c)
        .await?;
    }
    if let Some((n, first, period)) = &e.installments {
        for inst in installments::schedule(e.amount, *n, *first, *period) {
            sqlx::query(
                "INSERT INTO entry_installments (entry_id, account_id, number, due_date, amount) VALUES ($1, $2, $3, $4, $5)",
            )
            .bind(id)
            .bind(account_id)
            .bind(inst.number)
            .bind(inst.due_date)
            .bind(inst.amount)
            .execute(&mut *c)
            .await?;
        }
    }
    Ok(id)
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM entries WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Lecturas del odómetro de un vehículo (todos sus registros, el final de las
/// rutas y las paradas), sin el registro que se está editando.
pub async fn readings(c: &mut PgConnection, vehicle_id: Uuid, exclude: Option<Uuid>) -> sqlx::Result<Vec<Reading>> {
    #[derive(FromRow)]
    struct ReadingRow {
        id: Uuid,
        at: DateTime<Utc>,
        odometer: Decimal,
    }
    let rows = sqlx::query_as::<_, ReadingRow>(
        "SELECT id, occurred_at AS at, odometer FROM entries
          WHERE vehicle_id = $1 AND odometer IS NOT NULL AND ($2::uuid IS NULL OR id <> $2)
         UNION ALL
         SELECT id, COALESCE(ended_at, occurred_at), end_odometer FROM entries
          WHERE vehicle_id = $1 AND end_odometer IS NOT NULL AND ($2::uuid IS NULL OR id <> $2)",
    )
    .bind(vehicle_id)
    .bind(exclude)
    .fetch_all(c)
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Reading { entry_id: r.id, at: r.at.naive_utc(), odometer: r.odometer.to_f64().unwrap_or(0.0) })
        .collect())
}

/// Último precio unitario y total pagados por un combustible en un vehículo.
pub async fn last_fuel_price(
    c: &mut PgConnection,
    vehicle_id: Uuid,
    fuel_id: Uuid,
    exclude: Option<Uuid>,
) -> sqlx::Result<Option<(Decimal, Decimal)>> {
    sqlx::query_as::<_, (Decimal, Decimal)>(
        "SELECT rl.unit_price, rl.total FROM refuel_lines rl JOIN entries e ON e.id = rl.entry_id
         WHERE e.vehicle_id = $1 AND rl.fuel_id = $2 AND ($3::uuid IS NULL OR e.id <> $3)
         ORDER BY e.occurred_at DESC LIMIT 1",
    )
    .bind(vehicle_id)
    .bind(fuel_id)
    .bind(exclude)
    .fetch_optional(c)
    .await
}

/// Repostaje con el mismo odómetro (se considera duplicado).
pub async fn refuel_at_odometer(
    c: &mut PgConnection,
    vehicle_id: Uuid,
    odometer: Decimal,
    exclude: Option<Uuid>,
) -> sqlx::Result<bool> {
    sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM entries WHERE vehicle_id = $1 AND kind = 'refuel' AND odometer = $2
                        AND ($3::uuid IS NULL OR id <> $3))",
    )
    .bind(vehicle_id)
    .bind(odometer)
    .bind(exclude)
    .fetch_one(c)
    .await
}

/// Ruta en curso de un vehículo (sin odómetro final).
pub async fn open_route(c: &mut PgConnection, vehicle_id: Uuid, exclude: Option<Uuid>) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM entries WHERE vehicle_id = $1 AND kind = 'route' AND end_odometer IS NULL
           AND ($2::uuid IS NULL OR id <> $2) LIMIT 1",
    )
    .bind(vehicle_id)
    .bind(exclude)
    .fetch_optional(c)
    .await
}

/// Flujos de dinero (con cuotas) de unos vehículos entre dos fechas locales.
#[derive(Debug, Clone, FromRow)]
pub struct Flow {
    pub vehicle_id: Uuid,
    pub kind: String,
    pub member_id: Option<Uuid>,
    pub reason_id: Option<Uuid>,
    pub place_id: Option<Uuid>,
    pub direction: String,
    pub flow_date: NaiveDate,
    pub amount: Decimal,
}

pub async fn flows(
    c: &mut PgConnection,
    vehicle_ids: &[Uuid],
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    own_member: Option<Uuid>,
) -> sqlx::Result<Vec<Flow>> {
    sqlx::query_as::<_, Flow>(
        "SELECT f.vehicle_id, f.kind, f.member_id, f.reason_id, f.place_id, f.direction, f.flow_date, f.amount
         FROM money_flows f
         JOIN entries e ON e.id = f.entry_id
         WHERE f.vehicle_id = ANY($1)
           AND ($2::date IS NULL OR f.flow_date >= $2)
           AND ($3::date IS NULL OR f.flow_date <= $3)
           AND ($4::uuid IS NULL OR e.member_id = $4 OR e.created_by = $4)
         ORDER BY f.flow_date",
    )
    .bind(vehicle_ids)
    .bind(from)
    .bind(to)
    .bind(own_member)
    .fetch_all(c)
    .await
}

/// Lecturas del odómetro (inicio y fin) de varios vehículos, para calcular distancias.
pub async fn odometer_points(c: &mut PgConnection, vehicle_ids: &[Uuid]) -> sqlx::Result<Vec<(Uuid, DateTime<Utc>, Decimal)>> {
    sqlx::query_as::<_, (Uuid, DateTime<Utc>, Decimal)>(
        "SELECT vehicle_id, occurred_at, odometer FROM entries WHERE vehicle_id = ANY($1) AND odometer IS NOT NULL
         UNION ALL
         SELECT vehicle_id, COALESCE(ended_at, occurred_at), end_odometer FROM entries
          WHERE vehicle_id = ANY($1) AND end_odometer IS NOT NULL",
    )
    .bind(vehicle_ids)
    .fetch_all(c)
    .await
}

/// Último registro de un tipo de gasto o servicio en un vehículo: fecha y odómetro.
pub async fn last_of_type(
    c: &mut PgConnection,
    vehicle_id: Uuid,
    type_id: Uuid,
) -> sqlx::Result<Option<(DateTime<Utc>, Option<Decimal>)>> {
    sqlx::query_as::<_, (DateTime<Utc>, Option<Decimal>)>(
        "SELECT e.occurred_at, e.odometer FROM entries e JOIN entry_items i ON i.entry_id = e.id
         WHERE e.vehicle_id = $1 AND i.type_id = $2 ORDER BY e.occurred_at DESC LIMIT 1",
    )
    .bind(vehicle_id)
    .bind(type_id)
    .fetch_optional(c)
    .await
}

/// Combustible del último repostaje de un vehículo (para sugerirlo).
pub async fn last_fuel(c: &mut PgConnection, vehicle_id: Uuid, tank: i16) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT rl.fuel_id FROM refuel_lines rl JOIN entries e ON e.id = rl.entry_id
           JOIN catalog_items f ON f.id = rl.fuel_id
         WHERE e.vehicle_id = $1 AND rl.tank = $2 AND f.active AND NOT f.separate_average ORDER BY e.occurred_at DESC LIMIT 1",
    )
    .bind(vehicle_id)
    .bind(tank)
    .fetch_optional(c)
    .await
}

/// Respuestas del checklist anterior del mismo formulario en el vehículo.
pub async fn previous_answers(
    c: &mut PgConnection,
    vehicle_id: Uuid,
    form_id: Uuid,
    before: DateTime<Utc>,
    exclude: Option<Uuid>,
) -> sqlx::Result<Option<Answers>> {
    let row = sqlx::query_scalar::<_, Option<Json<Answers>>>(
        "SELECT answers FROM entries WHERE vehicle_id = $1 AND kind = 'checklist' AND form_id = $2
           AND occurred_at < $3 AND ($4::uuid IS NULL OR id <> $4)
         ORDER BY occurred_at DESC LIMIT 1",
    )
    .bind(vehicle_id)
    .bind(form_id)
    .bind(before)
    .bind(exclude)
    .fetch_optional(c)
    .await?;
    Ok(row.flatten().map(|j| j.0))
}

pub async fn count(c: &mut PgConnection) -> sqlx::Result<i64> {
    sqlx::query_scalar("SELECT count(*) FROM entries").fetch_one(c).await
}
