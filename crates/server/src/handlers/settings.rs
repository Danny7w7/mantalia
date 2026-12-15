//! Configuración: cuenta, mi usuario, listas, perfiles, formularios, archivos y auditoría.

use askama::Template;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, Json};
use axum_extra::extract::CookieJar;
use chrono::{DateTime, Utc};
use mantalia_core::checklist::{FieldKind, Question};
use mantalia_core::format::{CurrencyDisplay, DateFormat, MoneyFormat, NumberFormat};
use mantalia_core::permissions::{Action, DataScope, Group, Module, Permissions, Rights, VehicleScope};
use mantalia_core::units::{ConsumptionUnit, FuelKind, QuantityUnit};
use rust_decimal_macros::dec;
use uuid::Uuid;

use super::{done, render};
use crate::auth::{self, Ctx};
use crate::error::{in_use_error, sentence, AppError, AppResult};
use crate::forms::{valid_email, FormErrors, FormValues, Reader};
use crate::models::account::{self, Country, Settings};
use crate::models::catalog::{self, CatalogItem, CatalogKind, NewItem};
use crate::models::entry::EntryKind;
use crate::models::{attachment, form, member, user};
use crate::views::Opt;
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

/// Enlace del menú lateral de configuración.
pub struct SideLink {
    pub url: String,
    pub label: &'static str,
    pub active: bool,
}

fn side(ctx: &Ctx, current: &str) -> Vec<SideLink> {
    let mut out = Vec::new();
    let mut push = |url: &str, label: &'static str| {
        out.push(SideLink { url: url.to_string(), label, active: url == current });
    };
    push("/settings/account", "Mi usuario");
    if ctx.is_admin() {
        push("/settings", "Cuenta y unidades");
    }
    for k in CatalogKind::ALL {
        if ctx.can(k.module(), Action::View) {
            let url = format!("/settings/list/{}", k.slug());
            out.push(SideLink { active: url == current, url, label: k.plural() });
        }
    }
    let mut push = |url: &str, label: &'static str| {
        out.push(SideLink { url: url.to_string(), label, active: url == current });
    };
    if ctx.can(Module::Profiles, Action::View) {
        push("/settings/profiles", "Perfiles de acceso");
    }
    if ctx.can(Module::Forms, Action::View) {
        push("/settings/forms", "Formularios de checklist");
    }
    if ctx.is_admin() {
        push("/settings/files", "Archivos y almacenamiento");
        push("/settings/audit", "Historial de cambios");
    }
    push("/accounts", "Mis cuentas");
    out
}

// ---------------------------------------------------------------------------
// Cuenta y unidades
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "settings/general.html")]
struct GeneralPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    v: FormValues,
    errors: FormErrors,
    countries: Vec<Country>,
    timezones: Vec<&'static str>,
    volume_units: Vec<Opt>,
    gas_units: Vec<Opt>,
    consumption_units: Vec<Opt>,
    date_formats: Vec<Opt>,
    number_formats: Vec<Opt>,
    currency_displays: Vec<Opt>,
}

