//! Informes: general, repostajes, gastos, ingresos, servicios, rutas, lecturas,
//! checklist y recordatorios, con filtros, gráficas, tablas y CSV.

use std::collections::{BTreeMap, HashMap};

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use chrono::{Datelike, NaiveDate, NaiveTime};
use mantalia_core::checklist;
use mantalia_core::format;
use mantalia_core::period::{self, Preset};
use mantalia_core::permissions::{Action, Module};
use mantalia_core::units::DistanceUnit;
use rust_decimal::prelude::*;
use serde::Serialize;
use uuid::Uuid;

use super::history::{csv_response, url_escape};
use super::render;
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::fmt::Fmt;
use crate::forms::FormValues;
use crate::models::catalog::{self, CatalogKind};
use crate::models::entry::{self, Entry, EntryKind, Filter, Flow};
use crate::models::{reminder, vehicle};
use crate::stats::{self, CycleView, Money, Point};
use crate::views::{self, Opt};
use crate::AppState;

// ---------------------------------------------------------------------------
// Piezas de un informe
// ---------------------------------------------------------------------------

pub struct Card {
    pub label: String,
    pub value: String,
    pub hint: String,
}

fn card(label: &str, value: impl Into<String>, hint: impl Into<String>) -> Card {
    Card { label: label.to_string(), value: value.into(), hint: hint.into() }
}

pub struct Cell {
    pub text: String,
    pub num: bool,
}

fn t(s: impl Into<String>) -> Cell {
    Cell { text: s.into(), num: false }
}

fn n(s: impl Into<String>) -> Cell {
    Cell { text: s.into(), num: true }
}

pub struct Table {
    pub title: String,
    pub headers: Vec<Cell>,
    pub rows: Vec<Vec<Cell>>,
}

impl Table {
    fn new(title: &str, headers: &[(&str, bool)]) -> Self {
        Table {
            title: title.to_string(),
            headers: headers.iter().map(|(h, num)| Cell { text: h.to_string(), num: *num }).collect(),
            rows: vec![],
        }
    }
}

/// Serie de una gráfica: `slot` es la posición fija en la paleta categórica.
#[derive(Serialize)]
pub struct Series {
    name: String,
    slot: u8,
    data: Vec<Option<f64>>,
    line: bool,
}

#[derive(Serialize)]
pub struct ChartData {
    kind: &'static str,
    stacked: bool,
    money: bool,
    unit: String,
    decimals: u32,
    labels: Vec<String>,
    /// Fechas ISO de cada punto (gráficas de línea): el eje respeta la separación real.
    dates: Vec<String>,
    series: Vec<Series>,
}

pub struct ChartSpec {
    pub id: String,
    pub title: String,
    pub subtitle: String,
    pub json: String,
    pub table: Table,
}

/// Parte de la barra segmentada (reparto de costos).
pub struct SplitPart {
    pub label: String,
    pub value: String,
    pub pct: f64,
    pub pct_text: String,
    pub slot: u8,
}

// Posiciones fijas de color por tipo de dato (la paleta asigna en este orden).
const SLOT_REFUEL: u8 = 1;
const SLOT_EXPENSE: u8 = 2;
const SLOT_SERVICE: u8 = 3;
const SLOT_INCOME: u8 = 4;

#[derive(Default)]
struct Report {
    cards: Vec<Card>,
    split: Vec<SplitPart>,
    charts: Vec<ChartSpec>,
    tables: Vec<Table>,
    note: String,
}

impl Report {
    #[allow(clippy::too_many_arguments)]
    fn chart(&mut self, id: &str, title: &str, subtitle: &str, data: ChartData, fmt: &Fmt, first_header: &str) {
        let mut table = Table::new(title, &[(first_header, false)]);
        for s in &data.series {
            table.headers.push(Cell { text: s.name.clone(), num: true });
        }
        for (i, label) in data.labels.iter().enumerate() {
            let mut row = vec![t(label.clone())];
            for s in &data.series {
                let v = s.data.get(i).copied().flatten();
                row.push(n(match v {
                    Some(x) if data.money => fmt.money_f(&x),
                    Some(x) => {
                        let num = fmt.dec(&x, data.decimals);
                        if data.unit.is_empty() { num } else { format!("{num} {}", data.unit) }
                    }
                    None => "—".into(),
                }));
            }
            table.rows.push(row);
        }
        let json = serde_json::to_string(&data).unwrap_or_else(|_| "{}".into());
        self.charts.push(ChartSpec { id: id.to_string(), title: title.to_string(), subtitle: subtitle.to_string(), json, table });
    }
}

// ---------------------------------------------------------------------------
// Filtros
// ---------------------------------------------------------------------------

const TABS: [(&str, &str); 9] = [
    ("general", "General"),
    ("refuel", "Repostajes"),
    ("expense", "Gastos"),
    ("service", "Servicios"),
    ("income", "Ingresos"),
    ("route", "Rutas"),
    ("reading", "Lecturas"),
    ("checklist", "Checklist"),
    ("reminder", "Recordatorios"),
];

fn tab_module(tab: &str) -> Option<Module> {
    match tab {
        "general" => Some(Module::Report),
        "reminder" => Some(Module::Reminder),
        other => EntryKind::parse(other).map(|k| k.module()),
    }
}

struct Params {
    vehicle_ids: Vec<Uuid>,
    scope: String,
    picked: Vec<Uuid>,
    preset: Preset,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    member: Option<Uuid>,
    reason: Option<Uuid>,
    place: Option<Uuid>,
    group: &'static str,
    view: &'static str,
}

impl Params {
    fn parse(ctx: &Ctx, v: &FormValues) -> Self {
        let today = ctx.fmt.today();
        let picked: Vec<Uuid> = v
            .all("vehicle")
            .iter()
            .filter_map(|s| Uuid::parse_str(s).ok())
            .filter(|id| ctx.vehicles.iter().any(|x| x.id == *id))
            .collect();
        let scope = v.get("scope").to_string();
        let vehicle_ids = if !picked.is_empty() {
            picked.clone()
        } else {
            match scope.as_str() {
                "all" => ctx.vehicle_ids(),
                "active" => ctx.vehicles.iter().filter(|x| x.active).map(|x| x.id).collect(),
                "inactive" => ctx.vehicles.iter().filter(|x| !x.active).map(|x| x.id).collect(),
                _ => ctx.selected_ids(),
            }
        };
        let preset = Preset::parse(v.get("period")).unwrap_or(Preset::CurrentMonth);
        let (from, to) = match preset {
            Preset::Custom => {
                let p = |k: &str| crate::forms::parse_date(v.get(k));
                (p("from"), p("to"))
            }
            other => other.range(today),
        };
        let uuid = |k: &str| Uuid::parse_str(v.get(k)).ok();
        Params {
            vehicle_ids,
            scope,
            picked,
            preset,
            from,
            to,
            member: if ctx.own_scope().is_some() { None } else { uuid("member") },
            reason: uuid("reason"),
            place: uuid("place"),
            group: match v.get("group") {
                "all" => "all",
                "vehicle" => "vehicle",
                _ => "month",
            },
            view: if v.is("view", "data") { "data" } else { "charts" },
        }
    }

