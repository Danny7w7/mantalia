//! Registros: crear, ver, editar y borrar los siete tipos, con adjuntos.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Multipart, Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::CookieJar;
use chrono::{DateTime, NaiveDateTime, Utc};
use mantalia_core::checklist::{self, Answers, Question};
use mantalia_core::installments::Period;
use mantalia_core::odometer::{self, OdometerProblem};
use mantalia_core::permissions::Action;
use mantalia_core::units::{DistanceUnit, FuelKind};
use rust_decimal::prelude::*;
use uuid::Uuid;

use super::{done, render};
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::fmt::Fmt;
use crate::forms::{self, FormErrors, FormValues, Reader, Upload};
use crate::models::attachment::{self, AttachmentRow};
use crate::models::catalog::{self, CatalogItem, CatalogKind};
use crate::models::entry::{self, Entry, EntryInput, EntryKind, LineInput, StopInput, Target};
use crate::models::vehicle::{self, VehicleBrief};
use crate::models::{form, member, reminder};
use crate::views::{self, InsightView, Opt};
use crate::{stats, AppState};

// ---------------------------------------------------------------------------
// Elegir el tipo de registro
// ---------------------------------------------------------------------------

pub struct KindTile {
    pub kind: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

#[derive(Template)]
#[template(path = "entries/choose.html")]
struct ChoosePage {
    ctx: Ctx,
    nav: &'static str,
    kinds: Vec<KindTile>,
}

pub async fn choose_kind(ctx: Ctx) -> AppResult<Response> {
    let kinds: Vec<KindTile> = EntryKind::ALL
        .into_iter()
        .filter(|k| ctx.can(k.module(), Action::Create))
        .map(|k| KindTile { kind: k.as_str(), label: k.label(), hint: k.hint() })
        .collect();
    if kinds.is_empty() {
        return Err(AppError::Forbidden);
    }
    Ok(render(&ChoosePage { ctx, nav: "history", kinds })?.into_response())
}

// ---------------------------------------------------------------------------
// Formulario
// ---------------------------------------------------------------------------

pub struct FuelOpt {
    pub id: String,
    pub name: String,
    pub kind: &'static str,
    pub unit: &'static str,
}

pub struct ChoiceView {
    pub value: String,
    pub checked: bool,
}

pub struct QuestionView {
    pub id: String,
    pub label: String,
    pub kind: &'static str,
    pub required: bool,
    pub options: Vec<ChoiceView>,
    pub text: String,
    pub error: bool,
}

pub struct RowPair {
    pub a: String,
    pub b: String,
}

pub struct FileView {
    pub id: String,
    pub name: String,
    pub size: String,
    pub is_image: bool,
}

#[derive(Template)]
#[template(path = "entries/form.html")]
struct FormPage {
    ctx: Ctx,
    nav: &'static str,
    kind: &'static str,
    kind_label: &'static str,
    action: String,
    editing: bool,
    entry_id: String,
    v: FormValues,
    errors: FormErrors,
    warnings: Vec<String>,
    vehicles: Vec<Opt>,
    unit: &'static str,
    last_odo: String,
    last_odo_value: String,
    has_second_tank: bool,
    fuels: Vec<FuelOpt>,
    stations: Vec<Opt>,
    places: Vec<Opt>,
    reasons: Vec<Opt>,
    payments: Vec<Opt>,
    drivers: Vec<Opt>,
    types: Vec<Opt>,
    types_slug: &'static str,
    types_module: &'static str,
    income_types: Vec<Opt>,
    forms: Vec<Opt>,
    items: Vec<RowPair>,
    stops: Vec<RowPair>,
    questions: Vec<QuestionView>,
    cargo_types: Vec<Opt>,
    cargo_units: Vec<Opt>,
    periods: Vec<Opt>,
    currency: String,
    files: Vec<FileView>,
    can_pick_driver: bool,
}

pub const CARGO_TYPES: [(&str, &str); 12] = [
    ("general", "Carga general"),
    ("bulk", "Granel"),
    ("liquid", "Líquidos"),
    ("refrigerated", "Refrigerada"),
    ("dangerous", "Peligrosa"),
    ("livestock", "Animales vivos"),
    ("vehicles", "Vehículos"),
    ("container", "Contenedores"),
    ("construction", "Materiales de construcción"),
    ("agricultural", "Productos agrícolas"),
    ("moving", "Mudanza"),
    ("parcels", "Paquetes"),
];

pub const CARGO_UNITS: [(&str, &str); 11] = [
    ("kg", "kg"),
    ("t", "t"),
    ("l", "L"),
    ("m3", "m³"),
    ("unit", "unidades"),
    ("box", "cajas"),
    ("pallet", "pallets"),
    ("sack", "sacos"),
    ("big_bag", "big bags"),
    ("container", "contenedores"),
    ("linear_m", "metros lineales"),
];

pub fn cargo_type_label(code: &str) -> &str {
    CARGO_TYPES.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or(code)
}

pub fn cargo_unit_label(code: &str) -> &str {
    CARGO_UNITS.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or(code)
}

/// Listas de la cuenta que usan los formularios.
struct Lookups {
    by_id: HashMap<Uuid, CatalogItem>,
    items: Vec<CatalogItem>,
    drivers: Vec<member::DriverOption>,
    forms: Vec<form::FormRow>,
}

impl Lookups {
    async fn load(c: &mut sqlx::PgConnection, ctx: &Ctx) -> AppResult<Self> {
        let items = catalog::all(&mut *c).await?;
        let drivers = member::drivers(&mut *c, ctx.account.id).await?;
        let forms = form::list(&mut *c, false).await?;
        let by_id = items.iter().map(|i| (i.id, i.clone())).collect();
        Ok(Self { by_id, items, drivers, forms })
    }

    /// Opciones activas de un tipo, más la elegida aunque esté inactiva.
    fn opts(&self, kind: CatalogKind, selected: &str) -> Vec<Opt> {
        self.items
            .iter()
            .filter(|i| i.kind == kind.as_str() && (i.active || i.id.to_string() == selected))
            .map(|i| Opt::new(i.id.to_string(), i.name.clone()))
            .collect()
    }

    fn opts_multi(&self, kind: CatalogKind, selected: &[&str]) -> Vec<Opt> {
        self.items
            .iter()
            .filter(|i| i.kind == kind.as_str() && (i.active || selected.contains(&i.id.to_string().as_str())))
            .map(|i| Opt::new(i.id.to_string(), i.name.clone()))
            .collect()
    }