async fn general_render(state: &AppState, ctx: Ctx, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let countries = account::countries(&mut tx).await?;
    tx.commit().await?;
    let today = ctx.fmt.today();
    let currency = ctx.fmt.currency().to_string();
    let page = GeneralPage {
        nav: "settings",
        side: side(&ctx, "/settings"),
        countries,
        timezones: chrono_tz::TZ_VARIANTS.iter().map(|t| t.name()).collect(),
        volume_units: QuantityUnit::VOLUME.iter().map(|u| Opt::new(u.as_str(), u.name())).collect(),
        gas_units: QuantityUnit::GAS.iter().map(|u| Opt::new(u.as_str(), u.name())).collect(),
        consumption_units: ConsumptionUnit::ALL.iter().map(|u| Opt::new(u.as_str(), u.name())).collect(),
        date_formats: DateFormat::ALL
            .iter()
            .map(|f| Opt::new(f.as_str(), mantalia_core::format::date(today, *f)))
            .collect(),
        number_formats: NumberFormat::ALL.iter().map(|f| Opt::new(f.as_str(), f.example())).collect(),
        currency_displays: CurrencyDisplay::ALL
            .iter()
            .map(|d| {
                let m = MoneyFormat { currency: currency.clone(), number: ctx.fmt.number, display: *d, show_decimals: true };
                Opt::new(d.as_str(), m.format(dec!(1234.5)))
            })
            .collect(),
        v,
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn general_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require_admin()?;
    let a = &ctx.account;
    let mut v = FormValues::default();
    v.set("name", a.name.clone());
    v.set("country", a.country_code.trim());
    v.set("currency", a.currency_code.trim());
    v.set("timezone", a.timezone.clone());
    v.set("volume_unit", a.volume_unit.clone());
    v.set("gas_unit", a.gas_unit.clone());
    v.set("consumption_unit", a.consumption_unit.clone());
    v.set("average_display", a.average_display.clone());
    v.set("reminder_advance_distance", a.reminder_advance_distance.to_string());
    v.set("reminder_advance_days", a.reminder_advance_days.to_string());
    v.set("date_format", a.date_format.clone());
    v.set("number_format", a.number_format.clone());
    v.set("currency_display", a.currency_display.clone());
    if a.show_money_decimals {
        v.set("show_money_decimals", "on");
    }
    if a.three_decimal_volume {
        v.set("three_decimal_volume", "on");
    }
    general_render(&state, ctx, v, FormErrors::default()).await
}

pub async fn general_save(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require_admin()?;
    let v = FormValues::new(pairs);
    let mut r = Reader::new(&v);
    let name = r.required("name", "el nombre");
    let currency = v.get("currency").trim().to_uppercase();
    if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) {
        r.errors.add("currency", "Usa el código de 3 letras (COP, USD, EUR…).");
    }
    let timezone = v.get("timezone").to_string();
    if timezone.parse::<chrono_tz::Tz>().is_err() {
        r.errors.add("timezone", "Zona horaria inválida.");
    }
    let advance_distance = r.int("reminder_advance_distance").unwrap_or(150).clamp(0, 100_000);
    let advance_days = r.int("reminder_advance_days").unwrap_or(3).clamp(0, 365);
    let mut errors = r.finish();
    let mut tx = ctx.tx(&state.db).await?;
    if account::country(&mut tx, v.get("country")).await?.is_none() {
        errors.add("country", "Elige un país.");
    }
    if errors.any() {
        tx.rollback().await?;
        return general_render(&state, ctx, v, errors).await;
    }
    let pick = |key: &str, allowed: &[&str], default: &str| -> String {
        let val = v.get(key);
        if allowed.contains(&val) { val.to_string() } else { default.to_string() }
    };
    let s = Settings {
        name,
        country_code: v.get("country").to_string(),
        currency_code: currency,
        timezone,
        volume_unit: pick("volume_unit", &["l", "gal_us", "gal_imp"], "l"),
        gas_unit: pick("gas_unit", &["kg", "m3", "gge"], "kg"),
        consumption_unit: ConsumptionUnit::parse(v.get("consumption_unit")).unwrap_or(ConsumptionUnit::KmL).as_str().to_string(),
        average_display: pick("average_display", &["cycle_start", "cycle_end"], "cycle_end"),
        reminder_advance_distance: advance_distance,
        reminder_advance_days: advance_days,
        date_format: DateFormat::parse(v.get("date_format")).as_str().to_string(),
        number_format: NumberFormat::parse(v.get("number_format")).as_str().to_string(),
        currency_display: CurrencyDisplay::parse(v.get("currency_display")).as_str().to_string(),
        show_money_decimals: v.checked("show_money_decimals"),
        three_decimal_volume: v.checked("three_decimal_volume"),
    };
    account::update_settings(&mut tx, ctx.account.id, &s).await?;
    tx.commit().await?;
    Ok(done(jar, "Configuración guardada.", "/settings").into_response())
}

// ---------------------------------------------------------------------------
// Mi usuario
// ---------------------------------------------------------------------------

#[derive(Template)]
#[template(path = "settings/account.html")]
struct AccountPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    v: FormValues,
    errors: FormErrors,
    owned: Vec<String>,
}

async fn account_render(state: &AppState, ctx: Ctx, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let owned = account::for_user(&mut tx, ctx.user.id).await?.into_iter().filter(|a| a.is_owner).map(|a| a.name).collect();
    tx.commit().await?;
    let page = AccountPage { nav: "settings", side: side(&ctx, "/settings/account"), v, errors, owned, ctx };
    Ok(render(&page)?.into_response())
}

pub async fn account_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    let mut v = FormValues::default();
    let m = &ctx.member;
    v.set("name", ctx.user.name.clone());
    v.set("email", ctx.user.email.clone());
    v.set("phone", m.phone.clone().unwrap_or_default());
    v.set("license_number", m.license_number.clone().unwrap_or_default());
    v.set("license_category", m.license_category.clone().unwrap_or_default());
    v.set("license_expires_on", m.license_expires_on.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default());
    account_render(&state, ctx, v, FormErrors::default()).await
}