    fn query(&self) -> String {
        let mut parts = vec![format!("period={}", self.preset.as_str())];
        if self.preset == Preset::Custom {
            if let Some(f) = self.from {
                parts.push(format!("from={f}"));
            }
            if let Some(t) = self.to {
                parts.push(format!("to={t}"));
            }
        }
        if !self.scope.is_empty() {
            parts.push(format!("scope={}", url_escape(&self.scope)));
        }
        for id in &self.picked {
            parts.push(format!("vehicle={id}"));
        }
        for (k, val) in [("member", self.member), ("reason", self.reason), ("place", self.place)] {
            if let Some(id) = val {
                parts.push(format!("{k}={id}"));
            }
        }
        parts.push(format!("group={}", self.group));
        parts.push(format!("view={}", self.view));
        parts.join("&")
    }
}

// ---------------------------------------------------------------------------
// Datos comunes
// ---------------------------------------------------------------------------

struct Data {
    entries: Vec<Entry>,
    flows: Vec<Flow>,
    points: HashMap<Uuid, Vec<Point>>,
    /// Primer y último día del periodo (para promedios diarios y meses).
    start: NaiveDate,
    end: NaiveDate,
    days: i64,
    months: Vec<(i32, u32)>,
    unit: DistanceUnit,
    mixed_units: bool,
}

impl Data {
    fn distance(&self, ctx: &Ctx, from: Option<NaiveDate>, to: Option<NaiveDate>) -> f64 {
        self.points
            .iter()
            .filter(|(id, _)| ctx.vehicles.iter().find(|v| v.id == **id).map(|v| v.unit() == self.unit).unwrap_or(false))
            .map(|(_, p)| stats::distance_in(p, from, to))
            .sum()
    }
    fn distance_of(&self, vehicle: Uuid, from: Option<NaiveDate>, to: Option<NaiveDate>) -> f64 {
        self.points.get(&vehicle).map(|p| stats::distance_in(p, from, to)).unwrap_or(0.0)
    }
    fn month_range(y: i32, m: u32) -> (Option<NaiveDate>, Option<NaiveDate>) {
        let f = NaiveDate::from_ymd_opt(y, m, 1);
        (f, f.map(period::last_of_month))
    }
}

fn utc_start(fmt: &Fmt, d: NaiveDate) -> chrono::DateTime<chrono::Utc> {
    fmt.to_utc(d.and_time(NaiveTime::MIN))
}

async fn load(
    c: &mut sqlx::PgConnection,
    ctx: &Ctx,
    p: &Params,
    kinds: Option<Vec<String>>,
) -> AppResult<Data> {
    let fmt = &ctx.fmt;
    let filter = Filter {
        vehicle_ids: p.vehicle_ids.clone(),
        kinds,
        from: p.from.map(|d| utc_start(fmt, d)),
        to: p.to.and_then(|d| d.succ_opt()).map(|d| utc_start(fmt, d)),
        own_member: ctx.own_scope(),
        member_id: p.member,
        reason_id: p.reason,
        place_id: p.place,
        ascending: true,
        ..Default::default()
    };
    let entries = entry::list(&mut *c, &filter).await?;
    let flows: Vec<Flow> = entry::flows(&mut *c, &p.vehicle_ids, p.from, p.to, ctx.own_scope())
        .await?
        .into_iter()
        .filter(|f| p.member.map(|m| f.member_id == Some(m)).unwrap_or(true))
        .filter(|f| p.reason.map(|m| f.reason_id == Some(m)).unwrap_or(true))
        .filter(|f| p.place.map(|m| f.place_id == Some(m)).unwrap_or(true))
        .collect();
    let points = stats::points_from_rows(&entry::odometer_points(&mut *c, &p.vehicle_ids).await?, fmt);
    let today = fmt.today();
    let first_data = entries
        .first()
        .map(|e| fmt.local_date(&e.row.occurred_at))
        .into_iter()
        .chain(flows.first().map(|f| f.flow_date))
        .min();
    let start = p.from.or(first_data).unwrap_or(today);
    let end = p.to.unwrap_or(today).min(today).max(start);
    let days = (end - start).num_days() + 1;
    let months = period::months_between(start, p.to.unwrap_or(today).max(start));
    // Unidad de distancia principal (la de la mayoría de los vehículos elegidos).
    let mut counts: HashMap<DistanceUnit, usize> = HashMap::new();
    for id in &p.vehicle_ids {
        if let Some(v) = ctx.vehicles.iter().find(|v| v.id == *id) {
            *counts.entry(v.unit()).or_default() += 1;
        }
    }
    let unit = counts.iter().max_by_key(|(_, c)| **c).map(|(u, _)| *u).unwrap_or(DistanceUnit::Km);
    Ok(Data { entries, flows, points, start, end, days, months, unit, mixed_units: counts.len() > 1 })
}

fn month_labels(months: &[(i32, u32)]) -> Vec<String> {
    months.iter().map(|(y, m)| format::month_short(*y, *m)).collect()
}

fn vehicle_name(ctx: &Ctx, id: Uuid) -> String {
    ctx.vehicles.iter().find(|v| v.id == id).map(|v| v.display()).unwrap_or_default()
}

fn per(value: f64, by: f64) -> Option<f64> {
    (by > 0.0).then(|| value / by)
}

fn pct_of(part: Decimal, total: Decimal) -> f64 {
    if total.is_zero() { 0.0 } else { stats::f(part) / stats::f(total) * 100.0 }
}

// ---------------------------------------------------------------------------
// Pestañas
// ---------------------------------------------------------------------------

