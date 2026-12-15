//! Vehículos: lista con resumen del mes, alta, edición y activación.

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::response::{IntoResponse, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use chrono::Datelike;
use mantalia_core::permissions::{Action, Module, VehicleScope};
use mantalia_core::units::{DistanceUnit, FuelKind};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{done, render};
use crate::auth::Ctx;
use crate::error::AppResult;
use crate::forms::{FormErrors, FormValues, Reader};
use crate::models::attachment;
use crate::models::entry;
use crate::models::vehicle::{self, CustomField, VehicleInput, VehicleLabel, BRANDS, OWNERSHIP, VEHICLE_TYPES};
use crate::views::Opt;
use crate::{stats, AppState};

type Pairs = Form<Vec<(String, String)>>;

pub struct VehicleItem {
    pub id: String,
    pub name: String,
    pub subtitle: String,
    pub type_label: &'static str,
    pub type_code: String,
    pub plate: String,
    pub details: String,
    pub meter: &'static str,
    pub odometer: String,
    pub cost: String,
    pub income: String,
    pub active: bool,
    pub selected: bool,
}

#[derive(Template)]
#[template(path = "vehicles/list.html")]
struct ListPage {
    ctx: Ctx,
    nav: &'static str,
    items: Vec<VehicleItem>,
    active_count: usize,
    inactive_count: usize,
    show: String,
    month: String,
    show_money: bool,
    total_cost: String,
    total_income: String,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
}

pub async fn list(State(state): State<AppState>, ctx: Ctx, Query(q): Query<Vec<(String, String)>>) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::View)?;
    let q = FormValues::new(q);
    let show = match q.get("show") {
        "inactive" => "inactive",
        "all" => "all",
        _ => "active",
    };
    let ids = ctx.vehicle_ids();
    let today = ctx.fmt.today();
    let from = mantalia_core::period::first_of_month(today);
    let mut tx = ctx.tx(&state.db).await?;
    let rows = vehicle::rows(&mut tx, &ids).await?;
    let odos = vehicle::last_odometers(&mut tx, &ids).await?;
    let show_money = ctx.can(Module::Report, Action::View);
    let flows = if show_money { entry::flows(&mut tx, &ids, Some(from), Some(today), ctx.own_scope()).await? } else { vec![] };
    tx.commit().await?;

    let active_count = rows.iter().filter(|r| r.active).count();
    let inactive_count = rows.len() - active_count;
    let mut total = stats::Money::default();
    let items = rows
        .iter()
        .filter(|r| match show {
            "inactive" => !r.active,
            "all" => true,
            _ => r.active,
        })
        .map(|r| {
            let mut m = stats::Money::default();
            for f in flows.iter().filter(|f| f.vehicle_id == r.id) {
                m.add(f);
                total.add(f);
            }
            let mut details = vec![r.fuel().name().to_string()];
            if r.second_fuel_kind.is_some() {
                details.push("dos tanques".into());
            }
            details.push(r.ownership_label().to_string());
            if let Some(o) = r.owner_name.as_deref().filter(|o| !o.is_empty()) {
                details.push(o.to_string());
            }
            VehicleItem {
                id: r.id.to_string(),
                name: r.name.clone().filter(|n| !n.trim().is_empty()).unwrap_or_else(|| format!("{} {}", r.brand, r.model)),
                subtitle: format!("{} {}{}", r.brand, r.model, r.year.map(|y| format!(" · {y}")).unwrap_or_default()),
                type_label: r.type_label(),
                type_code: r.vehicle_type.clone(),
                plate: r.plate.clone().unwrap_or_default(),
                details: details.join(" · "),
                meter: r.unit().meter_name(),
                odometer: odos.get(&r.id).map(|o| format!("{} {}", ctx.fmt.odo(o), r.unit().label())).unwrap_or_else(|| "Sin lecturas".into()),
                cost: ctx.fmt.money(&m.cost),
                income: if m.income.is_zero() { String::new() } else { ctx.fmt.money(&m.income) },
                active: r.active,
                selected: ctx.is_current(&r.id),
            }
        })
        .collect();
    let page = ListPage {
        nav: "vehicles",
        items,
        active_count,
        inactive_count,
        show: show.to_string(),
        month: mantalia_core::format::month_year(today.year(), today.month()),
        show_money,
        total_cost: ctx.fmt.money(&total.cost),
        total_income: ctx.fmt.money(&total.income),
        can_create: ctx.can(Module::Vehicles, Action::Create),
        can_edit: ctx.can(Module::Vehicles, Action::Edit),
        can_delete: ctx.can(Module::Vehicles, Action::Delete),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub struct CustomRow {
    pub label: String,
    pub value: String,
}

#[derive(Template)]
#[template(path = "vehicles/form.html")]
struct FormPage {
    ctx: Ctx,
    nav: &'static str,
    action: String,
    editing: bool,
    unit_locked: bool,
    v: FormValues,
    errors: FormErrors,
    types: Vec<Opt>,
    ownership: Vec<Opt>,
    fuels: Vec<Opt>,
    units: Vec<Opt>,
    brands: Vec<&'static str>,
    custom: Vec<CustomRow>,
    currency: String,
}

fn form_page(ctx: Ctx, id: Option<Uuid>, unit_locked: bool, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut custom: Vec<CustomRow> = v
        .all("custom_label")
        .iter()
        .zip(v.all("custom_value").iter().chain(std::iter::repeat(&"")))
        .filter(|(l, val)| !l.trim().is_empty() || !val.trim().is_empty())
        .map(|(l, val)| CustomRow { label: l.to_string(), value: val.to_string() })
        .collect();
    if custom.is_empty() {
        custom.push(CustomRow { label: String::new(), value: String::new() });
    }
    let page = FormPage {
        nav: "vehicles",
        action: id.map(|id| format!("/vehicles/{id}")).unwrap_or_else(|| "/vehicles".into()),
        editing: id.is_some(),
        unit_locked,
        types: VEHICLE_TYPES.iter().map(|(c, l)| Opt::new(*c, *l)).collect(),
        ownership: OWNERSHIP.iter().map(|(c, l)| Opt::new(*c, *l)).collect(),
        fuels: FuelKind::ALL.iter().map(|f| Opt::new(f.as_str(), f.name())).collect(),
        units: DistanceUnit::ALL.iter().map(|u| Opt::new(u.as_str(), u.name())).collect(),
        brands: BRANDS.to_vec(),
        custom,
        currency: ctx.fmt.currency().to_string(),
        v,
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn new_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Create)?;
    let mut tx = ctx.tx(&state.db).await?;
    let country = crate::models::account::country(&mut tx, &ctx.account.country_code).await?;
    tx.commit().await?;
    let mut v = FormValues::default();
    v.set("vehicle_type", "car");
    v.set("distance_unit", country.map(|c| c.distance_unit).unwrap_or_else(|| "km".into()));
    v.set("fuel_kind", "liquid");
    v.set("second_fuel_kind", "lpg");
    v.set("ownership", "own");
    v.set("active", "on");
    form_page(ctx, None, false, v, FormErrors::default())
}

pub async fn edit_page(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Edit)?;
    ctx.vehicle(id)?;
    let mut tx = ctx.tx(&state.db).await?;
    let r = vehicle::get(&mut tx, id).await?;
    let locked = vehicle::has_entries(&mut tx, id).await?;
    tx.commit().await?;
    let mut v = FormValues::default();
    let s = |d: Decimal| d.normalize().to_string();
    v.set("vehicle_type", r.vehicle_type.clone());
    v.set("brand", r.brand.clone());
    v.set("model", r.model.clone());
    v.set("year", r.year.map(|y| y.to_string()).unwrap_or_default());
    v.set("name", r.name.clone().unwrap_or_default());
    v.set("plate", r.plate.clone().unwrap_or_default());
    v.set("chassis", r.chassis.clone().unwrap_or_default());
    v.set("vin", r.vin.clone().unwrap_or_default());
    v.set("distance_unit", r.distance_unit.clone());
    v.set("fuel_kind", r.fuel_kind.clone());
    v.set("tank_capacity", r.tank_capacity.map(s).unwrap_or_default());
    if let Some(f) = &r.second_fuel_kind {
        v.set("has_second", "on");
        v.set("second_fuel_kind", f.clone());
    } else {
        v.set("second_fuel_kind", "lpg");
    }
    v.set("second_tank_capacity", r.second_tank_capacity.map(s).unwrap_or_default());
    v.set("ownership", r.ownership.clone());
    v.set("owner_name", r.owner_name.clone().unwrap_or_default());
    v.set("purchase_price", r.purchase_price.map(s).unwrap_or_default());
    v.set("sale_price", r.sale_price.map(s).unwrap_or_default());
    v.set("speed_limit", r.speed_limit.map(|x| x.to_string()).unwrap_or_default());
    v.set("notes", r.notes.clone().unwrap_or_default());
    if r.active {
        v.set("active", "on");
    }
    for f in &r.custom_fields.0 {
        v.push("custom_label", f.label.clone());
        v.push("custom_value", f.value.clone());
    }
    form_page(ctx, Some(id), locked, v, FormErrors::default())
}