pub async fn account_save(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut r = Reader::new(&v);
    let name = r.required("name", "el nombre");
    let email = v.get("email").trim().to_lowercase();
    if !valid_email(&email) {
        r.errors.add("email", "Correo inválido.");
    }
    let expires = r.date("license_expires_on");
    let mut errors = r.finish();
    let mut tx = ctx.tx(&state.db).await?;
    if errors.is_empty() && email != ctx.user.email {
        if user::by_email(&mut tx, &email).await?.is_some() {
            errors.add("email", "Ese correo ya está en uso.");
        }
    }
    if errors.any() {
        tx.rollback().await?;
        return account_render(&state, ctx, v, errors).await;
    }
    user::update_profile(&mut tx, ctx.user.id, &name, &email).await?;
    member::update_personal(
        &mut tx,
        ctx.account.id,
        ctx.member.id,
        &name,
        &email,
        v.text("phone").as_deref(),
        v.text("license_number").as_deref(),
        v.text("license_category").as_deref(),
        expires,
    )
    .await?;
    tx.commit().await?;
    Ok(done(jar, "Tus datos se guardaron.", "/settings/account").into_response())
}

pub async fn password_save(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut errors = FormErrors::default();
    let ok = ctx.user.password_hash.as_deref().map(|h| auth::verify_password(v.get("current"), h)).unwrap_or(false);
    if !ok {
        errors.add("current", "La contraseña actual no coincide.");
    }
    if v.get("password").chars().count() < 8 {
        errors.add("password", "Usa al menos 8 caracteres.");
    }
    if v.get("password") != v.get("password2") {
        errors.add("password2", "Las contraseñas no coinciden.");
    }
    if errors.any() {
        let mut fv = FormValues::default();
        fv.set("name", ctx.user.name.clone());
        fv.set("email", ctx.user.email.clone());
        return account_render(&state, ctx, fv, errors).await;
    }
    let hash = auth::hash_password(v.get("password"))?;
    let mut tx = ctx.tx(&state.db).await?;
    user::set_password(&mut tx, ctx.user.id, &hash).await?;
    // Cierra las demás sesiones.
    sqlx::query("DELETE FROM sessions WHERE user_id = $1 AND token_hash <> $2")
        .bind(ctx.user.id)
        .bind(&ctx.token_hash)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(done(jar, "Contraseña actualizada. Se cerraron tus otras sesiones.", "/settings/account").into_response())
}

pub async fn delete_account(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let ok = ctx.user.password_hash.as_deref().map(|h| auth::verify_password(v.get("password"), h)).unwrap_or(false);
    if !ok || !v.checked("confirm") {
        let mut errors = FormErrors::default();
        errors.add("delete_password", "Escribe tu contraseña y marca la confirmación.");
        let mut fv = FormValues::default();
        fv.set("name", ctx.user.name.clone());
        fv.set("email", ctx.user.email.clone());
        return account_render(&state, ctx, fv, errors).await;
    }
    let mut tx = crate::db::scoped(&state.db, None, Some(ctx.user.id)).await?;
    let owned: Vec<Uuid> = account::for_user(&mut tx, ctx.user.id).await?.into_iter().filter(|a| a.is_owner).map(|a| a.id).collect();
    tx.commit().await?;
    for id in &owned {
        let mut tx = crate::db::scoped(&state.db, Some(*id), Some(ctx.user.id)).await?;
        account::delete(&mut tx, *id).await?;
        tx.commit().await?;
        let _ = tokio::fs::remove_dir_all(state.config.upload_dir.join(id.to_string())).await;
    }
    sqlx::query("DELETE FROM users WHERE id = $1").bind(ctx.user.id).execute(&state.db).await?;
    let jar = jar.add(auth::removal_cookie());
    Ok((jar, Redirect::to("/")).into_response())
}

// ---------------------------------------------------------------------------
// Listas (combustibles, gasolineras, lugares, tipos, razones y métodos de pago)
// ---------------------------------------------------------------------------

pub struct CatalogRow {
    pub id: String,
    pub name: String,
    pub address: String,
    pub fuel_kind: &'static str,
    pub fuel_label: &'static str,
    pub separate_average: bool,
    pub active: bool,
}

#[derive(Template)]
#[template(path = "settings/catalog.html")]
struct CatalogPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    slug: &'static str,
    title: &'static str,
    description: &'static str,
    has_address: bool,
    is_fuel: bool,
    rows: Vec<CatalogRow>,
    fuel_kinds: Vec<Opt>,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
    errors: FormErrors,
    v: FormValues,
}

