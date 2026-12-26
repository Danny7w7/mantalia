//! API de la configuración de la cuenta, sus archivos y el historial de cambios.

use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use mantalia_core::format::{CurrencyDisplay, DateFormat, MoneyFormat, NumberFormat};
use mantalia_core::units::{ConsumptionUnit, QuantityUnit};
use rust_decimal_macros::dec;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::changes::FieldChange;
use super::api::{body, required, ApiError};
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::models::account::{self, Settings};
use crate::models::attachment;
use crate::models::entry::EntryKind;
use crate::views::Opt;
use crate::AppState;

// ---------------------------------------------------------------------------
// Cuenta, unidades y formatos
// ---------------------------------------------------------------------------

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Values {
    pub(crate) name: String,
    pub(crate) country: String,
    pub(crate) currency: String,
    pub(crate) time_zone: String,
    pub(crate) volume_unit: String,
    pub(crate) gas_unit: String,
    pub(crate) consumption_unit: String,
    pub(crate) average_display: String,
    pub(crate) advance_distance: i32,
    pub(crate) advance_days: i32,
    pub(crate) date_format: String,
    pub(crate) number_format: String,
    pub(crate) currency_display: String,
    pub(crate) show_money_decimals: bool,
    pub(crate) three_decimal_volume: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CountryOption {
    code: String,
    name: String,
    currency: String,
    time_zone: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    values: Values,
    countries: Vec<CountryOption>,
    time_zones: Vec<&'static str>,
    volume_units: Vec<Opt>,
    gas_units: Vec<Opt>,
    consumption_units: Vec<Opt>,
    date_formats: Vec<Opt>,
    number_formats: Vec<Opt>,
    currency_displays: Vec<Opt>,
}

pub async fn show(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Page>, ApiError> {
    let ctx = ctx?;
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let countries = account::countries(&mut tx).await?;
    tx.commit().await?;
    let a = &ctx.account;
    let today = ctx.fmt.today();
    Ok(Json(Page {
        values: Values {
            name: a.name.clone(),
            country: a.country_code.trim().to_string(),
            currency: a.currency_code.trim().to_string(),
            time_zone: a.timezone.clone(),
            volume_unit: a.volume_unit.clone(),
            gas_unit: a.gas_unit.clone(),
            consumption_unit: a.consumption_unit.clone(),
            average_display: a.average_display.clone(),
            advance_distance: a.reminder_advance_distance,
            advance_days: a.reminder_advance_days,
            date_format: a.date_format.clone(),
            number_format: a.number_format.clone(),
            currency_display: a.currency_display.clone(),
            show_money_decimals: a.show_money_decimals,
            three_decimal_volume: a.three_decimal_volume,
        },
        countries: countries
            .into_iter()
            .map(|c| CountryOption {
                code: c.code.trim().to_string(),
                name: c.name,
                currency: c.currency_code.trim().to_string(),
                time_zone: c.timezone,
            })
            .collect(),
        time_zones: chrono_tz::TZ_VARIANTS.iter().map(|t| t.name()).collect(),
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
                let currency = ctx.fmt.currency().to_string();
                let money = MoneyFormat { currency, number: ctx.fmt.number, display: *d, show_decimals: false };
                Opt::new(d.as_str(), money.format(dec!(1000)))
            })
            .collect(),
    }))
}

impl Values {
    /// Lo que se puede guardar. El país se comprueba aparte, contra la base.
    pub(crate) fn checked(self) -> AppResult<Settings> {
        fn bad(message: &str) -> AppError {
            AppError::BadRequest(message.into())
        }
        fn one_of(value: String, allowed: &[&str]) -> AppResult<String> {
            if allowed.contains(&value.as_str()) {
                Ok(value)
            } else {
                Err(bad("hay una opción que no existe. Recarga la página"))
            }
        }
        let currency = self.currency.trim().to_uppercase();
        if currency.len() != 3 || !currency.chars().all(|c| c.is_ascii_alphabetic()) {
            return Err(bad("usa el código de 3 letras de la moneda (COP, USD, EUR…)"));
        }
        if self.time_zone.parse::<chrono_tz::Tz>().is_err() {
            return Err(bad("esa zona horaria no existe"));
        }
        if !(0..=100_000).contains(&self.advance_distance) || !(0..=365).contains(&self.advance_days) {
            return Err(bad("se puede avisar hasta con 365 días y 100.000 de distancia"));
        }
        Ok(Settings {
            name: required(&self.name, 120, "el nombre")?,
            country_code: self.country,
            currency_code: currency,
            timezone: self.time_zone,
            volume_unit: one_of(self.volume_unit, &QuantityUnit::VOLUME.map(|u| u.as_str()))?,
            gas_unit: one_of(self.gas_unit, &QuantityUnit::GAS.map(|u| u.as_str()))?,
            consumption_unit: one_of(self.consumption_unit, &ConsumptionUnit::ALL.map(|u| u.as_str()))?,
            average_display: one_of(self.average_display, &["cycle_start", "cycle_end"])?,
            reminder_advance_distance: self.advance_distance,
            reminder_advance_days: self.advance_days,
            date_format: one_of(self.date_format, &DateFormat::ALL.map(|f| f.as_str()))?,
            number_format: one_of(self.number_format, &NumberFormat::ALL.map(|f| f.as_str()))?,
            currency_display: one_of(self.currency_display, &CurrencyDisplay::ALL.map(|d| d.as_str()))?,
            show_money_decimals: self.show_money_decimals,
            three_decimal_volume: self.three_decimal_volume,
        })
    }
}