    fn check(&self, id: Option<Uuid>, kind: CatalogKind) -> Option<Uuid> {
        id.filter(|id| self.by_id.get(id).map(|i| i.kind == kind.as_str()).unwrap_or(false))
    }
}

fn vehicle_from(ctx: &Ctx, value: &str) -> Option<VehicleBrief> {
    Uuid::parse_str(value).ok().and_then(|id| ctx.vehicles.iter().find(|v| v.id == id).cloned())
}

fn default_vehicle(ctx: &Ctx) -> Option<VehicleBrief> {
    ctx.current.clone().filter(|v| v.active).or_else(|| ctx.active_vehicles().first().map(|v| (*v).clone()))
}

#[allow(clippy::too_many_arguments)]
async fn form_page(
    state: &AppState,
    ctx: Ctx,
    kind: EntryKind,
    editing: Option<&Entry>,
    v: FormValues,
    errors: FormErrors,
    warnings: Vec<String>,
) -> AppResult<Response> {
    let vehicle = vehicle_from(&ctx, v.get("vehicle")).or_else(|| default_vehicle(&ctx));
    let mut tx = ctx.tx(&state.db).await?;
    let lk = Lookups::load(&mut tx, &ctx).await?;
    let (last_odo, last_odo_value) = match &vehicle {
        Some(veh) => match vehicle::last_odometer(&mut tx, veh.id).await? {
            Some(o) => (format!("Último: {} {}", ctx.fmt.odo(&o), veh.unit().label()), o.normalize().to_string()),
            None => (String::new(), String::new()),
        },
        None => (String::new(), String::new()),
    };
    let mut files = Vec::new();
    if let Some(e) = editing {
        for a in attachment::for_entry(&mut tx, e.row.id).await? {
            files.push(FileView {
                id: a.id.to_string(),
                name: a.file_name.clone(),
                size: ctx.fmt.bytes(&a.size_bytes),
                is_image: a.is_image(),
            });
        }
    }
    // Preguntas del checklist: las guardadas al editar o las del formulario elegido.
    let mut questions_src: Vec<Question> = Vec::new();
    if kind == EntryKind::Checklist {
        if let Some(snap) = editing.and_then(|e| e.row.form_snapshot.as_ref()) {
            questions_src = snap.0.clone();
        } else if let Some(f) = Uuid::parse_str(v.get("form")).ok().and_then(|id| lk.forms.iter().find(|f| f.id == id)) {
            questions_src = f.questions.0.clone();
        }
    }
    tx.commit().await?;

    let fmt = &ctx.fmt;
    let questions = questions_src
        .iter()
        .map(|q| {
            let key = format!("q_{}", q.id);
            QuestionView {
                id: q.id.clone(),
                label: q.label.clone(),
                kind: q.kind.as_str(),
                required: q.required,
                options: q.options.iter().map(|o| ChoiceView { value: o.clone(), checked: v.contains(&key, o) }).collect(),
                text: v.get(&key).to_string(),
                error: errors.has(&key),
            }
        })
        .collect();

    let fuels = lk
        .items
        .iter()
        .filter(|i| i.kind == "fuel" && (i.active || v.contains("fuel", &i.id.to_string()) || v.contains("fuel2", &i.id.to_string())))
        .map(|i| FuelOpt {
            id: i.id.to_string(),
            name: i.name.clone(),
            kind: i.fuel().as_str(),
            unit: fmt.quantity_unit(i.fuel()).symbol(),
        })
        .collect();

    let mut vehicles: Vec<Opt> = ctx
        .vehicles
        .iter()
        .filter(|x| x.active || vehicle.as_ref().map(|s| s.id == x.id).unwrap_or(false))
        .map(|x| Opt::new(x.id.to_string(), x.display()))
        .collect();
    if vehicles.is_empty() {
        vehicles = Vec::new();
    }

    let (types_kind, types_slug, types_module) = if kind == EntryKind::Service {
        (CatalogKind::ServiceType, "service-types", "service_types")
    } else {
        (CatalogKind::ExpenseType, "expense-types", "expense_types")
    };
    let item_types: Vec<&str> = v.all("item_type");
    let types = lk.opts_multi(types_kind, &item_types);
    let mut items: Vec<RowPair> = item_types
        .iter()
        .zip(v.all("item_amount").iter().chain(std::iter::repeat(&"")))
        .map(|(a, b)| RowPair { a: a.to_string(), b: b.to_string() })
        .collect();
    if items.is_empty() {
        items.push(RowPair { a: String::new(), b: String::new() });
    }
    let stops: Vec<RowPair> = v
        .all("stop_place")
        .iter()
        .zip(v.all("stop_odo").iter().chain(std::iter::repeat(&"")))
        .map(|(a, b)| RowPair { a: a.to_string(), b: b.to_string() })
        .collect();

    let drivers: Vec<Opt> = lk.drivers.iter().map(|d| Opt::new(d.id.to_string(), d.name.clone())).collect();
    let forms: Vec<Opt> = lk
        .forms
        .iter()
        .filter(|f| f.active || v.is("form", &f.id.to_string()))
        .map(|f| Opt::new(f.id.to_string(), f.title.clone()))
        .collect();

    let action = match editing {
        Some(e) => format!("/entries/{}", e.row.id),
        None => format!("/entries/new/{}", kind.as_str()),
    };
    let page = FormPage {
        nav: "history",
        kind: kind.as_str(),
        kind_label: kind.label(),
        action,
        editing: editing.is_some(),
        entry_id: editing.map(|e| e.row.id.to_string()).unwrap_or_default(),
        unit: vehicle.as_ref().map(|x| x.unit().label()).unwrap_or("km"),
        has_second_tank: vehicle.as_ref().map(|x| x.second_fuel().is_some()).unwrap_or(false),
        last_odo,
        last_odo_value,
        fuels,
        stations: lk.opts(CatalogKind::GasStation, v.get("place")),
        places: lk.opts(CatalogKind::Place, v.get("place")),
        reasons: lk.opts(CatalogKind::Reason, v.get("reason")),
        payments: lk.opts(CatalogKind::PaymentMethod, v.get("payment")),
        drivers,
        types,
        types_slug,
        types_module,
        income_types: lk.opts(CatalogKind::IncomeType, v.get("income_type")),
        forms,
        items,
        stops,
        questions,
        cargo_types: CARGO_TYPES.iter().map(|(c, l)| Opt::new(*c, *l)).collect(),
        cargo_units: CARGO_UNITS.iter().map(|(c, l)| Opt::new(*c, *l)).collect(),
        periods: Period::ALL.iter().map(|p| Opt::new(p.as_str(), p.label())).collect(),
        currency: ctx.fmt.currency().to_string(),
        files,
        can_pick_driver: ctx.own_scope().is_none(),
        vehicles,
        v,
        errors,
        warnings,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn new_page(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(kind): Path<String>,
    Query(q): Query<Vec<(String, String)>>,
) -> AppResult<Response> {
    let kind = EntryKind::parse(&kind).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Action::Create)?;
    let q = FormValues::new(q);
    let Some(vehicle) = vehicle_from(&ctx, q.get("vehicle")).filter(|v| v.active).or_else(|| default_vehicle(&ctx)) else {
        let jar = CookieJar::new();
        return Ok(done(jar, "Primero agrega un vehículo activo.", "/vehicles/new").into_response());
    };
    let now = ctx.fmt.now_local();
    let mut v = FormValues::default();
    v.set("vehicle", vehicle.id.to_string());
    v.set("date", now.format("%Y-%m-%d").to_string());
    v.set("time", now.format("%H:%M").to_string());
    v.set("member", ctx.member.id.to_string());
    v.set("inst_first", now.format("%Y-%m-%d").to_string());
    v.set("inst_period", "monthly");
    v.set("inst_count", "2");
    if q.has("form") {
        v.set("form", q.get("form"));
    }
    let mut tx = ctx.tx(&state.db).await?;
    match kind {
        EntryKind::Refuel => {
            v.set("full", "on");
            v.set("full2", "on");
            let fuel = match entry::last_fuel(&mut tx, vehicle.id, 1).await? {
                Some(f) => Some(f),
                None => catalog::default_fuel(&mut tx, vehicle.fuel()).await?,
            };
            if let Some(f) = fuel {
                v.set("fuel", f.to_string());
                if let Some((price, _)) = entry::last_fuel_price(&mut tx, vehicle.id, f, None).await? {
                    v.set("price", price.normalize().to_string());
                }
            }
            if let Some(kind2) = vehicle.second_fuel() {
                let fuel2 = match entry::last_fuel(&mut tx, vehicle.id, 2).await? {
                    Some(f) => Some(f),
                    None => catalog::default_fuel(&mut tx, kind2).await?,
                };
                if let Some(f) = fuel2 {
                    v.set("fuel2", f.to_string());
                }
            }
        }
        EntryKind::Expense | EntryKind::Service => {
            if q.has("type") {
                v.push("item_type", q.get("type"));
                v.push("item_amount", "");
            }
        }
        EntryKind::Route => {
            if let Some(o) = vehicle::last_odometer(&mut tx, vehicle.id).await? {
                v.set("odometer", o.normalize().to_string());
            }
        }
        EntryKind::Checklist => {
            if !v.has("form") {
                if let Some(f) = form::list(&mut tx, true).await?.first() {
                    v.set("form", f.id.to_string());
                }
            }
        }
        _ => {}
    }
    tx.commit().await?;
    form_page(&state, ctx, kind, None, v, FormErrors::default(), vec![]).await
}

/// Valores del formulario a partir de un registro guardado.
fn values_from(fmt: &Fmt, e: &Entry) -> FormValues {
    let r = &e.row;
    let mut v = FormValues::default();
    let s = |d: Decimal| d.normalize().to_string();
    v.set("vehicle", r.vehicle_id.to_string());
    v.set("date", fmt.input_date(&r.occurred_at));
    v.set("time", fmt.input_time(&r.occurred_at));
    if let Some(o) = r.odometer {
        v.set("odometer", s(o));
    }
    if let Some(m) = r.member_id {
        v.set("member", m.to_string());
    }
    for (key, id) in [("place", r.place_id), ("reason", r.reason_id), ("payment", r.payment_method_id), ("income_type", r.income_type_id), ("origin", r.origin_id), ("destination", r.destination_id), ("form", r.form_id)] {
        if let Some(id) = id {
            v.set(key, id.to_string());
        }
    }
    v.set("notes", r.notes.clone().unwrap_or_default());
    if !r.discount.is_zero() {
        v.set("discount", s(r.discount));
    }
    if r.missed_previous {
        v.set("missed", "on");
    }
    // En una ruta, el valor calculado con la tarifa se deja vacío para que se
    // recalcule si cambian los odómetros.
    let distance = r.end_odometer.zip(r.odometer).map(|(b, a)| b - a).unwrap_or_default();
    let computed = r.rate_per_distance.map(|x| (x * distance).round_dp(2)).unwrap_or_default();
    if e.kind() != EntryKind::Route || r.amount != computed {
        v.set("amount", s(r.amount));
    }
    match r.installments_count {
        Some(n) if n > 1 => {
            v.set("inst_on", "on");
            v.set("inst_count", n.to_string());
        }
        _ => v.set("inst_count", "2"),
    }
    v.set(
        "inst_first",
        r.installment_first.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_else(|| fmt.input_date(&r.occurred_at)),
    );
    v.set("inst_period", r.installment_period.clone().unwrap_or_else(|| "monthly".into()));
    for i in &e.items {
        v.push("item_type", i.type_id.to_string());
        v.push("item_amount", s(i.amount));
    }
    for l in &e.lines {
        let suffix = if l.tank == 2 { "2" } else { "" };
        if l.tank == 2 {
            v.set("has2", "on");
        }
        v.set(&format!("fuel{suffix}"), l.fuel_id.to_string());
        v.set(&format!("price{suffix}"), s(l.unit_price));
        v.set(&format!("total{suffix}"), s(l.total));
        v.set(&format!("qty{suffix}"), s(l.quantity));
        if l.full_tank {
            v.set(&format!("full{suffix}"), "on");
        }
        if let Some(b) = l.battery_start_pct {
            v.set(&format!("bat_start{suffix}"), s(b));
        }
        if let Some(b) = l.battery_end_pct {
            v.set(&format!("bat_end{suffix}"), s(b));
        }
        if let Some(d) = l.duration_minutes {
            v.set(&format!("duration{suffix}"), d.to_string());
        }
    }
    // Rutas
    if let Some(t) = r.ended_at {
        v.set("end_date", fmt.input_date(&t));
        v.set("end_time", fmt.input_time(&t));
    }
    if let Some(o) = r.end_odometer {
        v.set("end_odometer", s(o));
    }
    if let Some(x) = r.rate_per_distance {
        v.set("rate", s(x));
    }
    if r.is_freight {
        v.set("freight", "on");
    }
    v.set("cargo_type", r.cargo_type.clone().unwrap_or_default());
    v.set("contractor", r.contractor.clone().unwrap_or_default());
    v.set("cargo_unit", r.cargo_unit.clone().unwrap_or_default());
    if let Some(x) = r.cargo_quantity {
        v.set("cargo_qty", s(x));
    }
    if let Some(x) = r.cargo_weight_kg {
        v.set("cargo_weight", s(x));
    }
    if let Some(x) = r.cargo_volume_m3 {
        v.set("cargo_volume", s(x));
    }
    for st in &e.stops {
        v.push("stop_place", st.place_id.map(|p| p.to_string()).unwrap_or_default());
        v.push("stop_odo", st.odometer.map(s).unwrap_or_default());
    }
    // Checklist
    if let Some(a) = &r.answers {
        for (q, values) in &a.0 {
            for val in values {
                v.push(&format!("q_{q}"), val.clone());
            }
        }
    }
    v
}

fn check_visible(ctx: &Ctx, e: &Entry) -> AppResult<()> {
    ctx.vehicle(e.row.vehicle_id)?;
    if let Some(own) = ctx.own_scope() {
        if e.row.member_id != Some(own) && e.row.created_by != Some(own) {
            return Err(AppError::NotFound);
        }
    }
    Ok(())
}

pub async fn edit_page(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    tx.commit().await?;
    check_visible(&ctx, &e)?;
    ctx.require(e.kind().module(), Action::Edit)?;
    let v = values_from(&ctx.fmt, &e);
    form_page(&state, ctx, e.kind(), Some(&e), v, FormErrors::default(), vec![]).await
}

// ---------------------------------------------------------------------------
// Lectura y validación
// ---------------------------------------------------------------------------

struct Parsed {
    input: EntryInput,
    errors: FormErrors,
}

fn local_dt(fmt: &Fmt, r: &mut Reader, date_key: &str, time_key: &str) -> Option<DateTime<Utc>> {
    let d = r.date(date_key)?;
    let t = r.time(time_key);
    Some(fmt.to_utc(NaiveDateTime::new(d, t)))
}

fn parse_line(r: &mut Reader, lk: &Lookups, fmt: &Fmt, suffix: &str, tank: i16) -> Option<LineInput> {
    let k = |name: &str| format!("{name}{suffix}");
    let fuel_id = r.uuid(&k("fuel"));
    let fuel = lk.check(fuel_id, CatalogKind::Fuel).and_then(|id| lk.by_id.get(&id));
    if fuel.is_none() {
        r.errors.add(&k("fuel"), "Elige el combustible.");
    }
    let price = r.non_negative(&k("price"));
    let total = r.non_negative(&k("total"));
    let qty = r.non_negative(&k("qty"));
    let (price, total, qty) = match (price, total, qty) {
        (Some(p), Some(t), Some(q)) => (p, t, q),
        (Some(p), Some(t), None) if !p.is_zero() => (p, t, (t / p).round_dp(3)),
        (Some(p), None, Some(q)) => (p, (p * q).round_dp(2), q),
        (None, Some(t), Some(q)) if !q.is_zero() => ((t / q).round_dp(3), t, q),
        _ => {
            r.errors.add(&k("qty"), "Completa dos de estos tres: precio, total y cantidad.");
            return None;
        }
    };
    if qty <= Decimal::ZERO {
        r.errors.add(&k("qty"), "La cantidad debe ser mayor que cero.");
    }
    let bat_start = r.non_negative(&k("bat_start"));
    let bat_end = r.non_negative(&k("bat_end"));
    for (key, val) in [(k("bat_start"), bat_start), (k("bat_end"), bat_end)] {
        if val.map(|b| b > Decimal::ONE_HUNDRED).unwrap_or(false) {
            r.errors.add(&key, "Debe estar entre 0 y 100.");
        }
    }
    let duration = r.int(&k("duration"));
    let fuel = fuel?;
    let is_ev = fuel.fuel() == FuelKind::Electric;
    Some(LineInput {
        fuel_id: fuel.id,
        tank,
        unit_price: price,
        total,
        quantity: qty,
        quantity_unit: fmt.quantity_unit(fuel.fuel()).as_str().to_string(),
        full_tank: r.v.checked(&k("full")),
        battery_start_pct: bat_start.filter(|_| is_ev),
        battery_end_pct: bat_end.filter(|_| is_ev),
        duration_minutes: duration.filter(|_| is_ev),
    })
}

fn parse_installments(r: &mut Reader, date: Option<DateTime<Utc>>, fmt: &Fmt) -> Option<(i32, chrono::NaiveDate, Period)> {
    if !r.v.checked("inst_on") {
        return None;
    }
    let count = r.int("inst_count").unwrap_or(0);
    if !(2..=99).contains(&count) {
        r.errors.add("inst_count", "Entre 2 y 99 cuotas.");
        return None;
    }
    let first = r.date("inst_first").or_else(|| date.map(|d| fmt.local_date(&d)))?;
    let period = Period::parse(r.v.get("inst_period")).unwrap_or(Period::Monthly);
    Some((count, first, period))
}

fn parse(ctx: &Ctx, kind: EntryKind, v: &FormValues, lk: &Lookups, vehicle: &VehicleBrief) -> Parsed {
    let fmt = &ctx.fmt;
    let mut r = Reader::new(v);
    let occurred_at = local_dt(fmt, &mut r, "date", "time");
    if occurred_at.is_none() && !r.errors.has("date") {
        r.errors.add("date", "La fecha es obligatoria.");
    }
    let odometer = r.non_negative("odometer").map(|o| o.round_dp(1));
    if odometer.is_none() && matches!(kind, EntryKind::Refuel | EntryKind::Reading | EntryKind::Route) && !r.errors.has("odometer") {
        r.errors.add("odometer", "Falta el odómetro.");
    }
    let member_id = match ctx.own_scope() {
        Some(own) => Some(own),
        None => r.uuid("member").filter(|id| lk.drivers.iter().any(|d| d.id == *id)),
    };
    let place_kind = if kind == EntryKind::Refuel { CatalogKind::GasStation } else { CatalogKind::Place };
    let place_raw = r.uuid("place");
    let place_id = lk.check(place_raw, place_kind);
    let reason_raw = r.uuid("reason");
    let reason_id = lk.check(reason_raw, CatalogKind::Reason);
    let payment_raw = r.uuid("payment");
    let payment_method_id = lk.check(payment_raw, CatalogKind::PaymentMethod);
    let notes = v.text("notes");
    let discount = r.non_negative("discount").unwrap_or(Decimal::ZERO);

    let mut input = EntryInput {
        vehicle_id: vehicle.id,
        kind,
        occurred_at: occurred_at.unwrap_or_else(Utc::now),
        odometer,
        title: None,
        amount: Decimal::ZERO,
        discount: Decimal::ZERO,
        member_id,
        place_id: None,
        reason_id: None,
        payment_method_id: None,
        income_type_id: None,
        notes,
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
    };

    match kind {
        EntryKind::Refuel => {
            input.place_id = place_id;
            input.reason_id = reason_id;
            input.payment_method_id = payment_method_id;
            input.missed_previous = v.checked("missed");
            if let Some(l) = parse_line(&mut r, lk, fmt, "", 1) {
                input.lines.push(l);
            }
            if vehicle.second_fuel().is_some() && v.checked("has2") {
                if let Some(l) = parse_line(&mut r, lk, fmt, "2", 2) {
                    input.lines.push(l);
                }
            }
            let gross: Decimal = input.lines.iter().map(|l| l.total).sum();
            if discount > gross {
                r.errors.add("discount", "El descuento no puede ser mayor que el total.");
            }
            input.discount = discount;
            input.amount = gross - discount.min(gross);
        }
        EntryKind::Expense | EntryKind::Service => {
            let type_kind = if kind == EntryKind::Service { CatalogKind::ServiceType } else { CatalogKind::ExpenseType };
            let types = v.all("item_type");
            let amounts = v.all("item_amount");
            for (i, t) in types.iter().enumerate() {
                let amount_raw = amounts.get(i).copied().unwrap_or("");
                if t.trim().is_empty() && amount_raw.trim().is_empty() {
                    continue;
                }
                let type_id = lk.check(Uuid::parse_str(t.trim()).ok(), type_kind);
                let amount = forms::parse_decimal_field(amount_raw).flatten();
                match (type_id, amount) {
                    (Some(id), Some(a)) if !a.is_sign_negative() => input.items.push((id, a)),
                    (None, _) => r.errors.add("items", "Elige el tipo en cada fila."),
                    _ => r.errors.add("items", "Escribe un valor válido en cada fila."),
                }
            }
            if input.items.is_empty() && !r.errors.has("items") {
                r.errors.add("items", "Agrega al menos un tipo con su valor.");
            }
            let gross: Decimal = input.items.iter().map(|(_, a)| *a).sum();
            if discount > gross {
                r.errors.add("discount", "El descuento no puede ser mayor que el total.");
            }
            input.discount = discount;
            input.amount = gross - discount.min(gross);
            input.place_id = place_id;
            input.payment_method_id = payment_method_id;
            if kind == EntryKind::Expense {
                input.reason_id = reason_id;
            }
            input.installments = parse_installments(&mut r, occurred_at, fmt);
        }
        EntryKind::Income => {
            let amount = r.non_negative("amount");
            match amount {
                Some(a) if a > Decimal::ZERO => input.amount = a,
                _ => {
                    if !r.errors.has("amount") {
                        r.errors.add("amount", "Escribe el valor del ingreso.");
                    }
                }
            }
            let it = r.uuid("income_type");
            input.income_type_id = lk.check(it, CatalogKind::IncomeType);
            input.payment_method_id = payment_method_id;
            input.installments = parse_installments(&mut r, occurred_at, fmt);
        }
        EntryKind::Reading => {}
        EntryKind::Route => {
            let o = r.uuid("origin");
            input.origin_id = lk.check(o, CatalogKind::Place);
            let d = r.uuid("destination");
            input.destination_id = lk.check(d, CatalogKind::Place);
            input.reason_id = reason_id;
            input.end_odometer = r.non_negative("end_odometer").map(|o| o.round_dp(1));
            if v.has("end_date") {
                input.ended_at = local_dt(fmt, &mut r, "end_date", "end_time");
            }
            if let (Some(start), Some(end)) = (odometer, input.end_odometer) {
                if end < start {
                    r.errors.add("end_odometer", "Debe ser mayor o igual al odómetro inicial.");
                }
            }
            if let (Some(start), Some(end)) = (occurred_at, input.ended_at) {
                if end < start {
                    r.errors.add("end_date", "La llegada no puede ser antes de la salida.");
                }
            }
            if input.end_odometer.is_some() && input.ended_at.is_none() {
                input.ended_at = occurred_at;
            }
            let places = v.all("stop_place");
            let odos = v.all("stop_odo");
            for (i, p) in places.iter().enumerate() {
                let odo_raw = odos.get(i).copied().unwrap_or("");
                if p.trim().is_empty() && odo_raw.trim().is_empty() {
                    continue;
                }
                let place = lk.check(Uuid::parse_str(p.trim()).ok(), CatalogKind::Place);
                let odo = forms::parse_decimal_field(odo_raw).flatten();
                input.stops.push(StopInput { place_id: place, odometer: odo.map(|o| o.round_dp(1)) });
            }
            input.rate_per_distance = r.non_negative("rate");
            let distance = match (odometer, input.end_odometer) {
                (Some(a), Some(b)) => Some(b - a),
                _ => None,
            };
            let manual = r.non_negative("amount");
            input.amount = match (manual, input.rate_per_distance, distance) {
                (Some(a), _, _) => a,
                (None, Some(rate), Some(dist)) => (rate * dist).round_dp(2),
                _ => Decimal::ZERO,
            };
            input.is_freight = v.checked("freight");
            if input.is_freight {
                input.cargo_type = v.text("cargo_type").filter(|c| CARGO_TYPES.iter().any(|(k, _)| k == c));
                input.contractor = v.text("contractor");
                input.cargo_quantity = r.non_negative("cargo_qty");
                input.cargo_unit = v.text("cargo_unit").filter(|c| CARGO_UNITS.iter().any(|(k, _)| k == c));
                input.cargo_weight_kg = r.non_negative("cargo_weight");
                input.cargo_volume_m3 = r.non_negative("cargo_volume");
                input.installments = parse_installments(&mut r, input.ended_at.or(occurred_at), fmt);
            }
        }
        EntryKind::Checklist => {
            let fid = r.uuid("form");
            let f = fid.and_then(|id| lk.forms.iter().find(|f| f.id == id));
            match f {
                None => r.errors.add("form", "Elige un formulario."),
                Some(f) => {
                    input.form_id = Some(f.id);
                    input.form_snapshot = Some(f.questions.0.clone());
                }
            }
        }
    }
    Parsed { input, errors: r.finish() }
}

fn checklist_answers(questions: &[Question], v: &FormValues) -> Answers {
    let mut a = Answers::new();
    for q in questions {
        let vals: Vec<String> = v
            .all(&format!("q_{}", q.id))
            .into_iter()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if !vals.is_empty() {
            a.insert(q.id.clone(), vals);
        }
    }
    a
}

fn naive_to_local(fmt: &Fmt, t: NaiveDateTime) -> String {
    fmt.datetime(&DateTime::<Utc>::from_naive_utc_and_offset(t, Utc))
}

pub fn odometer_message(fmt: &Fmt, unit: DistanceUnit, err: &odometer::OdometerError) -> String {
    let u = unit.label();
    let mut msg = match &err.problem {
        OdometerProblem::TooLow { min, min_at, .. } => format!(
            "Debe ser al menos {} {u}, porque el {} se registró ese valor.",
            fmt.odo_f(min),
            naive_to_local(fmt, *min_at)
        ),
        OdometerProblem::TooHigh { max, max_at, .. } => format!(
            "Debe ser como máximo {} {u}, porque el {} se registró ese valor.",
            fmt.odo_f(max),
            naive_to_local(fmt, *max_at)
        ),
    };
    if let Some((from, to)) = err.date_window {
        let part = match (from, to) {
            (Some(a), Some(b)) if a == b => format!(" Con este valor, la fecha debería ser {}.", naive_to_local(fmt, a)),
            (Some(a), Some(b)) => format!(" Con este valor, la fecha debería estar entre el {} y el {}.", naive_to_local(fmt, a), naive_to_local(fmt, b)),
            (Some(a), None) => format!(" Con este valor, la fecha debería ser posterior al {}.", naive_to_local(fmt, a)),
            (None, Some(b)) => format!(" Con este valor, la fecha debería ser anterior al {}.", naive_to_local(fmt, b)),
            (None, None) => String::new(),
        };
        msg.push_str(&part);
    }
    msg
}

fn check_uploads(uploads: &[Upload], errors: &mut FormErrors) {
    for u in uploads {
        let ct = effective_type(u);
        if !attachment::ALLOWED.contains(&ct.as_str()) {
            errors.add("files", format!("«{}» no es un tipo de archivo permitido (imágenes, PDF o texto).", u.file_name));
        } else if u.bytes.len() > attachment::MAX_FILE_BYTES {
            errors.add("files", format!("«{}» pesa más de 10 MB.", u.file_name));
        }
    }
}

fn effective_type(u: &Upload) -> String {
    if u.content_type != "application/octet-stream" && !u.content_type.is_empty() {
        return u.content_type.clone();
    }
    let ext = u.file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "csv" => "text/csv",
        _ => "application/octet-stream",
    }
    .to_string()
}

fn safe_name(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let cleaned: String = base.chars().filter(|c| !c.is_control() && *c != '"').take(120).collect();
    if cleaned.trim().is_empty() { "archivo".into() } else { cleaned }
}

/// Guarda los archivos en disco y en la base. Devuelve las rutas escritas.
async fn store_uploads(
    state: &AppState,
    tx: &mut sqlx::PgConnection,
    ctx: &Ctx,
    entry_id: Uuid,
    uploads: Vec<Upload>,
) -> AppResult<Vec<std::path::PathBuf>> {
    if uploads.is_empty() {
        return Ok(vec![]);
    }
    let used = attachment::used_bytes(&mut *tx).await?;
    let incoming: i64 = uploads.iter().map(|u| u.bytes.len() as i64).sum();
    if used + incoming > ctx.account.storage_quota_bytes {
        return Err(AppError::BadRequest(format!(
            "no hay espacio suficiente: usas {} de {}",
            ctx.fmt.bytes(&used),
            ctx.fmt.bytes(&ctx.account.storage_quota_bytes)
        )));
    }
    let dir = state.config.upload_dir.join(ctx.account.id.to_string());
    tokio::fs::create_dir_all(&dir).await.map_err(anyhow::Error::from)?;
    let mut written = Vec::new();
    for u in uploads {
        let ct = effective_type(&u);
        let ext = u.file_name.rsplit_once('.').map(|(_, e)| e.to_lowercase()).filter(|e| e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric())).unwrap_or_else(|| "bin".into());
        let file_id = Uuid::now_v7();
        let key = format!("{}/{file_id}.{ext}", ctx.account.id);
        let path = state.config.upload_dir.join(&key);
        tokio::fs::write(&path, &u.bytes).await.map_err(anyhow::Error::from)?;
        written.push(path);
        attachment::insert(&mut *tx, ctx.account.id, entry_id, &safe_name(&u.file_name), &ct, u.bytes.len() as i64, &key, ctx.member.id).await?;
    }
    Ok(written)
}