async fn catalog_render(state: &AppState, ctx: Ctx, kind: CatalogKind, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let items = catalog::list(&mut tx, kind, false).await?;
    tx.commit().await?;
    let rows = items
        .iter()
        .map(|i: &CatalogItem| CatalogRow {
            id: i.id.to_string(),
            name: i.name.clone(),
            address: i.address_text().to_string(),
            fuel_kind: i.fuel().as_str(),
            fuel_label: i.fuel_label(),
            separate_average: i.separate_average,
            active: i.active,
        })
        .collect();
    let module = kind.module();
    let page = CatalogPage {
        nav: "settings",
        side: side(&ctx, &format!("/settings/list/{}", kind.slug())),
        slug: kind.slug(),
        title: kind.plural(),
        description: kind.description(),
        has_address: kind.has_address(),
        is_fuel: kind.is_fuel(),
        rows,
        fuel_kinds: FuelKind::ALL.iter().map(|f| Opt::new(f.as_str(), f.name())).collect(),
        can_create: ctx.can(module, Action::Create),
        can_edit: ctx.can(module, Action::Edit),
        can_delete: ctx.can(module, Action::Delete),
        errors,
        v,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

fn catalog_kind(slug: &str) -> AppResult<CatalogKind> {
    CatalogKind::from_slug(slug).ok_or(AppError::NotFound)
}

pub async fn catalog_page(State(state): State<AppState>, ctx: Ctx, Path(kind): Path<String>) -> AppResult<Response> {
    let kind = catalog_kind(&kind)?;
    ctx.require(kind.module(), Action::View)?;
    let mut v = FormValues::default();
    v.set("fuel_kind", "liquid");
    catalog_render(&state, ctx, kind, v, FormErrors::default()).await
}

pub async fn catalog_create(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(kind): Path<String>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    let kind = catalog_kind(&kind)?;
    ctx.require(kind.module(), Action::Create)?;
    let v = FormValues::new(pairs);
    let name = v.get("name").trim().to_string();
    if name.is_empty() {
        let mut errors = FormErrors::default();
        errors.add("name", "Escribe un nombre.");
        return catalog_render(&state, ctx, kind, v, errors).await;
    }
    let address = v.text("address");
    let mut tx = ctx.tx(&state.db).await?;
    let result = catalog::insert(
        &mut tx,
        ctx.account.id,
        NewItem {
            kind,
            name: &name,
            address: address.as_deref().filter(|_| kind.has_address()),
            fuel_kind: kind.is_fuel().then(|| FuelKind::parse(v.get("fuel_kind")).unwrap_or(FuelKind::Liquid)),
            separate_average: kind.is_fuel() && v.checked("separate_average"),
            system_key: None,
        },
    )
    .await;
    if let Err(e) = result {
        tx.rollback().await?;
        let mut errors = FormErrors::default();
        errors.add("name", sentence(&in_use_error(e, kind.with_article()).to_string()));
        return catalog_render(&state, ctx, kind, v, errors).await;
    }
    tx.commit().await?;
    Ok(done(jar, &format!("«{name}» agregado."), &format!("/settings/list/{}", kind.slug())).into_response())
}

pub async fn catalog_update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path((kind, id)): Path<(String, Uuid)>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    let kind = catalog_kind(&kind)?;
    ctx.require(kind.module(), Action::Edit)?;
    let v = FormValues::new(pairs);
    let name = v.get("name").trim().to_string();
    let back = format!("/settings/list/{}", kind.slug());
    if name.is_empty() {
        return Ok(done(jar, "El nombre no puede quedar vacío.", &back).into_response());
    }
    let mut tx = ctx.tx(&state.db).await?;
    let item = catalog::get(&mut tx, id).await?;
    if item.kind != kind.as_str() {
        return Err(AppError::NotFound);
    }
    let address = v.text("address");
    let result = catalog::update(
        &mut tx,
        id,
        &name,
        address.as_deref().filter(|_| kind.has_address()),
        kind.is_fuel().then(|| FuelKind::parse(v.get("fuel_kind")).unwrap_or(FuelKind::Liquid)),
        kind.is_fuel() && v.checked("separate_average"),
        v.checked("active"),
    )
    .await;
    if let Err(e) = result {
        tx.rollback().await?;
        return Ok(done(jar, &format!("No se guardó: {}.", in_use_error(e, kind.with_article())), &back).into_response());
    }
    tx.commit().await?;
    Ok(done(jar, &format!("«{name}» actualizado."), &back).into_response())
}

pub async fn catalog_delete(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path((kind, id)): Path<(String, Uuid)>,
) -> AppResult<Response> {
    let kind = catalog_kind(&kind)?;
    ctx.require(kind.module(), Action::Delete)?;
    let back = format!("/settings/list/{}", kind.slug());
    let mut tx = ctx.tx(&state.db).await?;
    let item = catalog::get(&mut tx, id).await?;
    if item.kind != kind.as_str() {
        return Err(AppError::NotFound);
    }
    if let Err(e) = catalog::delete(&mut tx, id).await {
        tx.rollback().await?;
        let msg = in_use_error(e, &format!("«{}»", item.name)).to_string();
        let mut c = msg.chars();
        let msg = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        return Ok(done(jar, &format!("{msg}."), &back).into_response());
    }
    tx.commit().await?;
    Ok(done(jar, &format!("«{}» borrado.", item.name), &back).into_response())
}

/// "Agregar nuevo" desde un formulario de registro. Responde JSON.
pub async fn quick_add(State(state): State<AppState>, ctx: Ctx, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let kind = catalog_kind(v.get("kind"))?;
    if !ctx.can(kind.module(), Action::Create) {
        return Ok((StatusCode::FORBIDDEN, Json(serde_json::json!({"error": "No tienes permiso para agregar."}))).into_response());
    }
    let name = v.get("name").trim().to_string();
    if name.is_empty() || name.chars().count() > 120 {
        return Ok((StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": "Nombre inválido."}))).into_response());
    }
    let mut tx = ctx.tx(&state.db).await?;
    let id = catalog::find_or_create(&mut tx, ctx.account.id, kind, &name).await?;
    tx.commit().await?;
    Ok(Json(serde_json::json!({"id": id, "name": name})).into_response())
}

// ---------------------------------------------------------------------------
// Perfiles de acceso
// ---------------------------------------------------------------------------

pub struct ProfileItem {
    pub id: String,
    pub name: String,
    pub description: &'static str,
    pub system: bool,
    pub scope: &'static str,
    pub data: &'static str,
    pub members: i64,
}

#[derive(Template)]
#[template(path = "settings/profiles.html")]
struct ProfilesPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    items: Vec<ProfileItem>,
    can_create: bool,
}

pub async fn profiles_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let profiles = member::profiles(&mut tx).await?;
    let counts: Vec<(Uuid, i64)> = sqlx::query_as("SELECT profile_id, count(*) FROM members GROUP BY profile_id").fetch_all(&mut *tx).await?;
    tx.commit().await?;
    let items = profiles
        .iter()
        .map(|p| ProfileItem {
            id: p.id.to_string(),
            name: p.name.clone(),
            description: p.description(),
            system: p.is_system(),
            scope: p.vehicle_scope().label(),
            data: p.data_scope().label(),
            members: counts.iter().find(|(id, _)| *id == p.id).map(|(_, n)| *n).unwrap_or(0),
        })
        .collect();
    let page = ProfilesPage {
        nav: "settings",
        side: side(&ctx, "/settings/profiles"),
        items,
        can_create: ctx.can(Module::Profiles, Action::Create),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub struct PermCell {
    pub name: String,
    pub checked: bool,
    pub enabled: bool,
}

pub struct PermRow {
    pub label: &'static str,
    pub cells: Vec<PermCell>,
}

pub struct PermGroup {
    pub title: &'static str,
    pub rows: Vec<PermRow>,
}

#[derive(Template)]
#[template(path = "settings/profile_form.html")]
struct ProfileFormPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    action: String,
    editing: bool,
    readonly: bool,
    can_delete: bool,
    name: String,
    vehicle_scope: &'static str,
    data_scope: &'static str,
    groups: Vec<PermGroup>,
    errors: FormErrors,
}

fn perm_groups(p: &Permissions) -> Vec<PermGroup> {
    [(Group::Records, "Registros"), (Group::Catalogs, "Listas"), (Group::Admin, "Administración")]
        .into_iter()
        .map(|(g, title)| PermGroup {
            title,
            rows: Module::ALL
                .iter()
                .filter(|m| m.group() == g)
                .map(|m| PermRow {
                    label: m.label(),
                    cells: Action::ALL
                        .iter()
                        .map(|a| PermCell {
                            name: format!("perm_{}_{}", m.as_str(), a.as_str()),
                            checked: p.can(*m, *a),
                            enabled: !m.view_only() || *a == Action::View,
                        })
                        .collect(),
                })
                .collect(),
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn profile_render(
    ctx: Ctx,
    id: Option<Uuid>,
    readonly: bool,
    name: String,
    vs: VehicleScope,
    ds: DataScope,
    p: &Permissions,
    errors: FormErrors,
) -> AppResult<Response> {
    let page = ProfileFormPage {
        nav: "settings",
        side: side(&ctx, "/settings/profiles"),
        action: id.map(|id| format!("/settings/profiles/{id}")).unwrap_or_else(|| "/settings/profiles/new".into()),
        editing: id.is_some(),
        readonly: readonly || !ctx.can(Module::Profiles, if id.is_some() { Action::Edit } else { Action::Create }),
        can_delete: id.is_some() && !readonly && ctx.can(Module::Profiles, Action::Delete),
        name,
        vehicle_scope: vs.as_str(),
        data_scope: ds.as_str(),
        groups: perm_groups(p),
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn profile_new(ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::Create)?;
    profile_render(ctx, None, false, String::new(), VehicleScope::Assigned, DataScope::Own, &Permissions::driver(), FormErrors::default())
}

pub async fn profile_edit(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let p = member::profile(&mut tx, id).await?;
    tx.commit().await?;
    let perms = p.permissions.0.clone();
    profile_render(ctx, Some(id), p.is_system(), p.name.clone(), p.vehicle_scope(), p.data_scope(), &perms, FormErrors::default())
}

fn parse_permissions(v: &FormValues) -> Permissions {
    let mut p = Permissions::default();
    for m in Module::ALL {
        let has = |a: Action| v.checked(&format!("perm_{}_{}", m.as_str(), a.as_str()));
        let mut r = Rights { view: has(Action::View), create: has(Action::Create), edit: has(Action::Edit), delete: has(Action::Delete) };
        if m.view_only() {
            r = Rights { view: r.view, ..Rights::NONE };
        }
        // Sin "ver" no tiene sentido lo demás.
        if r.create || r.edit || r.delete {
            r.view = true;
        }
        p.set(m, r);
    }
    p
}

async fn profile_save(state: AppState, ctx: Ctx, jar: CookieJar, id: Option<Uuid>, pairs: Vec<(String, String)>) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let name = v.get("name").trim().to_string();
    let vs = VehicleScope::parse(v.get("vehicle_scope"));
    let ds = DataScope::parse(v.get("data_scope"));
    let perms = parse_permissions(&v);
    if name.is_empty() {
        let mut errors = FormErrors::default();
        errors.add("name", "Escribe un nombre.");
        return profile_render(ctx, id, false, name, vs, ds, &perms, errors);
    }
    if !ctx.can_grant_rights(vs, ds, &perms) {
        let mut errors = FormErrors::default();
        errors.add("name", "No puedes dar más permisos de los que tienes.");
        return profile_render(ctx, id, false, name, vs, ds, &perms, errors);
    }
    let mut tx = ctx.tx(&state.db).await?;
    // Los nombres no distinguen mayúsculas.
    let taken: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM profiles WHERE lower(name) = lower($1) AND ($2::uuid IS NULL OR id <> $2))")
        .bind(&name)
        .bind(id)
        .fetch_one(&mut *tx)
        .await?;
    if taken {
        tx.rollback().await?;
        let mut errors = FormErrors::default();
        errors.add("name", "Ya existe un perfil con ese nombre.");
        return profile_render(ctx, id, false, name, vs, ds, &perms, errors);
    }
    let result = match id {
        Some(id) => {
            let p = member::profile(&mut tx, id).await?;
            if p.is_system() || !ctx.can_grant(&p) {
                return Err(AppError::Forbidden);
            }
            member::update_profile(&mut tx, id, &name, vs, ds, &perms).await.map(|_| id)
        }
        None => member::insert_profile(&mut tx, ctx.account.id, None, &name, vs, ds, &perms).await,
    };
    if let Err(e) = result {
        tx.rollback().await?;
        let mut errors = FormErrors::default();
        errors.add("name", sentence(&in_use_error(e, "el perfil").to_string()));
        return profile_render(ctx, id, false, name, vs, ds, &perms, errors);
    }
    tx.commit().await?;
    Ok(done(jar, "Perfil guardado.", "/settings/profiles").into_response())
}

pub async fn profile_create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::Create)?;
    profile_save(state, ctx, jar, None, pairs).await
}

pub async fn profile_update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::Edit)?;
    profile_save(state, ctx, jar, Some(id), pairs).await
}