fn general(ctx: &Ctx, p: &Params, d: &Data) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let money = stats::money_in(&d.flows, None, None);
    let distance = d.distance(ctx, p.from, p.to);
    let u = d.unit.label();
    r.cards.push(card("Balance", fmt.money_signed(&money.balance()), "Ingresos menos costos"));
    r.cards.push(card("Costos", fmt.money(&money.cost), per(stats::f(money.cost), d.days as f64).map(|x| format!("{} por día", fmt.money_f(&x))).unwrap_or_default()));
    r.cards.push(card("Ingresos", fmt.money(&money.income), per(stats::f(money.income), d.days as f64).map(|x| format!("{} por día", fmt.money_f(&x))).unwrap_or_default()));
    r.cards.push(card("Distancia", format!("{} {u}", fmt.int(&distance)), format!("{} {u} por día", fmt.dec(&(distance / d.days as f64), 1))));
    if let Some(x) = per(stats::f(money.cost), distance) {
        r.cards.push(card(&format!("Costo por {u}"), fmt.money_f(&x), ""));
    }
    if let Some(x) = per(stats::f(money.balance()), distance).filter(|_| !money.income.is_zero()) {
        r.cards.push(card(&format!("Ganancia por {u}"), fmt.money_f(&x), ""));
    }
    for (label, value, slot) in [
        ("Repostajes", money.refuel, SLOT_REFUEL),
        ("Gastos", money.expense, SLOT_EXPENSE),
        ("Servicios", money.service, SLOT_SERVICE),
    ] {
        if !value.is_zero() {
            let pct = pct_of(value, money.cost);
            r.split.push(SplitPart { label: label.into(), value: fmt.money(&value), pct, pct_text: format!("{:.0}\u{a0}%", pct), slot });
        }
    }

    match p.group {
        "month" => {
            let by_month = stats::money_by_month(&d.flows);
            let get = |f: fn(&Money) -> Decimal| -> Vec<Option<f64>> {
                d.months.iter().map(|k| Some(by_month.get(k).map(|m| stats::f(f(m))).unwrap_or(0.0))).collect()
            };
            r.chart(
                "general-money",
                "Costos e ingresos por mes",
                "Las barras suman los costos; la línea es el ingreso (incluye fletes).",
                ChartData {
                    dates: vec![],
                    kind: "bar",
                    stacked: true,
                    money: true,
                    unit: String::new(),
                    decimals: 0,
                    labels: month_labels(&d.months),
                    series: vec![
                        Series { name: "Repostajes".into(), slot: SLOT_REFUEL, data: get(|m| m.refuel), line: false },
                        Series { name: "Gastos".into(), slot: SLOT_EXPENSE, data: get(|m| m.expense), line: false },
                        Series { name: "Servicios".into(), slot: SLOT_SERVICE, data: get(|m| m.service), line: false },
                        Series { name: "Ingresos".into(), slot: SLOT_INCOME, data: get(|m| m.income), line: true },
                    ],
                },
                fmt,
                "Mes",
            );
            let dist: Vec<Option<f64>> = d
                .months
                .iter()
                .map(|(y, m)| {
                    let (f, l) = Data::month_range(*y, *m);
                    Some(d.distance(ctx, f, l))
                })
                .collect();
            r.chart(
                "general-distance",
                "Distancia recorrida por mes",
                "",
                ChartData { dates: vec![], kind: "bar", stacked: false, money: false, unit: u.into(), decimals: 0, labels: month_labels(&d.months), series: vec![Series { name: "Distancia".into(), slot: 1, data: dist, line: false }] },
                fmt,
                "Mes",
            );
        }
        "vehicle" => r.tables.push(by_vehicle_table(ctx, p, d)),
        _ => {}
    }
    if p.vehicle_ids.len() == 1 {
        if let Some(pts) = d.points.get(&p.vehicle_ids[0]) {
            let inside: Vec<&Point> = pts
                .iter()
                .filter(|x| p.from.map(|f| x.date >= f).unwrap_or(true) && p.to.map(|t| x.date <= t).unwrap_or(true))
                .collect();
            if inside.len() > 1 {
                r.chart(
                    "general-odometer",
                    "Odómetro",
                    "",
                    ChartData {
                        kind: "line",
                        stacked: false,
                        money: false,
                        unit: u.into(),
                        decimals: 0,
                        labels: inside.iter().map(|x| fmt.date(&x.date)).collect(),
                        dates: inside.iter().map(|x| x.date.to_string()).collect(),
                        series: vec![Series { name: "Odómetro".into(), slot: 1, data: inside.iter().map(|x| Some(x.odometer)).collect(), line: true }],
                    },
                    fmt,
                    "Fecha",
                );
            }
        }
    }
    if d.mixed_units {
        r.note = format!("Las distancias solo suman los vehículos medidos en {}.", d.unit.name().to_lowercase());
    }
    r
}

fn by_vehicle_table(ctx: &Ctx, p: &Params, d: &Data) -> Table {
    let fmt = &ctx.fmt;
    let mut table = Table::new(
        "Por vehículo",
        &[("Vehículo", false), ("Costos", true), ("Ingresos", true), ("Balance", true), ("Distancia", true), ("Costo por distancia", true)],
    );
    for id in &p.vehicle_ids {
        let mut m = Money::default();
        for f in d.flows.iter().filter(|f| f.vehicle_id == *id) {
            m.add(f);
        }
        let dist = d.distance_of(*id, p.from, p.to);
        let unit = ctx.vehicles.iter().find(|v| v.id == *id).map(|v| v.unit().label()).unwrap_or("km");
        if m.cost.is_zero() && m.income.is_zero() && dist == 0.0 {
            continue;
        }
        table.rows.push(vec![
            t(vehicle_name(ctx, *id)),
            n(fmt.money(&m.cost)),
            n(fmt.money(&m.income)),
            n(fmt.money_signed(&m.balance())),
            n(format!("{} {unit}", fmt.int(&dist))),
            n(per(stats::f(m.cost), dist).map(|x| format!("{} / {unit}", fmt.money_f(&x))).unwrap_or_else(|| "—".into())),
        ]);
    }
    table
}

/// Gráfica y tabla de un monto por mes, o tabla por vehículo, según "Agrupar por".
fn amount_by_group(r: &mut Report, ctx: &Ctx, p: &Params, d: &Data, entries: &[&Entry], name: &str, slot: u8, id: &str) {
    let fmt = &ctx.fmt;
    match p.group {
        "month" => {
            let mut by: BTreeMap<(i32, u32), f64> = BTreeMap::new();
            for e in entries {
                let day = fmt.local_date(&e.row.occurred_at);
                *by.entry((day.year(), day.month())).or_default() += stats::f(e.row.amount);
            }
            r.chart(
                id,
                &format!("{name} por mes"),
                "",
                ChartData {
                    dates: vec![],
                    kind: "bar",
                    stacked: false,
                    money: true,
                    unit: String::new(),
                    decimals: 0,
                    labels: month_labels(&d.months),
                    series: vec![Series { name: name.into(), slot, data: d.months.iter().map(|k| Some(by.get(k).copied().unwrap_or(0.0))).collect(), line: false }],
                },
                fmt,
                "Mes",
            );
        }
        "vehicle" => {
            let mut table = Table::new("Por vehículo", &[("Vehículo", false), ("Registros", true), ("Total", true), ("Por distancia", true)]);
            for vid in &p.vehicle_ids {
                let list: Vec<&&Entry> = entries.iter().filter(|e| e.row.vehicle_id == *vid).collect();
                if list.is_empty() {
                    continue;
                }
                let total: Decimal = list.iter().map(|e| e.row.amount).sum();
                let dist = d.distance_of(*vid, p.from, p.to);
                let unit = ctx.vehicles.iter().find(|v| v.id == *vid).map(|v| v.unit().label()).unwrap_or("km");
                table.rows.push(vec![
                    t(vehicle_name(ctx, *vid)),
                    n(list.len().to_string()),
                    n(fmt.money(&total)),
                    n(per(stats::f(total), dist).map(|x| format!("{} / {unit}", fmt.money_f(&x))).unwrap_or_else(|| "—".into())),
                ]);
            }
            r.tables.push(table);
        }
        _ => {}
    }
}

