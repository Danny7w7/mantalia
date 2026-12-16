//! Perfiles de acceso y miembros de una cuenta.

use chrono::NaiveDate;
use mantalia_core::permissions::{DataScope, Permissions, VehicleScope};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct ProfileRow {
    pub id: Uuid,
    pub system_key: Option<String>,
    pub name: String,
    pub vehicle_scope: String,
    pub data_scope: String,
    pub permissions: Json<Permissions>,
}

impl ProfileRow {
    pub fn vehicle_scope(&self) -> VehicleScope {
        VehicleScope::parse(&self.vehicle_scope)
    }
    pub fn data_scope(&self) -> DataScope {
        DataScope::parse(&self.data_scope)
    }
    pub fn is_system(&self) -> bool {
        self.system_key.is_some()
    }
    pub fn is_admin(&self) -> bool {
        self.system_key.as_deref() == Some("admin")
    }
    pub fn description(&self) -> &'static str {
        match self.system_key.as_deref() {
            Some("admin") => "Acceso total, incluida la configuración de la cuenta.",
            Some("manager") => "Ve todos los vehículos y registros, y gestiona conductores.",
            Some("driver") => "Solo ve los vehículos asignados y sus propios registros.",
            _ => "Perfil personalizado.",
        }
    }
}

const PROFILE_COLUMNS: &str = "id, system_key, name, vehicle_scope, data_scope, permissions";

pub async fn profiles(c: &mut PgConnection) -> sqlx::Result<Vec<ProfileRow>> {
    sqlx::query_as::<_, ProfileRow>(&format!(
        "SELECT {PROFILE_COLUMNS} FROM profiles
         ORDER BY system_key IS NULL, array_position(ARRAY['admin','manager','driver'], system_key), lower(name)"
    ))
    .fetch_all(c)
    .await
}

