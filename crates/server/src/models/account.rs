use mantalia_core::checklist;
use mantalia_core::permissions::{DataScope, Permissions, VehicleScope};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

use super::{catalog, form, member};

#[derive(Debug, Clone, FromRow)]
pub struct AccountRow {
    pub id: Uuid,
    pub name: String,
    pub country_code: String,
    pub currency_code: String,
    pub timezone: String,
    pub volume_unit: String,
    pub gas_unit: String,
    pub consumption_unit: String,
    pub average_display: String,
    pub reminder_advance_distance: i32,
    pub reminder_advance_days: i32,
    pub date_format: String,
    pub number_format: String,
    pub currency_display: String,
    pub show_money_decimals: bool,
    pub three_decimal_volume: bool,
    pub storage_quota_bytes: i64,
    pub onboarding_dismissed: bool,
}

#[derive(Debug, Clone, FromRow)]
pub struct Country {
    pub code: String,
    pub name: String,
    pub currency_code: String,
    pub timezone: String,
    pub distance_unit: String,
    pub volume_unit: String,
    pub consumption_unit: String,
    pub date_format: String,
}

const COLUMNS: &str = "id, name, country_code, currency_code, timezone, volume_unit, gas_unit, consumption_unit,
    average_display, reminder_advance_distance, reminder_advance_days, date_format, number_format,
    currency_display, show_money_decimals, three_decimal_volume, storage_quota_bytes, onboarding_dismissed";

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<AccountRow> {
    sqlx::query_as::<_, AccountRow>(&format!("SELECT {COLUMNS} FROM accounts WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

/// Los códigos que quedan fuera son de países que ya no existen (la RDA, la URSS…) y
/// saldrían repetidos, con dólares.
pub async fn countries(c: &mut PgConnection) -> sqlx::Result<Vec<Country>> {
    sqlx::query_as::<_, Country>(
        "SELECT code::text, name, currency_code::text, timezone, distance_unit, volume_unit, consumption_unit, date_format
         FROM countries
         WHERE code NOT IN ('AN', 'BU', 'CS', 'DD', 'DY', 'FX', 'HV', 'NH', 'RH', 'SU', 'TP', 'UK', 'VD', 'YD', 'YU', 'ZR')
         ORDER BY name",
    )
    .fetch_all(c)
    .await
}

pub async fn country(c: &mut PgConnection, code: &str) -> sqlx::Result<Option<Country>> {
    sqlx::query_as::<_, Country>(
        "SELECT code::text, name, currency_code::text, timezone, distance_unit, volume_unit, consumption_unit, date_format
         FROM countries WHERE code = $1",
    )
    .bind(code)
    .fetch_optional(c)
    .await
}

/// Números con separador de miles según el país.
fn number_format_for(country: &str) -> &'static str {
    match country {
        "US" | "GB" | "MX" | "PR" | "DO" | "GT" | "HN" | "SV" | "NI" | "PA" | "PE" | "AU" | "NZ" | "CA" | "IE"
        | "IN" | "JP" | "CN" | "KR" | "PH" | "SG" | "MY" | "TH" | "IL" | "CH" => "comma_dot",
        "FR" | "SE" | "NO" | "FI" | "CZ" | "SK" | "PL" | "HU" | "RU" | "UA" | "BG" | "EE" | "LV" | "LT" | "ZA" | "CR" => {
            "space_comma"
        }
        _ => "dot_comma",
    }
}

/// Crea una cuenta con sus perfiles, el miembro dueño, las listas iniciales y
/// un formulario de checklist de ejemplo. Deja la cuenta activa en la transacción.
pub async fn create(
    c: &mut PgConnection,
    owner_user: Uuid,
    owner_name: &str,
    owner_email: &str,
    name: &str,
    country: &Country,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    let decimals = !matches!(country.currency_code.as_str(), "COP" | "CLP" | "PYG" | "JPY" | "KRW" | "VND" | "CRC" | "HUF" | "IDR");
    sqlx::query(
        "INSERT INTO accounts (id, name, country_code, currency_code, timezone, volume_unit, consumption_unit,
                               date_format, number_format, currency_display, show_money_decimals)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 'symbol_before', $10)",
    )
    .bind(id)
    .bind(name.trim())
    .bind(&country.code)
    .bind(&country.currency_code)
    .bind(&country.timezone)
    .bind(&country.volume_unit)
    .bind(&country.consumption_unit)
    .bind(&country.date_format)
    .bind(number_format_for(&country.code))
    .bind(decimals)
    .execute(&mut *c)
    .await?;

    sqlx::query("SELECT set_config('app.account_id', $1, true)")
        .bind(id.to_string())
        .execute(&mut *c)
        .await?;

    let admin = member::insert_profile(
        c,
        id,
        Some("admin"),
        "Administrador",
        VehicleScope::All,
        DataScope::All,
        &Permissions::full(),
    )
    .await?;
    member::insert_profile(c, id, Some("manager"), "Gestor", VehicleScope::All, DataScope::All, &Permissions::manager())
        .await?;
    member::insert_profile(
        c,
        id,
        Some("driver"),
        "Conductor",
        VehicleScope::Assigned,
        DataScope::Own,
        &Permissions::driver(),
    )
    .await?;

    member::insert(
        c,
        id,
        &member::MemberInput {
            user_id: Some(owner_user),
            accepted: true,
            profile_id: admin,
            is_owner: true,
            name: owner_name.to_string(),
            document_id: None,
            email: Some(owner_email.to_string()),
            phone: None,
            license_number: None,
            license_category: None,
            license_expires_on: None,
            active: true,
        },
    )
    .await?;

    catalog::seed(c, id, &country.code).await?;
    let (title, description, questions) = checklist::sample_form();
    form::insert(c, id, &title, Some(&description), &questions).await?;
    Ok(id)
}