pub async fn save(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    values: Result<Json<Values>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require_admin()?;
    let settings = body(values)?.checked()?;
    let mut tx = ctx.tx(&state.db).await?;
    if account::country(&mut tx, &settings.country_code).await?.is_none() {
        return Err(AppError::BadRequest("elige un país".into()).into());
    }
    account::update_settings(&mut tx, ctx.account.id, &settings).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Archivos y almacenamiento
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Usage {
    label: &'static str,
    files: i64,
    size: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct File {
    id: Uuid,
    entry_id: Uuid,
    name: String,
    kind: &'static str,
    vehicle: String,
    date: String,
    size: String,
    size_bytes: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Files {
    used: String,
    quota: String,
    /// De 0 a 1.
    used_ratio: f64,
    usage: Vec<Usage>,
    files: Vec<File>,
}

pub async fn files(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Files>, ApiError> {
    let ctx = ctx?;
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let used = attachment::used_bytes(&mut tx).await?;
    let usage = attachment::usage_by_kind(&mut tx).await?;
    let files = attachment::all(&mut tx).await?;
    tx.commit().await?;
    let quota = ctx.account.storage_quota_bytes.max(1);
    Ok(Json(Files {
        used: ctx.fmt.bytes(&used),
        quota: ctx.fmt.bytes(&quota),
        used_ratio: (used as f64 / quota as f64).min(1.0),
        usage: usage
            .iter()
            .map(|(kind, files, size)| Usage {
                label: EntryKind::parse(kind).map(|k| k.plural()).unwrap_or("Otros"),
                files: *files,
                size: ctx.fmt.bytes(size),
            })
            .collect(),
        files: files
            .into_iter()
            .map(|a| File {
                id: a.id,
                entry_id: a.entry_id,
                kind: EntryKind::parse(&a.entry_kind).map(|k| k.label()).unwrap_or(""),
                vehicle: ctx.vehicles.iter().find(|v| v.id == a.vehicle_id).map(|v| v.display()).unwrap_or_default(),
                date: ctx.fmt.date_of(&a.created_at),
                size: ctx.fmt.bytes(&a.size_bytes),
                size_bytes: a.size_bytes,
                name: a.file_name,
            })
            .collect(),
    }))
}

// ---------------------------------------------------------------------------
// Historial de cambios (auditoría)
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct Change {
    id: i64,
    when: String,
    who: String,
    /// `INSERT`, `UPDATE` o `DELETE`.
    action: String,
    what: String,
    detail: String,
    /// En una edición, el valor anterior y el nuevo de cada dato.
    fields: Vec<FieldChange>,
}

#[derive(sqlx::FromRow)]
struct AuditDb {
    id: i64,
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

pub async fn changes(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<Vec<Change>>, ApiError> {
    let ctx = ctx?;
    ctx.require_admin()?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = sqlx::query_as::<_, AuditDb>(
        "SELECT l.id, l.created_at, u.name AS user_name, l.table_name, l.action, l.old_data, l.new_data
         FROM audit_log l LEFT JOIN users u ON u.id = l.user_id
         WHERE l.account_id = $1 AND l.old_data IS DISTINCT FROM l.new_data -- Guardar puede tocar la fila sin cambiarla.
         ORDER BY l.id DESC LIMIT 300",
    )
    .bind(ctx.account.id)
    .fetch_all(&mut *tx)
    .await?;
    let names = super::changes::names(&mut tx, ctx.account.id).await?;
    tx.commit().await?;
    let changes = rows
        .into_iter()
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
                "api_keys" => "Clave API",
                other => other,
            }
            .to_string();
            let fields = match (&r.old_data, &r.new_data) {
                (Some(old), Some(new)) => super::changes::between(&ctx.fmt, &names, &r.table_name, old, new),
                _ => Vec::new(),
            };
            let data = r.new_data.as_ref().or(r.old_data.as_ref());
            Change {
                id: r.id,
                when: ctx.fmt.datetime(&r.created_at),
                who: r.user_name.unwrap_or_else(|| "Sistema".into()),
                action: r.action,
                what,
                detail: data.map(|d| audit_detail(&ctx.fmt, &r.table_name, d)).unwrap_or_default(),
                fields,
            }
        })
        .collect();
    Ok(Json(changes))
}
