//! Modelos de vista compartidos: tarjetas del histórico y recordatorios.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use mantalia_core::consumption::Trend;
use mantalia_core::format;
use mantalia_core::reminders::{self, Status};
use mantalia_core::units::DistanceUnit;
use rust_decimal::prelude::*;
use uuid::Uuid;

use crate::auth::Ctx;
use crate::models::catalog::CatalogItem;
use crate::models::entry::{Entry, EntryKind, Flow};
use crate::models::reminder::ReminderRow;
use crate::models::vehicle::VehicleBrief;
use crate::stats::{self, CycleView, Point};

/// Opción de un <select>.
#[derive(Debug, Clone)]
pub struct Opt {
    pub value: String,
    pub label: String,
}

impl Opt {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self { value: value.into(), label: label.into() }
    }
}

/// Resumen "entre repostajes" que se muestra en un repostaje.
#[derive(Debug, Clone)]
pub struct InsightView {
    pub distance: String,
    pub days: String,
    pub consumption: String,
    pub cost_per_distance: String,
    pub per_label: String,
    pub trend_text: String,
    pub trend_class: &'static str,
}

#[derive(Debug, Clone)]
pub struct HistItem {
    pub id: Uuid,
    pub kind: &'static str,
    pub kind_label: &'static str,
    pub title: String,
    pub amount: String,
    pub amount_class: &'static str,
    pub odometer: String,
    pub date: String,
    pub subtitle: String,
    pub vehicle: String,
    pub badge: String,
    pub detail: String,
    pub insight: Option<InsightView>,
    pub note: String,
    pub attachments: i64,
}

#[derive(Debug, Clone)]
pub struct MonthGroup {
    pub title: String,
    pub cost: String,
    pub distance: String,
    pub balance: String,
    pub balance_class: &'static str,
    pub profit: String,
    pub comparison: String,
    pub comparison_class: &'static str,
    pub items: Vec<HistItem>,
}

fn unit_for(vehicles: &[VehicleBrief], id: Uuid) -> DistanceUnit {
    vehicles.iter().find(|v| v.id == id).map(|v| v.unit()).unwrap_or(DistanceUnit::Km)
}

/// Arma el resumen "entre repostajes" de cada repostaje que abre o cierra un ciclo.
pub fn refuel_insights(ctx: &Ctx, cycles: &[CycleView], unit: DistanceUnit) -> HashMap<Uuid, InsightView> {
    let at_end = ctx.account.average_display == "cycle_end";
    let mut out = HashMap::new();
    for c in cycles {
        let target = if at_end { c.cycle.end_entry } else { c.cycle.start_entry };
        let (trend_text, trend_class) = match c.trend {
            Some((Trend::InLine, _)) => ("En línea con tus últimos 5".to_string(), "neutral"),
            Some((t, pct)) => {
                let better_word = if t == Trend::Better { "mejor" } else { "peor" };
                (format!("{} {} que tus últimos 5", ctx.fmt.pct(&pct.abs()), better_word), if t == Trend::Better { "good" } else { "bad" })
            }
            None => ("Tu primer consumo medido".to_string(), "neutral"),
        };
        let per_distance = c.cycle.cost / c.cycle.distance;
        out.insert(
            target,
            InsightView {
                distance: format!("{} {}", ctx.fmt.int(&c.cycle.distance), unit.label()),
                days: match c.cycle.days() {
                    1 => "1 día".to_string(),
                    n => format!("{n} días"),
                },
                consumption: c.consumption.as_ref().map(|x| ctx.fmt.consumption_text(x)).unwrap_or_default(),
                cost_per_distance: ctx.fmt.money_f(&per_distance),
                per_label: format!("Por {}", unit.label()),
                trend_text,
                trend_class,
            },
        );
    }
    out
}