pub async fn profile(c: &mut PgConnection, id: Uuid) -> sqlx::Result<ProfileRow> {
    sqlx::query_as::<_, ProfileRow>(&format!("SELECT {PROFILE_COLUMNS} FROM profiles WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

pub async fn profile_by_key(c: &mut PgConnection, key: &str) -> sqlx::Result<ProfileRow> {
    sqlx::query_as::<_, ProfileRow>(&format!("SELECT {PROFILE_COLUMNS} FROM profiles WHERE system_key = $1"))
        .bind(key)
        .fetch_one(c)
        .await
}

pub async fn insert_profile(
    c: &mut PgConnection,
    account_id: Uuid,
    system_key: Option<&str>,
    name: &str,
    vehicle_scope: VehicleScope,
    data_scope: DataScope,
    permissions: &Permissions,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO profiles (id, account_id, system_key, name, vehicle_scope, data_scope, permissions)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(account_id)
    .bind(system_key)
    .bind(name.trim())
    .bind(vehicle_scope.as_str())
    .bind(data_scope.as_str())
    .bind(Json(permissions))
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update_profile(
    c: &mut PgConnection,
    id: Uuid,
    name: &str,
    vehicle_scope: VehicleScope,
    data_scope: DataScope,
    permissions: &Permissions,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE profiles SET name = $2, vehicle_scope = $3, data_scope = $4, permissions = $5, updated_at = now()
         WHERE id = $1 AND system_key IS NULL",
    )
    .bind(id)
    .bind(name.trim())
    .bind(vehicle_scope.as_str())
    .bind(data_scope.as_str())
    .bind(Json(permissions))
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete_profile(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM profiles WHERE id = $1 AND system_key IS NULL").bind(id).execute(c).await?;
    Ok(())
}

#[derive(Debug, Clone, FromRow)]
pub struct MemberRow {
    pub id: Uuid,
    pub user_id: Option<Uuid>,
    pub profile_id: Uuid,
    pub profile_name: String,
    pub is_owner: bool,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub license_number: Option<String>,
    pub license_category: Option<String>,
    pub license_expires_on: Option<NaiveDate>,
    pub active: bool,
    pub has_login: bool,
    pub vehicle_count: i64,
}

impl MemberRow {
    pub fn initials(&self) -> String {
        initials(&self.name)
    }
    pub fn email_text(&self) -> &str {
        self.email.as_deref().unwrap_or("")
    }
    pub fn phone_text(&self) -> &str {
        self.phone.as_deref().unwrap_or("")
    }
}

pub fn initials(name: &str) -> String {
    let mut parts = name.split_whitespace().filter_map(|w| w.chars().next());
    let a = parts.next();
    let b = parts.next();
    match (a, b) {
        (Some(a), Some(b)) => format!("{a}{b}").to_uppercase(),
        (Some(a), None) => a.to_uppercase().to_string(),
        _ => "?".into(),
    }
}

const MEMBER_SELECT: &str = "SELECT m.id, m.user_id, m.profile_id, p.name AS profile_name, m.is_owner, m.name, m.email,
        m.phone, m.license_number, m.license_category, m.license_expires_on, m.active,
        (u.password_hash IS NOT NULL) AS has_login,
        (SELECT count(*) FROM member_vehicles mv WHERE mv.member_id = m.id) AS vehicle_count
    FROM members m
    JOIN profiles p ON p.id = m.profile_id
    LEFT JOIN users u ON u.id = m.user_id";

pub async fn list(c: &mut PgConnection, account_id: Uuid) -> sqlx::Result<Vec<MemberRow>> {
    sqlx::query_as::<_, MemberRow>(&format!(
        "{MEMBER_SELECT} WHERE m.account_id = $1 ORDER BY m.active DESC, lower(m.name)"
    ))
    .bind(account_id)
    .fetch_all(c)
    .await
}

pub async fn get(c: &mut PgConnection, account_id: Uuid, id: Uuid) -> sqlx::Result<MemberRow> {
    sqlx::query_as::<_, MemberRow>(&format!("{MEMBER_SELECT} WHERE m.account_id = $1 AND m.id = $2"))
        .bind(account_id)
        .bind(id)
        .fetch_one(c)
        .await
}

pub async fn for_user(c: &mut PgConnection, account_id: Uuid, user_id: Uuid) -> sqlx::Result<Option<MemberRow>> {
    sqlx::query_as::<_, MemberRow>(&format!("{MEMBER_SELECT} WHERE m.account_id = $1 AND m.user_id = $2"))
        .bind(account_id)
        .bind(user_id)
        .fetch_optional(c)
        .await
}

pub struct MemberInput {
    pub user_id: Option<Uuid>,
    pub profile_id: Uuid,
    pub is_owner: bool,
    pub name: String,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub license_number: Option<String>,
    pub license_category: Option<String>,
    pub license_expires_on: Option<NaiveDate>,
    pub active: bool,
}

pub async fn insert(c: &mut PgConnection, account_id: Uuid, m: &MemberInput) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO members (id, account_id, user_id, profile_id, is_owner, name, email, phone, license_number,
                              license_category, license_expires_on, active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
    )
    .bind(id)
    .bind(account_id)
    .bind(m.user_id)
    .bind(m.profile_id)
    .bind(m.is_owner)
    .bind(m.name.trim())
    .bind(&m.email)
    .bind(&m.phone)
    .bind(&m.license_number)
    .bind(&m.license_category)
    .bind(m.license_expires_on)
    .bind(m.active)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(c: &mut PgConnection, account_id: Uuid, id: Uuid, m: &MemberInput) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE members SET profile_id = $3, name = $4, email = $5, phone = $6, license_number = $7,
                license_category = $8, license_expires_on = $9, active = $10, user_id = $11,
                updated_at = now()
         WHERE account_id = $1 AND id = $2",
    )
    .bind(account_id)
    .bind(id)
    .bind(m.profile_id)
    .bind(m.name.trim())
    .bind(&m.email)
    .bind(&m.phone)
    .bind(&m.license_number)
    .bind(&m.license_category)
    .bind(m.license_expires_on)
    .bind(m.active)
    .bind(m.user_id)
    .execute(c)
    .await?;
    Ok(())
}

/// Actualiza los datos personales del miembro desde "Mi cuenta".
pub async fn update_personal(
    c: &mut PgConnection,
    account_id: Uuid,
    id: Uuid,
    name: &str,
    email: &str,
    phone: Option<&str>,
    license_number: Option<&str>,
    license_category: Option<&str>,
    license_expires_on: Option<NaiveDate>,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE members SET name = $3, email = $4, phone = $5, license_number = $6, license_category = $7,
                license_expires_on = $8, updated_at = now()
         WHERE account_id = $1 AND id = $2",
    )
    .bind(account_id)
    .bind(id)
    .bind(name.trim())
    .bind(email.trim())
    .bind(phone)
    .bind(license_number)
    .bind(license_category)
    .bind(license_expires_on)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete(c: &mut PgConnection, account_id: Uuid, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM members WHERE account_id = $1 AND id = $2 AND NOT is_owner")
        .bind(account_id)
        .bind(id)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn vehicle_ids(c: &mut PgConnection, member_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar::<_, Uuid>("SELECT vehicle_id FROM member_vehicles WHERE member_id = $1")
        .bind(member_id)
        .fetch_all(c)
        .await
}

pub async fn set_vehicles(c: &mut PgConnection, account_id: Uuid, member_id: Uuid, vehicles: &[Uuid]) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM member_vehicles WHERE member_id = $1").bind(member_id).execute(&mut *c).await?;
    for v in vehicles {
        sqlx::query("INSERT INTO member_vehicles (member_id, vehicle_id, account_id) VALUES ($1, $2, $3)")
            .bind(member_id)
            .bind(v)
            .bind(account_id)
            .execute(&mut *c)
            .await?;
    }
    Ok(())
}

/// Miembros activos que se pueden elegir como conductor de un vehículo.
#[derive(Debug, Clone, FromRow, serde::Serialize)]
pub struct DriverOption {
    pub id: Uuid,
    pub name: String,
}

pub async fn drivers(c: &mut PgConnection, account_id: Uuid) -> sqlx::Result<Vec<DriverOption>> {
    sqlx::query_as::<_, DriverOption>(
        "SELECT id, name FROM members WHERE account_id = $1 AND active ORDER BY lower(name)",
    )
    .bind(account_id)
    .fetch_all(c)
    .await
}

/// Correos de quienes deben recibir avisos de un vehículo: administradores y
/// gestores, y los conductores asignados a ese vehículo.
pub async fn notification_emails(c: &mut PgConnection, account_id: Uuid, vehicle_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar::<_, String>(
        "SELECT DISTINCT u.email FROM members m
         JOIN users u ON u.id = m.user_id
         JOIN profiles p ON p.id = m.profile_id
         WHERE m.account_id = $1 AND m.active AND u.password_hash IS NOT NULL
           AND (p.vehicle_scope = 'all'
                OR EXISTS (SELECT 1 FROM member_vehicles mv WHERE mv.member_id = m.id AND mv.vehicle_id = $2))",
    )
    .bind(account_id)
    .bind(vehicle_id)
    .fetch_all(c)
    .await
}