fn refuel(ctx: &Ctx, p: &Params, d: &Data, all_refuels: &[Entry]) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let entries: Vec<&Entry> = d.entries.iter().collect();
    let total: Decimal = entries.iter().map(|e| e.row.amount).sum();
    let count = entries.len();
    let u = d.unit.label();
    let distance = d.distance(ctx, p.from, p.to);

    // Cantidad y precio del combustible principal (el más usado).
    let mut fuel_use: HashMap<Uuid, (String, String, usize, Decimal, Decimal)> = HashMap::new();
    for e in &entries {
        for l in &e.lines {
            let x = fuel_use.entry(l.fuel_id).or_insert_with(|| (l.fuel_name.clone(), l.unit().symbol().to_string(), 0, Decimal::ZERO, Decimal::ZERO));
            x.2 += 1;
            x.3 += l.quantity;
            x.4 += l.total;
        }
    }
    let main_fuel = fuel_use.iter().max_by_key(|(_, x)| x.2).map(|(id, _)| *id);

    r.cards.push(card("Total en repostajes", fmt.money(&total), format!("{count} repostajes")));
    if count > 0 {
        r.cards.push(card("Promedio por repostaje", fmt.money(&(total / Decimal::from(count))), ""));
    }
    if let Some(fid) = main_fuel {
        let (name, sym, _, qty, tot) = &fuel_use[&fid];
        r.cards.push(card(&format!("Cantidad de {name}"), format!("{} {sym}", fmt.qty(qty)), ""));
        if !qty.is_zero() {
            r.cards.push(card(&format!("Precio promedio por {sym}"), fmt.unit_price(&(*tot / *qty)), name.clone()));
        }
    }
    if let Some(x) = per(stats::f(total), distance) {
        r.cards.push(card(&format!("Combustible por {u}"), fmt.money_f(&x), ""));
    }
    if count > 1 {
        let first = fmt.local_date(&entries[0].row.occurred_at);
        let last = fmt.local_date(&entries[count - 1].row.occurred_at);
        let gap = (last - first).num_days() as f64 / (count - 1) as f64;
        r.cards.push(card("Tiempo entre repostajes", format!("{} días", fmt.dec(&gap, 1)), "En promedio"));
    }
    if d.days >= 7 && !total.is_zero() {
        r.cards.push(card("Proyección mensual", fmt.money_f(&(stats::f(total) / d.days as f64 * 30.0)), "Al ritmo del periodo"));
    }

    // Consumo: ciclos de cada vehículo que terminan dentro del periodo.
    let mut cycles: Vec<CycleView> = Vec::new();
    for vid in &p.vehicle_ids {
        let Some(veh) = ctx.vehicles.iter().find(|v| v.id == *vid) else { continue };
        if veh.unit() != d.unit {
            continue;
        }
        let list: Vec<&Entry> = all_refuels.iter().filter(|e| e.row.vehicle_id == *vid).collect();
        for c in stats::cycles_for_vehicle(&list, veh.unit(), fmt) {
            let day = c.cycle.end_at.date();
            if p.from.map(|f| day >= f).unwrap_or(true) && p.to.map(|t| day <= t).unwrap_or(true) {
                cycles.push(c);
            }
        }
    }
    cycles.sort_by(|a, b| a.cycle.end_at.cmp(&b.cycle.end_at));
    if let Some(group) = stats::main_group(&cycles) {
        let main: Vec<&CycleView> = cycles.iter().filter(|c| c.group == group).collect();
        if let Some(avg) = stats::average(&main, d.unit, fmt) {
            r.cards.push(card("Consumo promedio", fmt.consumption_text(&avg), format!("{} ciclos de tanque lleno", main.len())));
        }
        let best = main.iter().max_by(|a, b| a.cycle.distance_per_unit().total_cmp(&b.cycle.distance_per_unit()));
        let worst = main.iter().min_by(|a, b| a.cycle.distance_per_unit().total_cmp(&b.cycle.distance_per_unit()));
        if let (Some(b), Some(w)) = (best, worst) {
            if main.len() > 1 {
                if let (Some(bc), Some(wc)) = (&b.consumption, &w.consumption) {
                    r.cards.push(card("Mejor consumo", fmt.consumption_text(bc), fmt.date(&b.cycle.end_at.date())));
                    r.cards.push(card("Peor consumo", fmt.consumption_text(wc), fmt.date(&w.cycle.end_at.date())));
                }
            }
        }
        if main.len() > 1 {
            let sym = main.iter().find_map(|c| c.consumption.as_ref().map(|x| x.symbol)).unwrap_or("");
            r.chart(
                "refuel-consumption",
                "Consumo por tanque",
                "Cada punto es un ciclo de tanque lleno a tanque lleno.",
                ChartData {
                    kind: "line",
                    stacked: false,
                    money: false,
                    unit: sym.into(),
                    decimals: 2,
                    labels: main.iter().map(|c| fmt.date(&c.cycle.end_at.date())).collect(),
                    dates: main.iter().map(|c| c.cycle.end_at.date().to_string()).collect(),
                    series: vec![Series { name: "Consumo".into(), slot: 1, data: main.iter().map(|c| c.consumption.as_ref().map(|x| x.value)).collect(), line: true }],
                },
                fmt,
                "Fecha",
            );
        }
    } else if count > 0 {
        r.note = "Para calcular el consumo hacen falta dos repostajes con el tanque lleno.".into();
    }

    amount_by_group(&mut r, ctx, p, d, &entries, "Repostajes", SLOT_REFUEL, "refuel-month");

    if let Some(fid) = main_fuel {
        let pts: Vec<(&Entry, Decimal)> = entries
            .iter()
            .filter_map(|e| e.lines.iter().find(|l| l.fuel_id == fid).map(|l| (*e, l.unit_price)))
            .collect();
        if pts.len() > 1 {
            let (name, sym, ..) = &fuel_use[&fid];
            r.chart(
                "refuel-price",
                &format!("Precio de {name}"),
                &format!("Por {sym}, en cada repostaje."),
                ChartData {
                    kind: "line",
                    stacked: false,
                    money: true,
                    unit: String::new(),
                    decimals: 2,
                    labels: pts.iter().map(|(e, _)| fmt.date_of(&e.row.occurred_at)).collect(),
                    dates: pts.iter().map(|(e, _)| fmt.local_date(&e.row.occurred_at).to_string()).collect(),
                    series: vec![Series { name: "Precio".into(), slot: 1, data: pts.iter().map(|(_, pr)| Some(stats::f(*pr))).collect(), line: true }],
                },
                fmt,
                "Fecha",
            );
        }
    }

    // Por combustible.
    let mut t1 = Table::new("Por combustible", &[("Combustible", false), ("Repostajes", true), ("Cantidad", true), ("Total", true), ("Precio promedio", true)]);
    let mut fuels: Vec<_> = fuel_use.values().collect();
    fuels.sort_by(|a, b| b.4.cmp(&a.4));
    for (name, sym, cnt, qty, tot) in fuels {
        t1.rows.push(vec![
            t(name.clone()),
            n(cnt.to_string()),
            n(format!("{} {sym}", fmt.qty(qty))),
            n(fmt.money(tot)),
            n(if qty.is_zero() { "—".into() } else { format!("{} / {sym}", fmt.unit_price(&(*tot / *qty))) }),
        ]);
    }
    if !t1.rows.is_empty() {
        r.tables.push(t1);
    }

    // Por gasolinera: precio y consumo de los ciclos que empezaron allí.
    let cycle_by_start: HashMap<Uuid, &CycleView> = cycles.iter().map(|c| (c.cycle.start_entry, c)).collect();
    let mut stations: BTreeMap<String, (usize, Decimal, Decimal, Decimal, f64, f64)> = BTreeMap::new();
    for e in &entries {
        let name = e.row.place_name.clone().unwrap_or_else(|| "Sin gasolinera".into());
        let x = stations.entry(name).or_default();
        x.0 += 1;
        x.1 += e.row.amount;
        if let Some(l) = e.lines.iter().find(|l| Some(l.fuel_id) == main_fuel) {
            x.2 += l.total;
            x.3 += l.quantity;
        }
        if let Some(c) = cycle_by_start.get(&e.row.id) {
            x.4 += c.cycle.distance;
            x.5 += c.cycle.quantity;
        }
    }
    if stations.len() > 1 || stations.keys().any(|k| k != "Sin gasolinera") {
        let mut t2 = Table::new("Por gasolinera", &[("Gasolinera", false), ("Repostajes", true), ("Total", true), ("Precio promedio", true), ("Consumo", true)]);
        let mut cheapest: Option<(String, Decimal)> = None;
        let mut best_eff: Option<(String, f64)> = None;
        for (name, (cnt, tot, mt, mq, dist, q)) in &stations {
            let price = if mq.is_zero() { None } else { Some(*mt / *mq) };
            if let Some(pr) = price {
                if name != "Sin gasolinera" && cheapest.as_ref().map(|(_, c)| pr < *c).unwrap_or(true) {
                    cheapest = Some((name.clone(), pr));
                }
            }
            let cons = (*q > 0.0).then(|| fmt.consumption(*dist, d.unit, *q, cycles.first().map(|c| c.fuel).unwrap_or(mantalia_core::units::FuelKind::Liquid))).flatten();
            if *q > 0.0 && name != "Sin gasolinera" {
                let ratio = dist / q;
                if best_eff.as_ref().map(|(_, b)| ratio > *b).unwrap_or(true) {
                    best_eff = Some((name.clone(), ratio));
                }
            }
            t2.rows.push(vec![
                t(name.clone()),
                n(cnt.to_string()),
                n(fmt.money(tot)),
                n(price.map(|x| fmt.unit_price(&x)).unwrap_or_else(|| "—".into())),
                n(cons.map(|c| fmt.consumption_text(&c)).unwrap_or_else(|| "—".into())),
            ]);
        }
        r.tables.push(t2);
        if let Some((name, price)) = cheapest.filter(|_| stations.len() > 1) {
            let mut savings = Decimal::ZERO;
            for e in &entries {
                if let Some(l) = e.lines.iter().find(|l| Some(l.fuel_id) == main_fuel) {
                    if l.unit_price > price {
                        savings += (l.unit_price - price) * l.quantity;
                    }
                }
            }
            r.cards.push(card("Gasolinera más económica", name, format!("{} por unidad", fmt.unit_price(&price))));
            if savings > Decimal::ZERO {
                r.cards.push(card("Ahorro posible", fmt.money(&savings), "Si hubieras repostado siempre allí"));
            }
        }
        if let Some((name, _)) = best_eff {
            r.cards.push(card("Gasolinera más eficiente", name, "Mejor consumo con su combustible"));
        }
    }
    r
}