pub async fn remove_files(state: &AppState, keys: &[String]) {
    for k in keys {
        if k.contains("..") {
            continue;
        }
        let _ = tokio::fs::remove_file(state.config.upload_dir.join(k)).await;
    }
}

/// Crea o actualiza un registro. `existing` es el registro al editar.
async fn save_entry(
    state: AppState,
    ctx: Ctx,
    jar: CookieJar,
    kind: EntryKind,
    existing: Option<Entry>,
    mp: Multipart,
) -> AppResult<Response> {
    let (v, uploads) = forms::read_multipart(mp).await?;
    let Some(vehicle) = vehicle_from(&ctx, v.get("vehicle")) else {
        let mut errors = FormErrors::default();
        errors.add("vehicle", "Elige un vehículo.");
        return form_page(&state, ctx, kind, existing.as_ref(), v, errors, vec![]).await;
    };
    let exclude = existing.as_ref().map(|e| e.row.id);
    let mut tx = ctx.tx(&state.db).await?;
    let lk = Lookups::load(&mut tx, &ctx).await?;
    let Parsed { mut input, mut errors } = parse(&ctx, kind, &v, &lk, &vehicle);
    check_uploads(&uploads, &mut errors);
    let mut warnings = Vec::new();
    let unit = vehicle.unit();

    if !vehicle.active && existing.as_ref().map(|e| e.row.vehicle_id != vehicle.id).unwrap_or(true) {
        errors.add("vehicle", "Este vehículo está inactivo. Actívalo para registrar.");
    }

    // Checklist: preguntas obligatorias y respuestas.
    if kind == EntryKind::Checklist {
        let questions = existing
            .as_ref()
            .filter(|e| e.row.form_id == input.form_id)
            .and_then(|e| e.row.form_snapshot.as_ref().map(|s| s.0.clone()))
            .or_else(|| input.form_snapshot.clone())
            .unwrap_or_default();
        let answers = checklist_answers(&questions, &v);
        for qid in checklist::missing_required(&questions, &answers) {
            errors.add(&format!("q_{qid}"), "Responde esta pregunta.");
            errors.add("questions", "Responde las preguntas obligatorias.");
        }
        input.form_snapshot = Some(questions);
        input.answers = Some(answers);
    }

    // Odómetro: coherente con las demás lecturas del vehículo.
    if errors.is_empty() {
        let readings = entry::readings(&mut tx, vehicle.id, exclude).await?;
        let at = input.occurred_at.naive_utc();
        if let Some(o) = input.odometer.and_then(|d| d.to_f64()) {
            if let Err(e) = odometer::validate(&readings, at, o) {
                errors.add("odometer", odometer_message(&ctx.fmt, unit, &e));
            } else {
                let prev = readings.iter().filter(|r| r.at <= at).map(|r| r.odometer).max_by(f64::total_cmp);
                if let Some(p) = prev {
                    if odometer::is_suspicious_jump(p, o, unit == DistanceUnit::H) {
                        warnings.push(format!(
                            "El odómetro ({} {}) es mucho mayor que el anterior ({} {}). ¿Escribiste un dígito de más?",
                            ctx.fmt.odo_f(&o),
                            unit.label(),
                            ctx.fmt.odo_f(&p),
                            unit.label()
                        ));
                    }
                }
            }
        }
        if let (Some(end), Some(end_at)) = (input.end_odometer.and_then(|d| d.to_f64()), input.ended_at) {
            if let Err(e) = odometer::validate(&readings, end_at.naive_utc(), end) {
                errors.add("end_odometer", odometer_message(&ctx.fmt, unit, &e));
            }
        }
        if kind == EntryKind::Refuel {
            if let Some(o) = input.odometer {
                if entry::refuel_at_odometer(&mut tx, vehicle.id, o, exclude).await? {
                    errors.add("odometer", "Ya hay un repostaje con este mismo odómetro.");
                }
            }
            for l in &input.lines {
                if let Some((price, total)) = entry::last_fuel_price(&mut tx, vehicle.id, l.fuel_id, exclude).await? {
                    let sym = ctx.fmt.quantity_unit(lk.by_id.get(&l.fuel_id).map(|f| f.fuel()).unwrap_or(FuelKind::Liquid)).symbol();
                    if odometer::is_suspicious_price(price.to_f64().unwrap_or(0.0), l.unit_price.to_f64().unwrap_or(0.0)) {
                        warnings.push(format!(
                            "El precio por {sym} ({}) es más del doble que el último ({}).",
                            ctx.fmt.unit_price(&l.unit_price),
                            ctx.fmt.unit_price(&price)
                        ));
                    } else if odometer::is_suspicious_price(total.to_f64().unwrap_or(0.0), l.total.to_f64().unwrap_or(0.0)) {
                        warnings.push(format!(
                            "El total ({}) es más del doble que el del último repostaje ({}).",
                            ctx.fmt.money(&l.total),
                            ctx.fmt.money(&total)
                        ));
                    }
                }
            }
        }
        if kind == EntryKind::Route && input.end_odometer.is_none() {
            if entry::open_route(&mut tx, vehicle.id, exclude).await?.is_some() {
                errors.add("end_odometer", "Este vehículo ya tiene una ruta en curso. Termínala antes de iniciar otra.");
            }
        }
    }

    if errors.any() || (!warnings.is_empty() && !v.checked("confirm")) {
        tx.rollback().await?;
        if !uploads.is_empty() && errors.is_empty() {
            warnings.push("Vuelve a elegir los archivos adjuntos antes de continuar.".into());
        }
        return form_page(&state, ctx, kind, existing.as_ref(), v, errors, warnings).await;
    }

    let target = exclude.map_or_else(|| Target::New(Uuid::now_v7()), Target::Existing);
    let id = entry::save(&mut tx, ctx.account.id, target, ctx.member.id, &input).await?;
    let written = match store_uploads(&state, &mut tx, &ctx, id, uploads).await {
        Ok(w) => w,
        Err(e) => {
            tx.rollback().await?;
            return Err(e);
        }
    };
    let mut fulfilled = 0;
    if existing.is_none() && matches!(kind, EntryKind::Expense | EntryKind::Service) {
        let types: Vec<Uuid> = input.items.iter().map(|(t, _)| *t).collect();
        fulfilled = reminder::fulfil(
            &mut tx,
            vehicle.id,
            kind.as_str(),
            &types,
            input.odometer,
            ctx.fmt.local_date(&input.occurred_at),
        )
        .await?;
    }
    if let Err(e) = tx.commit().await {
        for p in written {
            let _ = tokio::fs::remove_file(p).await;
        }
        return Err(e.into());
    }
    let mut msg = if existing.is_some() { format!("{} {}.", kind.label(), kind.agree("actualizado")) } else { format!("{} {}.", kind.label(), kind.agree("registrado")) };
    if fulfilled > 0 {
        msg.push_str(" Se actualizó el recordatorio de este tipo.");
    }
    let to = if v.has("next") && v.get("next").starts_with('/') && !v.get("next").starts_with("//") {
        v.get("next").to_string()
    } else {
        "/history".to_string()
    };
    Ok(done(jar, &msg, &to).into_response())
}