pub async fn profile_delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Profiles, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let p = member::profile(&mut tx, id).await?;
    if p.is_system() || !ctx.can_grant(&p) {
        return Err(AppError::Forbidden);
    }
    if member::delete_profile(&mut tx, id).await.is_err() {
        tx.rollback().await?;
        return Ok(done(jar, "No se puede borrar: hay usuarios con este perfil. Cámbiales el perfil primero.", "/settings/profiles").into_response());
    }
    tx.commit().await?;
    Ok(done(jar, "Perfil borrado.", "/settings/profiles").into_response())
}

// ---------------------------------------------------------------------------
// Formularios de checklist
// ---------------------------------------------------------------------------

pub struct FormItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub questions: usize,
    pub uses: i64,
    pub active: bool,
}

#[derive(Template)]
#[template(path = "settings/forms.html")]
struct FormsPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    items: Vec<FormItem>,
    can_create: bool,
}

pub async fn forms_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let forms = form::list(&mut tx, false).await?;
    tx.commit().await?;
    let items = forms
        .into_iter()
        .map(|f| FormItem {
            id: f.id.to_string(),
            title: f.title,
            description: f.description.unwrap_or_default(),
            questions: f.questions.0.len(),
            uses: f.uses,
            active: f.active,
        })
        .collect();
    let page = FormsPage { nav: "settings", side: side(&ctx, "/settings/forms"), items, can_create: ctx.can(Module::Forms, Action::Create), ctx };
    Ok(render(&page)?.into_response())
}