fn by_type(r: &mut Report, ctx: &Ctx, entries: &[&Entry], title: &str, use_items: bool) {
    let fmt = &ctx.fmt;
    let mut by: HashMap<String, (usize, Decimal)> = HashMap::new();
    for e in entries {
        if use_items {
            for i in &e.items {
                let x = by.entry(i.type_name.clone()).or_default();
                x.0 += 1;
                x.1 += i.amount;
            }
        } else {
            let name = e.row.income_type_name.clone().unwrap_or_else(|| "Sin tipo".into());
            let x = by.entry(name).or_default();
            x.0 += 1;
            x.1 += e.row.amount;
        }
    }
    let total: Decimal = by.values().map(|x| x.1).sum();
    let mut rows: Vec<(String, usize, Decimal)> = by.into_iter().map(|(k, (c, a))| (k, c, a)).collect();
    rows.sort_by(|a, b| b.2.cmp(&a.2));
    if rows.is_empty() {
        return;
    }
    // Gráfica horizontal: los 7 mayores y el resto en "Otros".
    let mut labels = Vec::new();
    let mut values = Vec::new();
    let mut other = Decimal::ZERO;
    for (i, (name, _, amount)) in rows.iter().enumerate() {
        if i < 7 {
            labels.push(name.clone());
            values.push(Some(stats::f(*amount)));
        } else {
            other += *amount;
        }
    }
    if !other.is_zero() {
        labels.push("Otros".into());
        values.push(Some(stats::f(other)));
    }
    if rows.len() > 1 {
        r.chart(
            "by-type",
            title,
            "",
            ChartData { dates: vec![], kind: "hbar", stacked: false, money: true, unit: String::new(), decimals: 0, labels, series: vec![Series { name: "Total".into(), slot: 1, data: values, line: false }] },
            fmt,
            "Tipo",
        );
    }
    let mut table = Table::new(title, &[("Tipo", false), ("Registros", true), ("Total", true), ("Porcentaje", true)]);
    for (name, c, a) in rows {
        table.rows.push(vec![t(name), n(c.to_string()), n(fmt.money(&a)), n(fmt.pct(&pct_of(a, total)))]);
    }
    r.tables.push(table);
}

fn records_table(ctx: &Ctx, entries: &[&Entry], title: &str) -> Table {
    let fmt = &ctx.fmt;
    let mut table = Table::new(title, &[("Fecha", false), ("Vehículo", false), ("Descripción", false), ("Lugar", false), ("Valor", true)]);
    for e in entries.iter().rev() {
        let mut desc = e.headline();
        if let Some(c) = e.row.installments_count.filter(|c| *c > 1) {
            desc.push_str(&format!(" ({c} cuotas)"));
        }
        table.rows.push(vec![
            t(fmt.date_of(&e.row.occurred_at)),
            t(vehicle_name(ctx, e.row.vehicle_id)),
            t(desc),
            t(e.row.place_name.clone().unwrap_or_default()),
            n(fmt.money(&e.row.amount)),
        ]);
    }
    table
}

fn costs(ctx: &Ctx, p: &Params, d: &Data, kind: EntryKind) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let entries: Vec<&Entry> = d.entries.iter().collect();
    let total: Decimal = entries.iter().map(|e| e.row.amount).sum();
    let paid = {
        let m = stats::money_in(&d.flows, None, None);
        match kind {
            EntryKind::Service => m.service,
            EntryKind::Income => m.income - m.freight,
            _ => m.expense,
        }
    };
    let distance = d.distance(ctx, p.from, p.to);
    let u = d.unit.label();
    let name = kind.plural();
    r.cards.push(card(&format!("Total en {}", name.to_lowercase()), fmt.money(&total), format!("{} registros", entries.len())));
    if paid != total {
        r.cards.push(card("Cuotas del periodo", fmt.money(&paid), "Lo que vence en estas fechas"));
    }
    if !entries.is_empty() {
        r.cards.push(card("Promedio por registro", fmt.money(&(total / Decimal::from(entries.len()))), ""));
    }
    r.cards.push(card("Por día", fmt.money_f(&(stats::f(total) / d.days as f64)), ""));
    if let Some(x) = per(stats::f(total), distance) {
        r.cards.push(card(&format!("Por {u}"), fmt.money_f(&x), if kind == EntryKind::Service { "Mantenimiento por distancia" } else { "" }));
    }
    let slot = match kind {
        EntryKind::Service => SLOT_SERVICE,
        EntryKind::Income => SLOT_INCOME,
        _ => SLOT_EXPENSE,
    };
    amount_by_group(&mut r, ctx, p, d, &entries, name, slot, "costs-month");
    let title = match kind {
        EntryKind::Service => "Por tipo de servicio",
        EntryKind::Income => "Por tipo de ingreso",
        _ => "Por tipo de gasto",
    };
    by_type(&mut r, ctx, &entries, title, kind != EntryKind::Income);
    if let Some(top) = entries.iter().max_by_key(|e| e.row.amount) {
        r.cards.push(card("Mayor registro", fmt.money(&top.row.amount), format!("{} · {}", top.headline(), fmt.date_of(&top.row.occurred_at))));
    }
    r.tables.push(records_table(ctx, &entries, name));
    r
}

