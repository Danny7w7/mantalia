//! Histórico: línea de tiempo por mes, búsqueda, recordatorios y exportación.

use std::collections::HashMap;

use askama::Template;
use axum::extract::{Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use mantalia_core::format::NumberFormat;
use mantalia_core::permissions::{Action, Module};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::render;
use crate::auth::Ctx;
use crate::error::AppResult;
use crate::forms::FormValues;
use crate::models::catalog::{self, CatalogKind};
use crate::models::entry::{self, Entry, EntryKind, Filter};
use crate::models::{reminder, vehicle};
use crate::views::{self, InsightView, MonthGroup, Opt, ReminderView, Suggestion};
use crate::{stats, AppState};

pub struct Step {
    pub label: &'static str,
    pub hint: &'static str,
    pub url: &'static str,
    pub done: bool,
}

#[derive(Template)]
#[template(path = "history.html")]
struct HistoryPage {
    ctx: Ctx,
    nav: &'static str,
    q: String,
    kind: String,
    kinds: Vec<Opt>,
    groups: Vec<MonthGroup>,
    has_more: bool,
    more_url: String,
    reminders: Vec<ReminderView>,
    reminders_more: usize,
    suggestions: Vec<Suggestion>,
    steps: Vec<Step>,
    show_onboarding: bool,
    no_vehicles: bool,
    can_create: bool,
    export_url: String,
}

fn viewable_kinds(ctx: &Ctx) -> Vec<EntryKind> {
    EntryKind::ALL.into_iter().filter(|k| ctx.can(k.module(), Action::View)).collect()
}

fn filter_for(ctx: &Ctx, v: &FormValues, limit: Option<i64>) -> Filter {
    let viewable = viewable_kinds(ctx);
    let kinds: Vec<String> = match EntryKind::parse(v.get("kind")).filter(|k| viewable.contains(k)) {
        Some(k) => vec![k.as_str().to_string()],
        None => viewable.iter().map(|k| k.as_str().to_string()).collect(),
    };
    Filter {
        vehicle_ids: ctx.selected_ids(),
        kinds: Some(kinds),
        own_member: ctx.own_scope(),
        search: v.text("q"),
        limit,
        ..Default::default()
    }
}

pub async fn page(State(state): State<AppState>, ctx: Ctx, Query(q): Query<Vec<(String, String)>>) -> AppResult<Response> {
    let v = FormValues::new(q);
    let limit: i64 = v.get("limit").parse().unwrap_or(150).clamp(50, 5000);
    let kinds: Vec<Opt> = viewable_kinds(&ctx).into_iter().map(|k| Opt::new(k.as_str(), k.plural())).collect();
    let can_create = EntryKind::ALL.iter().any(|k| ctx.can(k.module(), Action::Create));

    let mut tx = ctx.tx(&state.db).await?;
    let mut steps = Vec::new();
    let show_onboarding = ctx.is_admin() && !ctx.account.onboarding_dismissed;
    if show_onboarding {
        let entries_count = entry::count(&mut tx).await?;
        let members = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM members").fetch_one(&mut *tx).await?;
        let reminders = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM reminders").fetch_one(&mut *tx).await?;
        steps = vec![
            Step { label: "Agrega tus vehículos", hint: "Uno o todos los de tu flota.", url: "/vehicles/new", done: !ctx.vehicles.is_empty() },
            Step { label: "Haz tu primer registro", hint: "Un repostaje, gasto, ingreso o lectura.", url: "/entries/new", done: entries_count > 0 },
            Step { label: "Crea un recordatorio", hint: "Cambio de aceite, seguro, impuestos…", url: "/reminders/new", done: reminders > 0 },
            Step { label: "Invita a conductores o gestores", hint: "Cada uno con su perfil y vehículos.", url: "/members/new", done: members > 1 },
            Step { label: "Revisa tus informes", hint: "Costos, ingresos y consumo por periodo.", url: "/reports", done: false },
        ];
    }

    if ctx.vehicles.is_empty() {
        tx.commit().await?;
        let page = HistoryPage {
            nav: "history",
            q: String::new(),
            kind: String::new(),
            kinds,
            groups: vec![],
            has_more: false,
            more_url: String::new(),
            reminders: vec![],
            reminders_more: 0,
            suggestions: vec![],
            steps,
            show_onboarding,
            no_vehicles: true,
            can_create,
            export_url: String::new(),
            ctx,
        };
        return Ok(render(&page)?.into_response());
    }

    let filter = filter_for(&ctx, &v, Some(limit + 1));
    let mut entries = entry::list(&mut tx, &filter).await?;
    let has_more = entries.len() as i64 > limit;
    entries.truncate(limit as usize);

    let selected = ctx.selected_ids();
    let from = if has_more {
        entries.last().map(|e| mantalia_core::period::first_of_month(ctx.fmt.local_date(&e.row.occurred_at)))
    } else {
        None
    };
    let viewable: Vec<&str> = viewable_kinds(&ctx).iter().map(|k| k.as_str()).collect();
    let flows: Vec<entry::Flow> = entry::flows(&mut tx, &selected, from, None, ctx.own_scope())
        .await?
        .into_iter()
        .filter(|f| viewable.contains(&f.kind.as_str()))
        .collect();
    let points = stats::points_from_rows(&entry::odometer_points(&mut tx, &selected).await?, &ctx.fmt);

    // Consumo entre repostajes de cada vehículo.
    let mut insights: HashMap<Uuid, InsightView> = HashMap::new();
    if ctx.can(Module::Refuel, Action::View) && entries.iter().any(|e| e.kind() == EntryKind::Refuel) {
        let refuels = entry::list(
            &mut tx,
            &Filter { vehicle_ids: selected.clone(), kinds: Some(vec!["refuel".into()]), ascending: true, ..Default::default() },
        )
        .await?;
        let mut by_vehicle: HashMap<Uuid, Vec<&Entry>> = HashMap::new();
        for e in &refuels {
            by_vehicle.entry(e.row.vehicle_id).or_default().push(e);
        }
        for (vid, list) in by_vehicle {
            let Ok(veh) = ctx.vehicle(vid) else { continue };
            let cycles = stats::cycles_for_vehicle(&list, veh.unit(), &ctx.fmt);
            insights.extend(views::refuel_insights(&ctx, &cycles, veh.unit()));
        }
    }

    // Recordatorios.
    let mut reminders = Vec::new();
    let mut suggestions = Vec::new();
    if ctx.can(Module::Reminder, Action::View) {
        let rows = reminder::list(&mut tx, &selected, false).await?;
        let odos = vehicle::last_odometers(&mut tx, &selected).await?;
        reminders = views::reminder_views(&ctx, &rows, &odos, ctx.current.is_none());
        if let Some(cur) = ctx.current.as_ref().filter(|_| ctx.can(Module::Reminder, Action::Create)) {
            let expense_types = catalog::list(&mut tx, CatalogKind::ExpenseType, true).await?;
            let service_types = catalog::list(&mut tx, CatalogKind::ServiceType, true).await?;
            suggestions = views::suggestions(cur.id, &rows, &expense_types, &service_types);
            suggestions.truncate(4);
        }
    }
    tx.commit().await?;

    let reminders_more = reminders.len().saturating_sub(5);
    reminders.truncate(5);
    let groups = views::history_groups(&ctx, &entries, &flows, &points, &insights, ctx.current.is_none());
    let mut more = v.clone();
    more.set("limit", (limit * 2).to_string());
    let page = HistoryPage {
        nav: "history",
        q: v.get("q").to_string(),
        kind: v.get("kind").to_string(),
        kinds,
        groups,
        has_more,
        more_url: format!("/history?{}", query_string(&more)),
        reminders,
        reminders_more,
        suggestions,
        steps,
        show_onboarding,
        no_vehicles: false,
        can_create,
        export_url: format!("/history.csv?{}", query_string(&v)),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

fn query_string(v: &FormValues) -> String {
    let mut parts = Vec::new();
    for key in ["q", "kind", "limit"] {
        if v.has(key) {
            parts.push(format!("{key}={}", url_escape(v.get(key))));
        }
    }
    parts.join("&")
}

pub fn url_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Número para CSV con el separador decimal de la cuenta y sin separador de miles.
pub fn csv_num(d: Decimal, fmt: NumberFormat) -> String {
    let s = d.normalize().to_string();
    if fmt == NumberFormat::CommaDot { s } else { s.replace('.', ",") }
}

pub fn csv_delimiter(fmt: NumberFormat) -> u8 {
    if fmt == NumberFormat::CommaDot { b',' } else { b';' }
}

/// Respuesta CSV con BOM para que Excel reconozca los acentos.
/// Excel ejecuta como fórmula lo que empieza por «=», «@», «+» o «-». Como las
/// notas y nombres los escriben otros usuarios, esas celdas se marcan como texto.
fn csv_cell(s: &str) -> String {
    let s = s.replace(['\u{a0}', '\u{202f}'], " ");
    let risky = match s.chars().next() {
        Some('=' | '@' | '\t' | '\r') => true,
        Some('+' | '-') => s.contains(['(', '|', '!', '=', '\'']),
        _ => false,
    };
    if risky { format!("'{s}") } else { s }
}

pub fn csv_response(name: &str, rows: Vec<Vec<String>>, fmt: NumberFormat) -> AppResult<Response> {
    let mut w = csv::WriterBuilder::new().flexible(true).delimiter(csv_delimiter(fmt)).from_writer(vec![0xEF, 0xBB, 0xBF]);
    for r in rows {
        w.write_record(r.iter().map(|c| csv_cell(c))).map_err(anyhow::Error::from)?;
    }
    let bytes = w.into_inner().map_err(|e| anyhow::anyhow!("csv: {e}"))?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
            (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
        ],
        bytes,
    )
        .into_response())
}

pub async fn export_csv(State(state): State<AppState>, ctx: Ctx, Query(q): Query<Vec<(String, String)>>) -> AppResult<Response> {
    let v = FormValues::new(q);
    let filter = filter_for(&ctx, &v, None);
    let mut tx = ctx.tx(&state.db).await?;
    let entries = entry::list(&mut tx, &filter).await?;
    tx.commit().await?;
    let fmt = &ctx.fmt;
    let nf = fmt.number;
    let mut rows = vec![[
        "Fecha", "Hora", "Vehículo", "Tipo", "Descripción", "Odómetro", "Odómetro final", "Valor", "Descuento", "Cantidad",
        "Unidad", "Precio unitario", "Tanque lleno", "Lugar", "Conductor", "Motivo", "Método de pago", "Notas",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect::<Vec<_>>()];
    for e in &entries {
        let r = &e.row;
        let veh = ctx.vehicles.iter().find(|x| x.id == r.vehicle_id).map(|x| x.display()).unwrap_or_default();
        let place = match e.kind() {
            EntryKind::Route => format!(
                "{} → {}",
                r.origin_name.clone().unwrap_or_default(),
                r.destination_name.clone().unwrap_or_default()
            ),
            _ => r.place_name.clone().unwrap_or_default(),
        };
        let (qty, unit, price, full) = match e.lines.first() {
            Some(l) => (
                csv_num(e.lines.iter().map(|l| l.quantity).sum(), nf),
                l.unit().symbol().to_string(),
                csv_num(l.unit_price, nf),
                if e.lines.iter().all(|l| l.full_tank) { "Sí" } else { "No" }.to_string(),
            ),
            None => Default::default(),
        };
        rows.push(vec![
            fmt.input_date(&r.occurred_at),
            fmt.input_time(&r.occurred_at),
            veh,
            e.kind().label().to_string(),
            e.headline(),
            r.odometer.map(|o| csv_num(o, nf)).unwrap_or_default(),
            r.end_odometer.map(|o| csv_num(o, nf)).unwrap_or_default(),
            csv_num(r.amount, nf),
            csv_num(r.discount, nf),
            qty,
            unit,
            price,
            full,
            place,
            r.member_name.clone().unwrap_or_default(),
            r.reason_name.clone().unwrap_or_default(),
            r.payment_name.clone().unwrap_or_default(),
            r.notes.clone().unwrap_or_default(),
        ]);
    }
    csv_response("mantalia-historico.csv", rows, nf)
}

#[cfg(test)]
mod tests {
    use super::csv_cell;

    #[test]
    fn formulas_en_csv() {
        assert_eq!(csv_cell("=HYPERLINK(1)"), "'=HYPERLINK(1)");
        assert_eq!(csv_cell("-2+3+cmd|' /C calc'!A0"), "'-2+3+cmd|' /C calc'!A0");
        assert_eq!(csv_cell("-1.200,50"), "-1.200,50");
        assert_eq!(csv_cell("+900\u{a0}COP"), "+900 COP");
    }
}