pub async fn create(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(kind): Path<String>,
    mp: Multipart,
) -> AppResult<Response> {
    let kind = EntryKind::parse(&kind).ok_or(AppError::NotFound)?;
    ctx.require(kind.module(), Action::Create)?;
    save_entry(state, ctx, jar, kind, None, mp).await
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    mp: Multipart,
) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    tx.commit().await?;
    check_visible(&ctx, &e)?;
    ctx.require(e.kind().module(), Action::Edit)?;
    let kind = e.kind();
    save_entry(state, ctx, jar, kind, Some(e), mp).await
}

pub async fn delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(&ctx, &e)?;
    ctx.require(e.kind().module(), Action::Delete)?;
    let keys = attachment::storage_keys_for_entry(&mut tx, id).await?;
    entry::delete(&mut tx, id).await?;
    tx.commit().await?;
    remove_files(&state, &keys).await;
    Ok(done(jar, &format!("{} {}.", e.kind().label(), e.kind().agree("borrado")), "/history").into_response())
}

// ---------------------------------------------------------------------------
// Detalle
// ---------------------------------------------------------------------------

pub struct Detail {
    pub label: String,
    pub value: String,
}

fn d(label: &str, value: impl Into<String>) -> Detail {
    Detail { label: label.to_string(), value: value.into() }
}