fn parse(v: &FormValues) -> (VehicleInput, FormErrors) {
    let mut r = Reader::new(v);
    let vehicle_type = v.get("vehicle_type").to_string();
    if !VEHICLE_TYPES.iter().any(|(c, _)| *c == vehicle_type) {
        r.errors.add("vehicle_type", "Elige el tipo de vehículo.");
    }
    let brand = r.required("brand", "la marca");
    let model = r.required("model", "el modelo");
    let year = r.int("year");
    if let Some(y) = year {
        if !(1900..=2100).contains(&y) {
            r.errors.add("year", "Año inválido.");
        }
    }
    let distance_unit = DistanceUnit::parse(v.get("distance_unit")).unwrap_or(DistanceUnit::Km);
    let fuel_kind = FuelKind::parse(v.get("fuel_kind")).unwrap_or(FuelKind::Liquid);
    let second_fuel_kind = if v.checked("has_second") { FuelKind::parse(v.get("second_fuel_kind")) } else { None };
    let ownership = v.get("ownership").to_string();
    let ownership = if OWNERSHIP.iter().any(|(c, _)| *c == ownership) { ownership } else { "own".into() };
    let custom_fields = v
        .all("custom_label")
        .iter()
        .zip(v.all("custom_value").iter().chain(std::iter::repeat(&"")))
        .filter(|(l, _)| !l.trim().is_empty())
        .map(|(l, val)| CustomField { label: l.trim().to_string(), value: val.trim().to_string() })
        .collect();
    let input = VehicleInput {
        vehicle_type,
        brand,
        model,
        year,
        name: v.text("name"),
        plate: v.text("plate").map(|p| p.to_uppercase()),
        chassis: v.text("chassis"),
        vin: v.text("vin").map(|p| p.to_uppercase()),
        distance_unit,
        fuel_kind,
        tank_capacity: r.non_negative("tank_capacity"),
        second_fuel_kind,
        second_tank_capacity: if second_fuel_kind.is_some() { r.non_negative("second_tank_capacity") } else { None },
        ownership,
        owner_name: v.text("owner_name"),
        purchase_price: r.non_negative("purchase_price"),
        sale_price: r.non_negative("sale_price"),
        speed_limit: r.int("speed_limit"),
        custom_fields,
        notes: v.text("notes"),
        active: v.checked("active"),
    };
    (input, r.finish())
}