/// Convierte registros en tarjetas del histórico, agrupadas por mes con su resumen.
pub fn history_groups(
    ctx: &Ctx,
    entries: &[Entry],
    flows: &[Flow],
    points: &HashMap<Uuid, Vec<Point>>,
    insights: &HashMap<Uuid, InsightView>,
    show_vehicle: bool,
) -> Vec<MonthGroup> {
    let fmt = &ctx.fmt;
    let money = stats::money_by_month(flows);
    // Lectura anterior de cada registro, para mostrar "+179 km".
    let mut previous_odo: HashMap<Uuid, f64> = HashMap::new();
    {
        let mut by_vehicle: HashMap<Uuid, Vec<(&Entry, f64)>> = HashMap::new();
        for e in entries {
            if let Some(o) = e.row.odometer.and_then(|d| d.to_f64()) {
                by_vehicle.entry(e.row.vehicle_id).or_default().push((e, o));
            }
        }
        for list in by_vehicle.values_mut() {
            list.sort_by(|a, b| a.0.row.occurred_at.cmp(&b.0.row.occurred_at).then(a.1.total_cmp(&b.1)));
            for w in list.windows(2) {
                previous_odo.insert(w[1].0.row.id, w[1].1 - w[0].1);
            }
        }
    }

    let mut groups: BTreeMap<(i32, u32), Vec<HistItem>> = BTreeMap::new();
    for e in entries {
        let local = fmt.local_date(&e.row.occurred_at);
        let unit = unit_for(&ctx.vehicles, e.row.vehicle_id);
        let kind = e.kind();
        let (amount, amount_class) = match kind {
            EntryKind::Income => (fmt.money_signed(&e.row.amount), "pos"),
            EntryKind::Route if e.row.is_freight => (fmt.money_signed(&e.row.amount), "pos"),
            EntryKind::Route if !e.row.amount.is_zero() => (fmt.money(&e.row.amount), "muted"),
            EntryKind::Reading | EntryKind::Checklist | EntryKind::Route => (String::new(), ""),
            _ => (fmt.money(&e.row.amount), "neg"),
        };
        let mut subtitle_parts: Vec<String> = Vec::new();
        if let Some(p) = &e.row.place_name {
            subtitle_parts.push(p.clone());
        }
        if ctx.is_fleet() || e.row.member_id != Some(ctx.member.id) {
            if let Some(m) = &e.row.member_name {
                subtitle_parts.push(m.clone());
            }
        }
        let mut badge = String::new();
        let mut detail = String::new();
        match kind {
            EntryKind::Refuel => {
                if let Some((q, sym)) = e.total_quantity_text() {
                    detail = format!("{} {sym}", fmt.qty(&q));
                    if let Some(l) = e.lines.first() {
                        detail.push_str(&format!(" · {}/{sym}", fmt.unit_price(&l.unit_price)));
                    }
                }
                if e.lines.iter().any(|l| !l.full_tank) {
                    badge = "Parcial".into();
                }
            }
            EntryKind::Reading => {
                if let Some(d) = previous_odo.get(&e.row.id) {
                    detail = format!("+{} {}", fmt.int(d), unit.label());
                }
            }
            EntryKind::Route => {
                if e.row.in_progress() {
                    badge = "En curso".into();
                } else if let Some(d) = e.route_distance() {
                    detail = format!("{} {}", fmt.odo(&d), unit.label());
                }
                if e.row.is_freight {
                    badge = if badge.is_empty() { "Flete".into() } else { format!("{badge} · Flete") };
                }
            }
            EntryKind::Expense | EntryKind::Service => {
                if e.items.len() > 1 {
                    detail = e.items.iter().skip(1).map(|i| i.type_name.as_str()).collect::<Vec<_>>().join(", ");
                }
            }
            _ => {}
        }
        if let Some(n) = e.row.installments_count.filter(|n| *n > 1) {
            badge = format!("{n} cuotas");
        }
        let title = match kind {
            EntryKind::Reading => format!(
                "{} {}",
                e.row.odometer.map(|o| fmt.odo(&o)).unwrap_or_default(),
                unit.label()
            ),
            _ => e.headline(),
        };
        let odometer = if kind == EntryKind::Reading {
            String::new()
        } else {
            e.row.odometer.map(|o| format!("{} {}", fmt.odo(&o), unit.label())).unwrap_or_default()
        };
        let vehicle = if show_vehicle {
            ctx.vehicles.iter().find(|v| v.id == e.row.vehicle_id).map(|v| v.display()).unwrap_or_default()
        } else {
            String::new()
        };
        groups.entry((local.year(), local.month())).or_default().push(HistItem {
            id: e.row.id,
            kind: kind.as_str(),
            kind_label: kind.label(),
            title,
            amount,
            amount_class,
            odometer,
            date: format::day_month(local),
            subtitle: subtitle_parts.join(" · "),
            vehicle,
            badge,
            detail,
            insight: insights.get(&e.row.id).cloned(),
            note: e.row.notes.clone().unwrap_or_default(),
            attachments: e.row.attachment_count,
        });
    }

    let unit_label = ctx.current.as_ref().map(|v| v.unit().label()).unwrap_or("km");
    let mut out = Vec::new();
    for ((y, m), items) in groups.into_iter().rev() {
        let from = NaiveDate::from_ymd_opt(y, m, 1);
        let to = from.map(mantalia_core::period::last_of_month);
        let mm = money.get(&(y, m)).cloned().unwrap_or_default();
        let distance = stats::total_distance(points, from, to);
        let balance = mm.balance();
        let prev = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
        // El mes en curso todavía puede crecer: se aclara y no se celebra.
        let today = ctx.fmt.today();
        let so_far = if (today.year(), today.month()) == (y, m) { " (mes en curso)" } else { "" };
        let (comparison, comparison_class) = match money.get(&prev) {
            Some(p) if !p.cost.is_zero() => {
                let pct = stats::change_pct(stats::f(mm.cost), stats::f(p.cost)).unwrap_or(0.0);
                let prev_name = format::MONTHS[(prev.1 - 1) as usize];
                if pct >= 0.0 {
                    (format!("Costos {} por encima de {prev_name}{so_far}", ctx.fmt.pct(&pct)), "bad")
                } else {
                    (format!("Costos {} por debajo de {prev_name}{so_far}", ctx.fmt.pct(&-pct)), if so_far.is_empty() { "good" } else { "neutral" })
                }
            }
            _ => (String::new(), "neutral"),
        };
        let profit = if distance > 0.0 && !mm.income.is_zero() {
            format!("{} por {unit_label}", ctx.fmt.money_f(&(stats::f(balance) / distance)))
        } else {
            String::new()
        };
        out.push(MonthGroup {
            title: format::month_year(y, m),
            cost: fmt.money(&mm.cost),
            distance: if distance > 0.0 { format!("{} {unit_label}", fmt.int(&distance)) } else { String::new() },
            balance: if mm.income.is_zero() { String::new() } else { fmt.money_signed(&balance) },
            balance_class: if balance.is_sign_negative() { "neg" } else { "pos" },
            profit,
            comparison,
            comparison_class,
            items,
        });
    }
    out
}