pub struct Settings {
    pub name: String,
    pub country_code: String,
    pub currency_code: String,
    pub timezone: String,
    pub volume_unit: String,
    pub gas_unit: String,
    pub consumption_unit: String,
    pub average_display: String,
    pub reminder_advance_distance: i32,
    pub reminder_advance_days: i32,
    pub date_format: String,
    pub number_format: String,
    pub currency_display: String,
    pub show_money_decimals: bool,
    pub three_decimal_volume: bool,
}

pub async fn update_settings(c: &mut PgConnection, id: Uuid, s: &Settings) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE accounts SET name = $2, country_code = $3, currency_code = $4, timezone = $5, volume_unit = $6,
                gas_unit = $7, consumption_unit = $8, average_display = $9, reminder_advance_distance = $10,
                reminder_advance_days = $11, date_format = $12, number_format = $13, currency_display = $14,
                show_money_decimals = $15, three_decimal_volume = $16, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&s.name)
    .bind(&s.country_code)
    .bind(&s.currency_code)
    .bind(&s.timezone)
    .bind(&s.volume_unit)
    .bind(&s.gas_unit)
    .bind(&s.consumption_unit)
    .bind(&s.average_display)
    .bind(s.reminder_advance_distance)
    .bind(s.reminder_advance_days)
    .bind(&s.date_format)
    .bind(&s.number_format)
    .bind(&s.currency_display)
    .bind(s.show_money_decimals)
    .bind(s.three_decimal_volume)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn dismiss_onboarding(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE accounts SET onboarding_dismissed = true WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM accounts WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Cuentas a las que pertenece un usuario (requiere app.user_id en la transacción).
#[derive(Debug, Clone, FromRow)]
pub struct UserAccount {
    pub id: Uuid,
    pub name: String,
    pub is_owner: bool,
    pub active: bool,
}

pub async fn for_user(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<UserAccount>> {
    sqlx::query_as::<_, UserAccount>(
        "SELECT a.id, a.name, m.is_owner, m.active
         FROM members m JOIN accounts a ON a.id = m.account_id
         WHERE m.user_id = $1 AND m.accepted
         ORDER BY a.name",
    )
    .bind(user_id)
    .fetch_all(c)
    .await
}