fn routes(ctx: &Ctx, p: &Params, d: &Data) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let entries: Vec<&Entry> = d.entries.iter().collect();
    let done: Vec<&&Entry> = entries.iter().filter(|e| !e.row.in_progress()).collect();
    let distance: f64 = done.iter().filter_map(|e| e.route_distance()).map(stats::f).sum();
    let minutes: i64 = done
        .iter()
        .filter_map(|e| e.row.ended_at.map(|end| (end - e.row.occurred_at).num_minutes()))
        .filter(|m| *m > 0)
        .sum();
    let freight: Vec<&&Entry> = done.iter().filter(|e| e.row.is_freight).copied().collect();
    let freight_total: Decimal = freight.iter().map(|e| e.row.amount).sum();
    let refund_total: Decimal = done.iter().filter(|e| !e.row.is_freight).map(|e| e.row.amount).sum();
    let u = d.unit.label();
    r.cards.push(card("Rutas", entries.len().to_string(), format!("{} en curso", entries.len() - done.len())));
    r.cards.push(card("Distancia", format!("{} {u}", fmt.int(&distance)), ""));
    r.cards.push(card("Tiempo en ruta", format!("{} h {} min", minutes / 60, minutes % 60), ""));
    if !refund_total.is_zero() {
        r.cards.push(card("Valor de rutas", fmt.money(&refund_total), "Reembolsos (no son ingreso)"));
    }
    if !freight.is_empty() {
        r.cards.push(card("Fletes", fmt.money(&freight_total), format!("{} fletes", freight.len())));
    }
    if p.group == "month" {
        let mut by: BTreeMap<(i32, u32), f64> = BTreeMap::new();
        for e in &done {
            let day = fmt.local_date(&e.row.occurred_at);
            *by.entry((day.year(), day.month())).or_default() += e.route_distance().map(stats::f).unwrap_or(0.0);
        }
        r.chart(
            "route-month",
            "Distancia en rutas por mes",
            "",
            ChartData { dates: vec![], kind: "bar", stacked: false, money: false, unit: u.into(), decimals: 0, labels: month_labels(&d.months), series: vec![Series { name: "Distancia".into(), slot: 1, data: d.months.iter().map(|k| Some(by.get(k).copied().unwrap_or(0.0))).collect(), line: false }] },
            fmt,
            "Mes",
        );
    }
    // Por motivo.
    let mut reasons: BTreeMap<String, (usize, f64, Decimal)> = BTreeMap::new();
    for e in &entries {
        let x = reasons.entry(e.row.reason_name.clone().unwrap_or_else(|| "Sin motivo".into())).or_default();
        x.0 += 1;
        x.1 += e.route_distance().map(stats::f).unwrap_or(0.0);
        x.2 += e.row.amount;
    }
    if !reasons.is_empty() {
        let mut table = Table::new("Por motivo", &[("Motivo", false), ("Rutas", true), ("Distancia", true), ("Valor", true)]);
        for (name, (c, dist, val)) in reasons {
            table.rows.push(vec![t(name), n(c.to_string()), n(format!("{} {u}", fmt.int(&dist))), n(fmt.money(&val))]);
        }
        r.tables.push(table);
    }
    // Trayectos más frecuentes.
    let mut trips: HashMap<String, (usize, f64)> = HashMap::new();
    for e in &done {
        let key = format!("{} → {}", e.row.origin_name.as_deref().unwrap_or("?"), e.row.destination_name.as_deref().unwrap_or("?"));
        let x = trips.entry(key).or_default();
        x.0 += 1;
        x.1 += e.route_distance().map(stats::f).unwrap_or(0.0);
    }
    if !trips.is_empty() {
        let mut rows: Vec<_> = trips.into_iter().collect();
        rows.sort_by(|a, b| b.1 .0.cmp(&a.1 .0));
        let mut table = Table::new("Trayectos más frecuentes", &[("Trayecto", false), ("Veces", true), ("Distancia promedio", true)]);
        for (k, (c, dist)) in rows.into_iter().take(10) {
            table.rows.push(vec![t(k), n(c.to_string()), n(format!("{} {u}", fmt.dec(&(dist / c as f64), 1)))]);
        }
        r.tables.push(table);
    }
    if !freight.is_empty() {
        let mut table = Table::new(
            "Fletes",
            &[("Fecha", false), ("Vehículo", false), ("Trayecto", false), ("Carga", false), ("Contratante", false), ("Valor", true)],
        );
        for e in freight.iter().rev() {
            let cargo = e.row.cargo_type.as_deref().map(super::entries::cargo_type_label).unwrap_or("").to_string();
            let qty = match (e.row.cargo_quantity, e.row.cargo_unit.as_deref()) {
                (Some(q), Some(un)) => format!(" · {} {}", fmt.qty(&q), super::entries::cargo_unit_label(un)),
                _ => String::new(),
            };
            table.rows.push(vec![
                t(fmt.date_of(&e.row.occurred_at)),
                t(vehicle_name(ctx, e.row.vehicle_id)),
                t(e.headline()),
                t(format!("{cargo}{qty}")),
                t(e.row.contractor.clone().unwrap_or_default()),
                n(fmt.money(&e.row.amount)),
            ]);
        }
        r.tables.push(table);
    }
    r
}