#[derive(Debug, Clone)]
pub struct ReminderView {
    pub id: Uuid,
    pub title: String,
    pub target: &'static str,
    pub vehicle: String,
    pub status: &'static str,
    pub due: String,
    pub left: String,
    pub repeat: String,
    pub notes: String,
    pub done: bool,
    pub sort: (Status, i64),
}

pub fn reminder_views(
    ctx: &Ctx,
    rows: &[ReminderRow],
    last_odometers: &HashMap<Uuid, Decimal>,
    show_vehicle: bool,
) -> Vec<ReminderView> {
    let fmt = &ctx.fmt;
    let today = fmt.today();
    let mut out: Vec<ReminderView> = rows
        .iter()
        .map(|r| {
            let unit = unit_for(&ctx.vehicles, r.vehicle_id);
            let current = last_odometers.get(&r.vehicle_id).and_then(|d| d.to_f64());
            let due = reminders::due(
                r.due_odometer.and_then(|d| d.to_f64()),
                r.due_date,
                current,
                today,
                ctx.account.reminder_advance_distance as f64,
                ctx.account.reminder_advance_days as i64,
            );
            let mut due_parts = Vec::new();
            if let Some(o) = r.due_odometer {
                due_parts.push(format!("{} {}", fmt.odo(&o), unit.label()));
            }
            if let Some(d) = r.due_date {
                due_parts.push(fmt.date(&d));
            }
            let mut left_parts = Vec::new();
            if r.due_odometer.is_some() {
                if let Some(left) = due.distance_left {
                    if left >= 0.0 {
                        left_parts.push(format!("En {} {}", fmt.int(&left), unit.label()));
                    } else {
                        left_parts.push(format!("Hace {} {}", fmt.int(&-left), unit.label()));
                    }
                }
            }
            if let Some(d) = due.days_left {
                left_parts.push(format::relative_days(d));
            }
            let done = r.completed_at.is_some();
            let status = if done { "done" } else { due.status.css() };
            let urgency = due.days_left.unwrap_or(i64::MAX / 2).min(
                due.distance_left.map(|d| (d / 50.0) as i64).unwrap_or(i64::MAX / 2),
            );
            ReminderView {
                id: r.id,
                title: r.type_name.clone(),
                target: r.target_label(),
                vehicle: if show_vehicle {
                    ctx.vehicles.iter().find(|v| v.id == r.vehicle_id).map(|v| v.display()).unwrap_or_default()
                } else {
                    String::new()
                },
                status,
                due: due_parts.join(" · "),
                left: if done { "Completado".into() } else { left_parts.join(" · ") },
                repeat: r.repeat_text(r.repeat_distance.map(|d| format!("{} {}", ctx.fmt.odo(&d), unit.label()))),
                notes: r.notes.clone().unwrap_or_default(),
                done,
                sort: (if done { Status::Ok } else { due.status }, if done { i64::MAX } else { urgency }),
            }
        })
        .collect();
    out.sort_by(|a, b| a.done.cmp(&b.done).then(a.sort.cmp(&b.sort)));
    out
}