pub struct AnswerView {
    pub question: String,
    pub answer: String,
    pub changed: bool,
}

pub struct InstallmentView {
    pub number: i32,
    pub date: String,
    pub amount: String,
    pub past: bool,
}

#[derive(Template)]
#[template(path = "entries/show.html")]
struct ShowPage {
    ctx: Ctx,
    nav: &'static str,
    id: String,
    kind: &'static str,
    kind_label: &'static str,
    title: String,
    amount: String,
    amount_class: &'static str,
    when: String,
    vehicle: String,
    details: Vec<Detail>,
    items: Vec<Detail>,
    lines: Vec<Vec<Detail>>,
    stops: Vec<Detail>,
    installments: Vec<InstallmentView>,
    answers: Vec<AnswerView>,
    files: Vec<FileView>,
    insight: Option<InsightView>,
    notes: String,
    can_edit: bool,
    can_delete: bool,
}

pub async fn show(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(&ctx, &e)?;
    let kind = e.kind();
    ctx.require(kind.module(), Action::View)?;
    let veh = ctx.vehicle(e.row.vehicle_id)?.clone();
    let unit = veh.unit();
    let fmt = &ctx.fmt;
    let r = &e.row;

    let mut details = Vec::new();
    if let Some(o) = r.odometer {
        details.push(d(if kind == EntryKind::Route { "Odómetro inicial" } else { unit.meter_name() }, format!("{} {}", fmt.odo(&o), unit.label())));
    }
    let mut insight = None;
    match kind {
        EntryKind::Refuel => {
            if let Some(p) = &r.place_name {
                details.push(d("Gasolinera", p.clone()));
            }
            if r.missed_previous {
                details.push(d("Repostaje anterior", "No se registró (el consumo se reinicia)"));
            }
            let refuels = entry::list(
                &mut tx,
                &entry::Filter { vehicle_ids: vec![veh.id], kinds: Some(vec!["refuel".into()]), ascending: true, ..Default::default() },
            )
            .await?;
            let refs: Vec<&Entry> = refuels.iter().collect();
            let cycles = stats::cycles_for_vehicle(&refs, unit, fmt);
            insight = views::refuel_insights(&ctx, &cycles, unit).remove(&e.row.id);
        }
        EntryKind::Expense | EntryKind::Service => {
            if let Some(p) = &r.place_name {
                details.push(d("Lugar", p.clone()));
            }
        }
        EntryKind::Income => {
            if let Some(t) = &r.income_type_name {
                details.push(d("Tipo de ingreso", t.clone()));
            }
        }
        EntryKind::Route => {
            details.push(d("Origen", r.origin_name.clone().unwrap_or_else(|| "—".into())));
            details.push(d("Destino", r.destination_name.clone().unwrap_or_else(|| "—".into())));
            match (r.ended_at, r.end_odometer) {
                (_, None) => details.push(d("Estado", "En curso")),
                (end, Some(o)) => {
                    details.push(d("Odómetro final", format!("{} {}", fmt.odo(&o), unit.label())));
                    if let Some(dist) = e.route_distance() {
                        details.push(d("Distancia", format!("{} {}", fmt.odo(&dist), unit.label())));
                    }
                    if let Some(t) = end {
                        details.push(d("Llegada", fmt.datetime(&t)));
                        let mins = (t - r.occurred_at).num_minutes();
                        if mins > 0 {
                            details.push(d("Duración", format!("{} h {} min", mins / 60, mins % 60)));
                        }
                    }
                }
            }
            if let Some(rate) = r.rate_per_distance {
                details.push(d(&format!("Valor por {}", unit.label()), fmt.unit_price(&rate)));
            }
            if r.is_freight {
                details.push(d("Flete", "Sí"));
                if let Some(c) = &r.cargo_type {
                    details.push(d("Tipo de carga", cargo_type_label(c).to_string()));
                }
                if let Some(c) = &r.contractor {
                    details.push(d("Contratante", c.clone()));
                }
                if let Some(q) = r.cargo_quantity {
                    details.push(d("Cantidad", format!("{} {}", fmt.qty(&q), r.cargo_unit.as_deref().map(cargo_unit_label).unwrap_or(""))));
                }
                if let Some(w) = r.cargo_weight_kg {
                    details.push(d("Peso", format!("{} kg", fmt.qty(&w))));
                }
                if let Some(vv) = r.cargo_volume_m3 {
                    details.push(d("Volumen", format!("{} m³", fmt.qty(&vv))));
                }
            } else if !r.amount.is_zero() {
                details.push(d("Tipo de valor", "Reembolso (no cuenta como ingreso)"));
            }
        }
        _ => {}
    }
    if let Some(m) = &r.member_name {
        details.push(d("Conductor", m.clone()));
    }
    if let Some(x) = &r.reason_name {
        details.push(d("Motivo", x.clone()));
    }
    if let Some(x) = &r.payment_name {
        details.push(d("Método de pago", x.clone()));
    }
    if !r.discount.is_zero() {
        details.push(d("Descuento", fmt.money(&r.discount)));
    }

    let items = e.items.iter().map(|i| d(&i.type_name, fmt.money(&i.amount))).collect();
    let lines = e
        .lines
        .iter()
        .map(|l| {
            let sym = l.unit().symbol();
            let mut out = vec![
                d("Combustible", l.fuel_name.clone()),
                d("Cantidad", format!("{} {sym}", fmt.qty(&l.quantity))),
                d(&format!("Precio por {sym}"), fmt.unit_price(&l.unit_price)),
                d("Total", fmt.money(&l.total)),
                d("Tanque lleno", if l.full_tank { "Sí" } else { "No (parcial)" }),
            ];
            if let (Some(a), Some(b)) = (l.battery_start_pct, l.battery_end_pct) {
                out.push(d("Batería", format!("{}% → {}%", a.normalize(), b.normalize())));
            }
            if let Some(m) = l.duration_minutes {
                out.push(d("Duración de la carga", format!("{m} min")));
            }
            out
        })
        .collect();
    let stops = e
        .stops
        .iter()
        .map(|s| {
            d(
                s.place_name.as_deref().unwrap_or("Parada"),
                s.odometer.map(|o| format!("{} {}", fmt.odo(&o), unit.label())).unwrap_or_default(),
            )
        })
        .collect();
    let today = fmt.today();
    let installments = e
        .installments
        .iter()
        .map(|i| InstallmentView { number: i.number, date: fmt.date(&i.due_date), amount: fmt.money(&i.amount), past: i.due_date <= today })
        .collect();

    let mut answers = Vec::new();
    if let (Some(q), Some(a)) = (&r.form_snapshot, &r.answers) {
        let previous = match r.form_id {
            Some(fid) => entry::previous_answers(&mut tx, veh.id, fid, r.occurred_at, Some(r.id)).await?,
            None => None,
        };
        let changed = previous.as_ref().map(|p| checklist::changed(&q.0, p, &a.0)).unwrap_or_default();
        for question in &q.0 {
            answers.push(AnswerView {
                question: question.label.clone(),
                answer: a.0.get(&question.id).map(|v| v.join(", ")).unwrap_or_else(|| "—".into()),
                changed: changed.contains(&question.id),
            });
        }
    }
    let files: Vec<FileView> = attachment::for_entry(&mut tx, id)
        .await?
        .into_iter()
        .map(|a: AttachmentRow| FileView { id: a.id.to_string(), size: fmt.bytes(&a.size_bytes), is_image: a.is_image(), name: a.file_name })
        .collect();
    tx.commit().await?;

    let (amount, amount_class) = match kind {
        EntryKind::Income => (fmt.money_signed(&r.amount), "pos"),
        EntryKind::Route if r.is_freight => (fmt.money_signed(&r.amount), "pos"),
        EntryKind::Route if !r.amount.is_zero() => (fmt.money(&r.amount), "muted"),
        EntryKind::Reading | EntryKind::Checklist | EntryKind::Route => (String::new(), ""),
        _ => (fmt.money(&r.amount), "neg"),
    };
    let page = ShowPage {
        nav: "history",
        id: id.to_string(),
        kind: kind.as_str(),
        kind_label: kind.label(),
        title: e.headline(),
        amount,
        amount_class,
        when: fmt.datetime(&r.occurred_at),
        vehicle: veh.display(),
        details,
        items,
        lines,
        stops,
        installments,
        answers,
        files,
        insight,
        notes: r.notes.clone().unwrap_or_default(),
        can_edit: ctx.can(kind.module(), Action::Edit),
        can_delete: ctx.can(kind.module(), Action::Delete),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

// ---------------------------------------------------------------------------
// Adjuntos
// ---------------------------------------------------------------------------

pub async fn upload(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    mp: Multipart,
) -> AppResult<Response> {
    add_files(&state, &ctx, id, mp).await?;
    Ok(done(jar, "Archivos agregados.", &format!("/entries/{id}")).into_response())
}

/// Agrega a un registro los archivos de un formulario.
pub async fn add_files(state: &AppState, ctx: &Ctx, id: Uuid, mp: Multipart) -> AppResult<()> {
    let (_, uploads) = forms::read_multipart(mp).await?;
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    check_visible(ctx, &e)?;
    ctx.require(e.kind().module(), Action::Edit)?;
    let mut errors = FormErrors::default();
    check_uploads(&uploads, &mut errors);
    if let Some(msg) = errors.fields.values().next() {
        return Err(AppError::BadRequest(msg.trim_end_matches('.').to_string()));
    }
    let written = store_uploads(state, &mut tx, ctx, id, uploads).await?;
    if let Err(err) = tx.commit().await {
        for p in written {
            let _ = tokio::fs::remove_file(p).await;
        }
        return Err(err.into());
    }
    Ok(())
}

async fn visible_attachment(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<(AttachmentRow, Entry)> {
    let mut tx = ctx.tx(&state.db).await?;
    let a = attachment::get(&mut tx, id).await?;
    let e = entry::get(&mut tx, a.entry_id).await?;
    tx.commit().await?;
    check_visible(ctx, &e)?;
    ctx.require(e.kind().module(), Action::View)?;
    Ok((a, e))
}

pub async fn download(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    let (a, _) = visible_attachment(&state, &ctx, id).await?;
    if a.storage_key.contains("..") {
        return Err(AppError::NotFound);
    }
    let bytes = tokio::fs::read(state.config.upload_dir.join(&a.storage_key)).await.map_err(|_| AppError::NotFound)?;
    let inline = a.is_image() || a.content_type == "application/pdf";
    let disposition = format!(
        "{}; filename=\"{}\"",
        if inline { "inline" } else { "attachment" },
        a.file_name.replace(|c: char| !c.is_ascii() || c == '"', "_")
    );
    Ok((
        [
            (header::CONTENT_TYPE, a.content_type.clone()),
            (header::CONTENT_DISPOSITION, disposition),
            (header::CACHE_CONTROL, "private, no-cache".to_string()),
        ],
        bytes,
    )
        .into_response())
}

pub async fn delete_attachment(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
) -> AppResult<Response> {
    let entry_id = remove_file(&state, &ctx, id).await?;
    Ok(done(jar, "Archivo borrado.", &format!("/entries/{entry_id}")).into_response())
}

/// Borra un adjunto y devuelve el registro al que pertenecía.
pub async fn remove_file(state: &AppState, ctx: &Ctx, id: Uuid) -> AppResult<Uuid> {
    let (a, e) = visible_attachment(state, ctx, id).await?;
    ctx.require(e.kind().module(), Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    attachment::delete(&mut tx, id).await?;
    tx.commit().await?;
    remove_files(state, &[a.storage_key]).await;
    Ok(e.row.id)
}