fn readings(ctx: &Ctx, p: &Params, d: &Data) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let u = d.unit.label();
    let distance = d.distance(ctx, p.from, p.to);
    r.cards.push(card("Distancia en el periodo", format!("{} {u}", fmt.int(&distance)), "Con todas las lecturas del odómetro"));
    r.cards.push(card("Promedio diario", format!("{} {u}", fmt.dec(&(distance / d.days as f64), 1)), ""));
    let entries: Vec<&Entry> = d.entries.iter().collect();
    r.cards.push(card("Lecturas registradas", entries.len().to_string(), ""));
    if entries.len() > 1 {
        let first = fmt.local_date(&entries[0].row.occurred_at);
        let last = fmt.local_date(&entries[entries.len() - 1].row.occurred_at);
        r.cards.push(card("Días entre lecturas", fmt.dec(&((last - first).num_days() as f64 / (entries.len() - 1) as f64), 1), "En promedio"));
    }
    if p.group == "month" {
        let data: Vec<Option<f64>> = d
            .months
            .iter()
            .map(|(y, m)| {
                let (f, l) = Data::month_range(*y, *m);
                Some(d.distance(ctx, f, l))
            })
            .collect();
        r.chart(
            "reading-month",
            "Distancia por mes",
            "",
            ChartData { dates: vec![], kind: "bar", stacked: false, money: false, unit: u.into(), decimals: 0, labels: month_labels(&d.months), series: vec![Series { name: "Distancia".into(), slot: 1, data, line: false }] },
            fmt,
            "Mes",
        );
    } else if p.group == "vehicle" {
        let mut table = Table::new("Por vehículo", &[("Vehículo", false), ("Distancia", true), ("Promedio diario", true)]);
        for vid in &p.vehicle_ids {
            let dist = d.distance_of(*vid, p.from, p.to);
            let unit = ctx.vehicles.iter().find(|v| v.id == *vid).map(|v| v.unit().label()).unwrap_or("km");
            table.rows.push(vec![t(vehicle_name(ctx, *vid)), n(format!("{} {unit}", fmt.int(&dist))), n(format!("{} {unit}", fmt.dec(&(dist / d.days as f64), 1)))]);
        }
        r.tables.push(table);
    }
    let mut table = Table::new("Lecturas", &[("Fecha", false), ("Vehículo", false), ("Odómetro", true), ("Diferencia", true)]);
    let mut prev: HashMap<Uuid, Decimal> = HashMap::new();
    let mut rows = Vec::new();
    for e in &entries {
        let Some(o) = e.row.odometer else { continue };
        let unit = ctx.vehicles.iter().find(|v| v.id == e.row.vehicle_id).map(|v| v.unit().label()).unwrap_or("km");
        let diff = prev.insert(e.row.vehicle_id, o).map(|p| format!("+{} {unit}", fmt.odo(&(o - p)))).unwrap_or_default();
        rows.push(vec![t(fmt.date_of(&e.row.occurred_at)), t(vehicle_name(ctx, e.row.vehicle_id)), n(format!("{} {unit}", fmt.odo(&o))), n(diff)]);
    }
    rows.reverse();
    table.rows = rows;
    r.tables.push(table);
    r
}

fn checklists(ctx: &Ctx, p: &Params, d: &Data) -> Report {
    let fmt = &ctx.fmt;
    let mut r = Report::default();
    let entries: Vec<&Entry> = d.entries.iter().collect();
    let with: Vec<Uuid> = entries.iter().map(|e| e.row.vehicle_id).collect();
    let without: Vec<Uuid> = p
        .vehicle_ids
        .iter()
        .filter(|id| !with.contains(id) && ctx.vehicles.iter().any(|v| v.id == **id && v.active))
        .copied()
        .collect();
    // Respuestas que cambiaron frente al checklist anterior del mismo formulario y vehículo.
    let mut changes = Table::new("Respuestas que cambiaron", &[("Fecha", false), ("Vehículo", false), ("Pregunta", false), ("Antes", false), ("Ahora", false)]);
    let mut last_by: HashMap<(Uuid, Option<Uuid>), &Entry> = HashMap::new();
    let mut changed_count = 0;
    for e in &entries {
        let key = (e.row.vehicle_id, e.row.form_id);
        if let (Some(prev), Some(q), Some(a)) = (last_by.get(&key), &e.row.form_snapshot, &e.row.answers) {
            if let Some(pa) = &prev.row.answers {
                let ids = checklist::changed(&q.0, &pa.0, &a.0);
                if !ids.is_empty() {
                    changed_count += 1;
                }
                for qid in ids {
                    let label = q.0.iter().find(|x| x.id == qid).map(|x| x.label.clone()).unwrap_or_default();
                    changes.rows.push(vec![
                        t(fmt.date_of(&e.row.occurred_at)),
                        t(vehicle_name(ctx, e.row.vehicle_id)),
                        t(label),
                        t(pa.0.get(&qid).map(|v| v.join(", ")).unwrap_or_else(|| "—".into())),
                        t(a.0.get(&qid).map(|v| v.join(", ")).unwrap_or_else(|| "—".into())),
                    ]);
                }
            }
        }
        last_by.insert(key, e);
    }
    r.cards.push(card("Checklists", entries.len().to_string(), ""));
    r.cards.push(card("Vehículos sin checklist", without.len().to_string(), "Activos, en este periodo"));
    r.cards.push(card("Con respuestas cambiadas", changed_count.to_string(), "Frente al anterior"));
    let mut last = Table::new("Último checklist por vehículo", &[("Vehículo", false), ("Fecha", false), ("Formulario", false), ("Odómetro", true)]);
    let mut seen = Vec::new();
    for e in entries.iter().rev() {
        if seen.contains(&e.row.vehicle_id) {
            continue;
        }
        seen.push(e.row.vehicle_id);
        last.rows.push(vec![
            t(vehicle_name(ctx, e.row.vehicle_id)),
            t(fmt.date_of(&e.row.occurred_at)),
            t(e.row.form_title.clone().unwrap_or_default()),
            n(e.row.odometer.map(|o| fmt.odo(&o)).unwrap_or_default()),
        ]);
    }
    r.tables.push(last);
    if !without.is_empty() {
        let mut table = Table::new("Vehículos sin checklist", &[("Vehículo", false)]);
        for id in without {
            table.rows.push(vec![t(vehicle_name(ctx, id))]);
        }
        r.tables.push(table);
    }
    changes.rows.reverse();
    r.tables.push(changes);
    r
}

fn reminders_report(_ctx: &Ctx, views_: &[views::ReminderView]) -> Report {
    let mut r = Report::default();
    let count = |s: &str| views_.iter().filter(|v| v.status == s).count();
    r.cards.push(card("Vencidos", count("overdue").to_string(), ""));
    r.cards.push(card("Próximos", count("soon").to_string(), "Dentro del aviso anticipado"));
    r.cards.push(card("Al día", count("ok").to_string(), ""));
    let mut table = Table::new("Recordatorios", &[("Vehículo", false), ("Recordatorio", false), ("Tipo", false), ("Vence", false), ("Faltan", false), ("Repetición", false)]);
    for v in views_ {
        table.rows.push(vec![t(v.vehicle.clone()), t(v.title.clone()), t(v.target), t(v.due.clone()), t(v.left.clone()), t(v.repeat.clone())]);
    }
    r.tables.push(table);
    r
}

// ---------------------------------------------------------------------------
// Página
// ---------------------------------------------------------------------------

pub struct TabLink {
    pub label: &'static str,
    pub url: String,
    pub active: bool,
}

pub struct VehicleCheck {
    pub id: String,
    pub label: String,
    pub checked: bool,
    pub active: bool,
}

#[derive(Template)]
#[template(path = "reports.html")]
struct ReportPage {
    ctx: Ctx,
    nav: &'static str,
    tab: &'static str,
    tab_label: &'static str,
    tabs: Vec<TabLink>,
    presets: Vec<Opt>,
    preset: String,
    from: String,
    to: String,
    scope: String,
    vehicle_checks: Vec<VehicleCheck>,
    vehicle_label: String,
    members: Vec<Opt>,
    reasons: Vec<Opt>,
    places: Vec<Opt>,
    member: String,
    reason: String,
    place: String,
    more_open: bool,
    can_filter_member: bool,
    group: String,
    view: String,
    period_label: String,
    cards: Vec<Card>,
    split: Vec<SplitPart>,
    charts: Vec<ChartSpec>,
    tables: Vec<Table>,
    note: String,
    empty: bool,
    csv_url: String,
    charts_url: String,
    data_url: String,
    show_group: bool,
}

