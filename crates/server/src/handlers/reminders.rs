//! Recordatorios de gastos y servicios por distancia o fecha.

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use mantalia_core::permissions::{Action, Module};
use mantalia_core::reminders::{self as rem, RepeatUnit};
use rust_decimal::prelude::*;
use uuid::Uuid;

use super::{done, render};
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::forms::{FormErrors, FormValues, Reader};
use crate::models::catalog::{self, CatalogKind};
use crate::models::reminder::{self, ReminderInput};
use crate::models::{entry, vehicle};
use crate::views::{self, Opt, ReminderView, Suggestion};
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

#[derive(Template)]
#[template(path = "reminders/list.html")]
struct ListPage {
    ctx: Ctx,
    nav: &'static str,
    reminders: Vec<ReminderView>,
    suggestions: Vec<Suggestion>,
    show_done: bool,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
}

pub async fn list(State(state): State<AppState>, ctx: Ctx, Query(q): Query<Vec<(String, String)>>) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::View)?;
    let q = FormValues::new(q);
    let show_done = q.is("done", "1");
    let selected = ctx.selected_ids();
    let mut tx = ctx.tx(&state.db).await?;
    let rows = reminder::list(&mut tx, &selected, show_done).await?;
    let odos = vehicle::last_odometers(&mut tx, &selected).await?;
    let mut suggestions = Vec::new();
    if let Some(cur) = ctx.current.as_ref().filter(|_| ctx.can(Module::Reminder, Action::Create)) {
        let expense_types = catalog::list(&mut tx, CatalogKind::ExpenseType, true).await?;
        let service_types = catalog::list(&mut tx, CatalogKind::ServiceType, true).await?;
        suggestions = views::suggestions(cur.id, &rows, &expense_types, &service_types);
    }
    tx.commit().await?;
    let reminders = views::reminder_views(&ctx, &rows, &odos, ctx.current.is_none());
    let page = ListPage {
        nav: "reminders",
        reminders,
        suggestions,
        show_done,
        can_create: ctx.can(Module::Reminder, Action::Create),
        can_edit: ctx.can(Module::Reminder, Action::Edit),
        can_delete: ctx.can(Module::Reminder, Action::Delete),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

#[derive(Template)]
#[template(path = "reminders/form.html")]
struct FormPage {
    ctx: Ctx,
    nav: &'static str,
    action: String,
    editing: bool,
    v: FormValues,
    errors: FormErrors,
    vehicles: Vec<Opt>,
    expense_types: Vec<Opt>,
    service_types: Vec<Opt>,
    units: Vec<Opt>,
    unit: &'static str,
    last_info: String,
}

async fn form_page(state: &AppState, ctx: Ctx, id: Option<Uuid>, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let expense_types = catalog::list(&mut tx, CatalogKind::ExpenseType, false).await?;
    let service_types = catalog::list(&mut tx, CatalogKind::ServiceType, false).await?;
    let vehicle = Uuid::parse_str(v.get("vehicle")).ok().and_then(|id| ctx.vehicles.iter().find(|x| x.id == id).cloned());
    let type_key = if v.is("target", "service") { "type_service" } else { "type_expense" };
    let mut last_info = String::new();
    if let (Some(veh), Ok(t)) = (&vehicle, Uuid::parse_str(v.get(type_key))) {
        if let Some((at, odo)) = entry::last_of_type(&mut tx, veh.id, t).await? {
            last_info = format!("Último registro de este tipo: {}", ctx.fmt.date_of(&at));
            if let Some(o) = odo {
                last_info.push_str(&format!(" · {} {}", ctx.fmt.odo(&o), veh.unit().label()));
            }
        }
        if let Some(o) = vehicle::last_odometer(&mut tx, veh.id).await? {
            if !last_info.is_empty() {
                last_info.push_str(". ");
            }
            last_info.push_str(&format!("{} actual: {} {}", veh.unit().meter_name(), ctx.fmt.odo(&o), veh.unit().label()));
        }
    }
    tx.commit().await?;
    let to_opts = |items: &[catalog::CatalogItem], key: &str| -> Vec<Opt> {
        items
            .iter()
            .filter(|i| i.active || v.is(key, &i.id.to_string()))
            .map(|i| Opt::new(i.id.to_string(), i.name.clone()))
            .collect()
    };
    let page = FormPage {
        nav: "reminders",
        action: id.map(|id| format!("/reminders/{id}")).unwrap_or_else(|| "/reminders".into()),
        editing: id.is_some(),
        vehicles: ctx.vehicles.iter().filter(|x| x.active).map(|x| Opt::new(x.id.to_string(), x.display())).collect(),
        expense_types: to_opts(&expense_types, "type_expense"),
        service_types: to_opts(&service_types, "type_service"),
        units: RepeatUnit::ALL.iter().map(|u| Opt::new(u.as_str(), u.label(2))).collect(),
        unit: vehicle.as_ref().map(|x| x.unit().label()).unwrap_or("km"),
        last_info,
        v,
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn new_page(State(state): State<AppState>, ctx: Ctx, Query(q): Query<Vec<(String, String)>>) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::Create)?;
    let q = FormValues::new(q);
    let mut v = FormValues::default();
    let vehicle = q
        .text("vehicle")
        .or_else(|| ctx.current.as_ref().map(|c| c.id.to_string()))
        .or_else(|| ctx.active_vehicles().first().map(|c| c.id.to_string()))
        .unwrap_or_default();
    v.set("vehicle", vehicle);
    let target = if q.is("target", "expense") { "expense" } else { "service" };
    v.set("target", target);
    if q.has("type") {
        v.set(if target == "service" { "type_service" } else { "type_expense" }, q.get("type"));
    }
    if q.is("repeat", "1") {
        v.set("mode", "repeat");
        if q.has("years") {
            v.set("repeat_every", q.get("years"));
            v.set("repeat_unit", "year");
        } else if q.has("months") {
            v.set("repeat_every", q.get("months"));
            v.set("repeat_unit", "month");
        }
        if target == "service" && !q.has("years") {
            v.set("repeat_distance", "5000");
        }
    } else {
        v.set("mode", "once");
        v.set("repeat_unit", "month");
    }
    form_page(&state, ctx, None, v, FormErrors::default()).await
}

pub async fn edit_page(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let r = reminder::get(&mut tx, id).await?;
    tx.commit().await?;
    ctx.vehicle(r.vehicle_id)?;
    let mut v = FormValues::default();
    v.set("vehicle", r.vehicle_id.to_string());
    v.set("target", r.target_kind.clone());
    v.set(if r.target_kind == "service" { "type_service" } else { "type_expense" }, r.type_id.to_string());
    v.set("mode", if r.repeat { "repeat" } else { "once" });
    if let Some(o) = r.due_odometer {
        v.set("due_odometer", o.normalize().to_string());
    }
    if let Some(d) = r.due_date {
        v.set("due_date", d.format("%Y-%m-%d").to_string());
    }
    if let Some(o) = r.repeat_distance {
        v.set("repeat_distance", o.normalize().to_string());
    }
    if let Some(n) = r.repeat_every {
        v.set("repeat_every", n.to_string());
    }
    v.set("repeat_unit", r.repeat_unit.clone().unwrap_or_else(|| "month".into()));
    v.set("notes", r.notes.clone().unwrap_or_default());
    form_page(&state, ctx, Some(id), v, FormErrors::default()).await
}

async fn save(state: AppState, ctx: Ctx, jar: CookieJar, id: Option<Uuid>, v: FormValues) -> AppResult<Response> {
    let mut r = Reader::new(&v);
    let vehicle_id = r.uuid("vehicle").filter(|id| ctx.vehicles.iter().any(|x| x.id == *id));
    if vehicle_id.is_none() {
        r.errors.add("vehicle", "Elige un vehículo.");
    }
    let target = if v.is("target", "service") { "service" } else { "expense" };
    let (type_key, type_kind) =
        if target == "service" { ("type_service", CatalogKind::ServiceType) } else { ("type_expense", CatalogKind::ExpenseType) };
    let type_id = r.uuid(type_key);
    let repeat = v.is("mode", "repeat");
    let mut due_odometer = r.non_negative("due_odometer").map(|o| o.round_dp(1));
    let mut due_date = r.date("due_date");
    let repeat_distance = if repeat { r.non_negative("repeat_distance").filter(|d| !d.is_zero()) } else { None };
    let repeat_every = if repeat { r.int("repeat_every").filter(|n| *n > 0) } else { None };
    let repeat_unit = if repeat_every.is_some() { RepeatUnit::parse(v.get("repeat_unit")) } else { None };
    if repeat && repeat_distance.is_none() && repeat_every.is_none() {
        r.errors.add("repeat_distance", "Indica cada cuánta distancia o cada cuánto tiempo se repite.");
    }
    let notes = v.text("notes");
    let mut errors = r.finish();

    let mut tx = ctx.tx(&state.db).await?;
    let valid_type = match type_id {
        Some(t) => catalog::get(&mut tx, t).await.ok().filter(|i| i.kind == type_kind.as_str()).map(|i| i.id),
        None => None,
    };
    if valid_type.is_none() {
        errors.add(type_key, "Elige el tipo.");
    }
    // Si se repite y no se indicó el próximo vencimiento, se calcula desde el último registro.
    if errors.is_empty() && repeat && due_odometer.is_none() && due_date.is_none() {
        let (vid, tid) = (vehicle_id.expect("validado"), valid_type.expect("validado"));
        let last = entry::last_of_type(&mut tx, vid, tid).await?;
        let base_odo = match last.as_ref().and_then(|(_, o)| *o) {
            Some(o) => Some(o),
            None => vehicle::last_odometer(&mut tx, vid).await?,
        };
        let base_date = last.map(|(at, _)| ctx.fmt.local_date(&at)).unwrap_or_else(|| ctx.fmt.today());
        let (odo, date) = rem::next_due(
            base_odo.and_then(|o| o.to_f64()),
            base_date,
            repeat_distance.and_then(|d| d.to_f64()),
            repeat_every,
            repeat_unit,
        );
        due_odometer = odo.and_then(Decimal::from_f64).map(|d| d.round_dp(1));
        due_date = date;
    }
    if errors.is_empty() && due_odometer.is_none() && due_date.is_none() {
        errors.add("due_odometer", "Indica el odómetro o la fecha del próximo vencimiento.");
    }
    if errors.any() {
        tx.rollback().await?;
        return form_page(&state, ctx, id, v, errors).await;
    }
    let input = ReminderInput {
        vehicle_id: vehicle_id.expect("validado"),
        target_kind: target.to_string(),
        type_id: valid_type.expect("validado"),
        repeat,
        due_odometer,
        due_date,
        repeat_distance,
        repeat_every,
        repeat_unit,
        notes,
    };
    reminder::save(&mut tx, ctx.account.id, id, ctx.member.id, &input).await?;
    tx.commit().await?;
    Ok(done(jar, if id.is_some() { "Recordatorio actualizado." } else { "Recordatorio creado." }, "/reminders").into_response())
}

pub async fn create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::Create)?;
    save(state, ctx, jar, None, FormValues::new(pairs)).await
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let r = reminder::get(&mut tx, id).await?;
    tx.commit().await?;
    ctx.vehicle(r.vehicle_id)?;
    save(state, ctx, jar, Some(id), FormValues::new(pairs)).await
}

pub async fn delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Reminder, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let r = reminder::get(&mut tx, id).await?;
    if ctx.vehicle(r.vehicle_id).is_err() {
        return Err(AppError::NotFound);
    }
    reminder::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(done(jar, "Recordatorio borrado.", "/reminders").into_response())
}