#[derive(Template)]
#[template(path = "settings/form_builder.html")]
struct FormBuilderPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    action: String,
    editing: bool,
    readonly: bool,
    can_delete: bool,
    title: String,
    description: String,
    active: bool,
    questions_json: String,
    kinds: Vec<Opt>,
    errors: FormErrors,
}

#[allow(clippy::too_many_arguments)]
fn builder_render(
    ctx: Ctx,
    id: Option<Uuid>,
    title: String,
    description: String,
    active: bool,
    questions: &[Question],
    errors: FormErrors,
) -> AppResult<Response> {
    let page = FormBuilderPage {
        nav: "settings",
        side: side(&ctx, "/settings/forms"),
        action: id.map(|id| format!("/settings/forms/{id}")).unwrap_or_else(|| "/settings/forms/new".into()),
        editing: id.is_some(),
        readonly: !ctx.can(Module::Forms, if id.is_some() { Action::Edit } else { Action::Create }),
        can_delete: id.is_some() && ctx.can(Module::Forms, Action::Delete),
        title,
        description,
        active,
        questions_json: serde_json::to_string(questions).unwrap_or_else(|_| "[]".into()),
        kinds: FieldKind::ALL.iter().map(|k| Opt::new(k.as_str(), k.label())).collect(),
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn form_new(ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Create)?;
    let q = vec![Question {
        id: "q1".into(),
        label: String::new(),
        kind: FieldKind::Radio,
        required: true,
        options: vec!["Bien".into(), "Con problemas".into()],
    }];
    builder_render(ctx, None, String::new(), String::new(), true, &q, FormErrors::default())
}

pub async fn form_edit(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let f = form::get(&mut tx, id).await?;
    tx.commit().await?;
    builder_render(ctx, Some(id), f.title, f.description.unwrap_or_default(), f.active, &f.questions.0, FormErrors::default())
}

fn parse_questions(raw: &str, errors: &mut FormErrors) -> Vec<Question> {
    let mut qs: Vec<Question> = match serde_json::from_str(raw) {
        Ok(q) => q,
        Err(_) => {
            errors.add("questions", "No se pudieron leer las preguntas.");
            return vec![];
        }
    };
    let mut seen = std::collections::HashSet::new();
    for (i, q) in qs.iter_mut().enumerate() {
        q.label = q.label.trim().to_string();
        q.options = q.options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
        if q.id.trim().is_empty() || !seen.insert(q.id.clone()) {
            q.id = format!("q{}", Uuid::now_v7().simple());
            seen.insert(q.id.clone());
        }
        if q.label.is_empty() {
            errors.add("questions", format!("La pregunta {} no tiene texto.", i + 1));
        }
        if q.kind.has_options() && q.options.is_empty() {
            errors.add("questions", format!("La pregunta {} necesita al menos una opción.", i + 1));
        }
        if !q.kind.has_options() {
            q.options.clear();
        }
    }
    if qs.is_empty() {
        errors.add("questions", "Agrega al menos una pregunta.");
    }
    qs
}

async fn form_save(state: AppState, ctx: Ctx, jar: CookieJar, id: Option<Uuid>, pairs: Vec<(String, String)>) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut errors = FormErrors::default();
    let title = v.get("title").trim().to_string();
    if title.is_empty() {
        errors.add("title", "Escribe un título.");
    }
    let questions = parse_questions(v.get("questions_json"), &mut errors);
    let description = v.text("description");
    let active = v.checked("active") || id.is_none();
    if errors.any() {
        return builder_render(ctx, id, title, description.unwrap_or_default(), active, &questions, errors);
    }
    let mut tx = ctx.tx(&state.db).await?;
    match id {
        Some(id) => form::update(&mut tx, id, &title, description.as_deref(), &questions, active).await?,
        None => {
            form::insert(&mut tx, ctx.account.id, &title, description.as_deref(), &questions).await?;
        }
    }
    tx.commit().await?;
    Ok(done(jar, "Formulario guardado.", "/settings/forms").into_response())
}