pub async fn create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Create)?;
    let v = FormValues::new(pairs);
    let (input, errors) = parse(&v);
    if errors.any() {
        return form_page(ctx, None, false, v, errors);
    }
    let mut tx = ctx.tx(&state.db).await?;
    let id = vehicle::insert(&mut tx, ctx.account.id, &input).await?;
    if ctx.profile.vehicle_scope() == VehicleScope::Assigned {
        vehicle::assign(&mut tx, ctx.account.id, ctx.member.id, id).await?;
    }
    // El vehículo nuevo queda elegido arriba.
    sqlx::query("UPDATE sessions SET vehicle_id = $2 WHERE token_hash = $1")
        .bind(&ctx.token_hash)
        .bind(id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done(jar, &format!("Vehículo «{}» agregado.", input_label(&input)), "/vehicles").into_response())
}

fn input_label(v: &VehicleInput) -> String {
    v.name.clone().unwrap_or_else(|| format!("{} {}", v.brand, v.model))
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Edit)?;
    ctx.vehicle(id)?;
    let v = FormValues::new(pairs);
    let (input, mut errors) = parse(&v);
    let mut tx = ctx.tx(&state.db).await?;
    let current = vehicle::get(&mut tx, id).await?;
    let locked = vehicle::has_entries(&mut tx, id).await?;
    if locked && current.distance_unit != input.distance_unit.as_str() {
        errors.add("distance_unit", "No se puede cambiar: el vehículo ya tiene registros en esta unidad.");
    }
    if errors.any() {
        tx.rollback().await?;
        return form_page(ctx, Some(id), locked, v, errors);
    }
    vehicle::update(&mut tx, id, &input).await?;
    tx.commit().await?;
    Ok(done(jar, "Vehículo actualizado.", "/vehicles").into_response())
}

pub async fn toggle(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Edit)?;
    let v = ctx.vehicle(id)?.clone();
    let mut tx = ctx.tx(&state.db).await?;
    vehicle::set_active(&mut tx, id, !v.active).await?;
    tx.commit().await?;
    let msg = if v.active { format!("«{}» quedó inactivo.", v.label()) } else { format!("«{}» está activo otra vez.", v.label()) };
    Ok(done(jar, &msg, "/vehicles").into_response())
}

pub async fn delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Vehicles, Action::Delete)?;
    let v = ctx.vehicle(id)?.clone();
    let mut tx = ctx.tx(&state.db).await?;
    let keys = attachment::storage_keys_for_vehicle(&mut tx, id).await?;
    vehicle::delete(&mut tx, id).await.map_err(|e| crate::error::in_use_error(e, "el vehículo"))?;
    tx.commit().await?;
    for k in keys {
        if !k.contains("..") {
            let _ = tokio::fs::remove_file(state.config.upload_dir.join(k)).await;
        }
    }
    if ctx.is_current(&id) {
        sqlx::query("UPDATE sessions SET vehicle_id = NULL WHERE token_hash = $1").bind(&ctx.token_hash).execute(&state.db).await?;
    }
    Ok(done(jar, &format!("«{}» y todos sus registros fueron borrados.", v.label()), "/vehicles").into_response())
}