/// Recordatorio sugerido que la cuenta todavía no configuró para el vehículo.
#[derive(Debug, Clone)]
pub struct Suggestion {
    pub title: String,
    pub hint: &'static str,
    pub url: String,
}

pub fn suggestions(
    vehicle_id: Uuid,
    rows: &[ReminderRow],
    expense_types: &[CatalogItem],
    service_types: &[CatalogItem],
) -> Vec<Suggestion> {
    let taken: Vec<Uuid> = rows.iter().filter(|r| r.vehicle_id == vehicle_id && r.completed_at.is_none()).map(|r| r.type_id).collect();
    let mut out = Vec::new();
    for (key, hint) in [
        ("scheduled_maintenance", "Por distancia o fecha"),
        ("oil_change", "Por distancia o fecha"),
        ("tire_rotation", "Por distancia o fecha"),
    ] {
        if let Some(t) = service_types.iter().find(|t| t.system_key.as_deref() == Some(key) && t.active) {
            if !taken.contains(&t.id) {
                out.push(Suggestion {
                    title: t.name.clone(),
                    hint,
                    url: format!("/reminders/new?vehicle={vehicle_id}&target=service&type={}&repeat=1&months=6", t.id),
                });
            }
        }
    }
    for t in expense_types.iter().filter(|t| {
        t.active && matches!(t.system_key.as_deref(), Some("insurance" | "taxes" | "registration" | "country_doc"))
    }) {
        if !taken.contains(&t.id) {
            out.push(Suggestion {
                title: t.name.clone(),
                hint: "Vencimiento anual",
                url: format!("/reminders/new?vehicle={vehicle_id}&target=expense&type={}&repeat=1&years=1", t.id),
            });
        }
    }
    out
}