pub async fn form_create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Create)?;
    form_save(state, ctx, jar, None, pairs).await
}

pub async fn form_update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Edit)?;
    form_save(state, ctx, jar, Some(id), pairs).await
}

pub async fn form_delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let f = form::get(&mut tx, id).await?;
    if f.uses > 0 {
        tx.rollback().await?;
        return Ok(done(jar, "Este formulario ya tiene checklists registrados: desactívalo en lugar de borrarlo.", "/settings/forms").into_response());
    }
    form::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(done(jar, "Formulario borrado.", "/settings/forms").into_response())
}

// ---------------------------------------------------------------------------
// Archivos y almacenamiento
// ---------------------------------------------------------------------------

pub struct UsageRow {
    pub label: &'static str,
    pub files: i64,
    pub size: String,
}

pub struct FileRow {
    pub id: String,
    pub entry_id: String,
    pub name: String,
    pub kind: &'static str,
    pub vehicle: String,
    pub date: String,
    pub size: String,
}

#[derive(Template)]
#[template(path = "settings/files.html")]
struct FilesPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    used: String,
    quota: String,
    used_pct: f64,
    usage: Vec<UsageRow>,
    files: Vec<FileRow>,
}

pub async fn files_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let used = attachment::used_bytes(&mut tx).await?;
    let usage = attachment::usage_by_kind(&mut tx).await?;
    let files = attachment::all(&mut tx).await?;
    tx.commit().await?;
    let quota = ctx.account.storage_quota_bytes.max(1);
    let page = FilesPage {
        nav: "settings",
        side: side(&ctx, "/settings/files"),
        used: ctx.fmt.bytes(&used),
        quota: ctx.fmt.bytes(&quota),
        used_pct: (used as f64 / quota as f64 * 100.0).min(100.0),
        usage: usage
            .iter()
            .map(|(k, n, s)| UsageRow {
                label: EntryKind::parse(k).map(|k| k.plural()).unwrap_or("Otros"),
                files: *n,
                size: ctx.fmt.bytes(s),
            })
            .collect(),
        files: files
            .iter()
            .map(|a| FileRow {
                id: a.id.to_string(),
                entry_id: a.entry_id.to_string(),
                name: a.file_name.clone(),
                kind: EntryKind::parse(&a.entry_kind).map(|k| k.label()).unwrap_or(""),
                vehicle: ctx.vehicles.iter().find(|v| v.id == a.vehicle_id).map(|v| v.display()).unwrap_or_default(),
                date: ctx.fmt.date_of(&a.created_at),
                size: ctx.fmt.bytes(&a.size_bytes),
            })
            .collect(),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

// ---------------------------------------------------------------------------
// Historial de cambios (auditoría)
// ---------------------------------------------------------------------------

pub struct AuditRow {
    pub when: String,
    pub who: String,
    pub what: String,
    pub action: &'static str,
    pub action_class: &'static str,
    pub detail: String,
}

#[derive(Template)]
#[template(path = "settings/audit.html")]
struct AuditPage {
    ctx: Ctx,
    nav: &'static str,
    side: Vec<SideLink>,
    rows: Vec<AuditRow>,
}

#[derive(sqlx::FromRow)]
struct AuditDb {
    created_at: DateTime<Utc>,
    user_name: Option<String>,
    table_name: String,
    action: String,
    old_data: Option<serde_json::Value>,
    new_data: Option<serde_json::Value>,
}

fn audit_detail(fmt: &crate::fmt::Fmt, table: &str, data: &serde_json::Value) -> String {
    let s = |k: &str| data.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    let date = |k: &str| crate::forms::parse_date(&s(k)).map(|d| fmt.date(&d)).unwrap_or_default();
    match table {
        "vehicles" => {
            let n = s("name");
            if n.is_empty() { format!("{} {}", s("brand"), s("model")) } else { n }
        }
        "entries" => {
            let kind = EntryKind::parse(&s("kind")).map(|k| k.label()).unwrap_or("Registro");
            match chrono::DateTime::parse_from_rfc3339(&s("occurred_at")) {
                Ok(d) => format!("{kind} del {}", fmt.date_of(&d.with_timezone(&chrono::Utc))),
                Err(_) => kind.to_string(),
            }
        }
        "contracts" => format!("Desde el {}", date("starts_on")),
        "vehicle_documents" => format!("Vence el {}", date("expires_on")),
        "checklist_forms" => s("title"),
        "attachments" => s("file_name"),
        _ => s("name"),
    }
}

pub async fn audit_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = sqlx::query_as::<_, AuditDb>(
        "SELECT l.created_at, u.name AS user_name, l.table_name, l.action, l.old_data, l.new_data
         FROM audit_log l LEFT JOIN users u ON u.id = l.user_id
         WHERE l.account_id = $1 ORDER BY l.id DESC LIMIT 300",
    )
    .bind(ctx.account.id)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let rows = rows
        .iter()
        .map(|r| {
            let what = match r.table_name.as_str() {
                "vehicles" => "Vehículo",
                "entries" => "Registro",
                "reminders" => "Recordatorio",
                "contracts" => "Contrato",
                "vehicle_documents" => "Documento",
                "members" => "Usuario",
                "profiles" => "Perfil",
                "catalog_items" => "Elemento de lista",
                "checklist_forms" => "Formulario",
                "attachments" => "Archivo",
                other => other,
            };
            let (action, action_class) = match r.action.as_str() {
                "INSERT" => ("Creó", "pos"),
                "UPDATE" => ("Cambió", "neutral"),
                _ => ("Borró", "neg"),
            };
            let data = r.new_data.as_ref().or(r.old_data.as_ref());
            AuditRow {
                when: ctx.fmt.datetime(&r.created_at),
                who: r.user_name.clone().unwrap_or_else(|| "Sistema".into()),
                what: what.to_string(),
                action,
                action_class,
                detail: data.map(|d| audit_detail(&ctx.fmt, &r.table_name, d)).unwrap_or_default(),
            }
        })
        .collect();
    let page = AuditPage { nav: "settings", side: side(&ctx, "/settings/audit"), rows, ctx };
    Ok(render(&page)?.into_response())
}