pub async fn index(Query(q): Query<Vec<(String, String)>>) -> Redirect {
    let qs: Vec<String> = q.iter().map(|(k, v)| format!("{}={}", url_escape(k), url_escape(v))).collect();
    if qs.is_empty() {
        Redirect::to("/reports/general")
    } else {
        Redirect::to(&format!("/reports/general?{}", qs.join("&")))
    }
}

pub async fn page(
    State(state): State<AppState>,
    ctx: Ctx,
    Path(tab): Path<String>,
    Query(q): Query<Vec<(String, String)>>,
) -> AppResult<Response> {
    let (tab, tab_label) = TABS.iter().find(|(k, _)| *k == tab).copied().ok_or(AppError::NotFound)?;
    ctx.require(Module::Report, Action::View)?;
    let module = tab_module(tab).ok_or(AppError::NotFound)?;
    ctx.require(module, Action::View)?;
    let v = FormValues::new(q);
    let p = Params::parse(&ctx, &v);
    let fmt = &ctx.fmt;

    let mut tx = ctx.tx(&state.db).await?;
    let kinds = match tab {
        "general" => None,
        "reminder" => Some(vec![]),
        other => Some(vec![other.to_string()]),
    };
    let data = load(&mut tx, &ctx, &p, kinds).await?;
    let all_refuels = if tab == "refuel" {
        entry::list(
            &mut tx,
            &Filter { vehicle_ids: p.vehicle_ids.clone(), kinds: Some(vec!["refuel".into()]), own_member: ctx.own_scope(), ascending: true, ..Default::default() },
        )
        .await?
    } else {
        vec![]
    };
    let reminder_rows = if tab == "reminder" {
        let rows = reminder::list(&mut tx, &p.vehicle_ids, false).await?;
        let odos = vehicle::last_odometers(&mut tx, &p.vehicle_ids).await?;
        views::reminder_views(&ctx, &rows, &odos, true)
    } else {
        vec![]
    };
    let members = crate::models::member::drivers(&mut tx, ctx.account.id).await?;
    let reasons = catalog::list(&mut tx, CatalogKind::Reason, false).await?;
    let mut places = catalog::list(&mut tx, CatalogKind::Place, false).await?;
    places.extend(catalog::list(&mut tx, CatalogKind::GasStation, false).await?);
    tx.commit().await?;

    let report = match tab {
        "general" => general(&ctx, &p, &data),
        "refuel" => refuel(&ctx, &p, &data, &all_refuels),
        "expense" => costs(&ctx, &p, &data, EntryKind::Expense),
        "service" => costs(&ctx, &p, &data, EntryKind::Service),
        "income" => costs(&ctx, &p, &data, EntryKind::Income),
        "route" => routes(&ctx, &p, &data),
        "reading" => readings(&ctx, &p, &data),
        "checklist" => checklists(&ctx, &p, &data),
        _ => reminders_report(&ctx, &reminder_rows),
    };

    if v.is("format", "csv") {
        let mut rows: Vec<Vec<String>> = Vec::new();
        for c in &report.cards {
            rows.push(vec![c.label.clone(), c.value.clone(), c.hint.clone()]);
        }
        let tables = report.charts.iter().map(|c| &c.table).chain(report.tables.iter());
        for table in tables {
            rows.push(vec![String::new()]);
            rows.push(vec![table.title.clone()]);
            rows.push(table.headers.iter().map(|h| h.text.clone()).collect());
            for row in &table.rows {
                rows.push(row.iter().map(|c| c.text.clone()).collect());
            }
        }
        return csv_response(&format!("mantalia-informe-{tab}.csv"), rows, fmt.number);
    }

    let query = p.query();
    let vehicle_label = if !p.picked.is_empty() {
        if p.picked.len() == 1 { vehicle_name(&ctx, p.picked[0]) } else { format!("{} vehículos", p.picked.len()) }
    } else {
        match p.scope.as_str() {
            "all" => "Todos los vehículos".into(),
            "active" => "Vehículos activos".into(),
            "inactive" => "Vehículos inactivos".into(),
            _ => ctx.current_label(),
        }
    };
    let period_label = match (p.from, p.to) {
        (Some(f), Some(t)) => format!("{} – {}", fmt.date(&f), fmt.date(&t)),
        (Some(f), None) => format!("Desde {}", fmt.date(&f)),
        (None, Some(t)) => format!("Hasta {}", fmt.date(&t)),
        (None, None) => "Todo el periodo".into(),
    };
    let tabs = TABS
        .iter()
        .filter(|(k, _)| tab_module(k).map(|m| ctx.can(m, Action::View)).unwrap_or(false))
        .map(|(k, l)| TabLink { label: l, url: format!("/reports/{k}?{query}"), active: *k == tab })
        .collect();
    let with_view = |view: &str| {
        let mut p2 = Params::parse(&ctx, &v);
        p2.view = if view == "data" { "data" } else { "charts" };
        format!("/reports/{tab}?{}", p2.query())
    };
    let empty = report.cards.is_empty() && report.tables.iter().all(|t| t.rows.is_empty()) && report.charts.is_empty();
    let page = ReportPage {
        nav: "reports",
        tab,
        tab_label,
        tabs,
        presets: Preset::ALL.iter().map(|x| Opt::new(x.as_str(), x.label())).collect(),
        preset: p.preset.as_str().to_string(),
        from: p.from.or(Some(data.start)).map(|d| d.to_string()).unwrap_or_default(),
        to: p.to.or(Some(data.end)).map(|d| d.to_string()).unwrap_or_default(),
        scope: p.scope.clone(),
        vehicle_checks: ctx
            .vehicles
            .iter()
            .map(|x| VehicleCheck { id: x.id.to_string(), label: x.display(), checked: p.picked.contains(&x.id), active: x.active })
            .collect(),
        vehicle_label,
        members: members.iter().map(|m| Opt::new(m.id.to_string(), m.name.clone())).collect(),
        reasons: reasons.iter().map(|x| Opt::new(x.id.to_string(), x.name.clone())).collect(),
        places: places.iter().map(|x| Opt::new(x.id.to_string(), x.name.clone())).collect(),
        member: p.member.map(|x| x.to_string()).unwrap_or_default(),
        reason: p.reason.map(|x| x.to_string()).unwrap_or_default(),
        place: p.place.map(|x| x.to_string()).unwrap_or_default(),
        more_open: p.member.is_some() || p.reason.is_some() || p.place.is_some(),
        can_filter_member: ctx.own_scope().is_none(),
        group: p.group.to_string(),
        view: p.view.to_string(),
        period_label,
        cards: report.cards,
        split: report.split,
        charts: report.charts,
        tables: report.tables,
        note: report.note,
        empty,
        csv_url: format!("/reports/{tab}?{query}&format=csv"),
        charts_url: with_view("charts"),
        data_url: with_view("data"),
        show_group: tab != "reminder" && tab != "checklist",
        ctx,
    };
    Ok(render(&page)?.into_response())
}
