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
    pub is_owner: bool,
    pub name: String,
    pub document_id: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub license_number: Option<String>,
    pub license_category: Option<String>,
    pub license_expires_on: Option<NaiveDate>,
    pub active: bool,
    /// Ya entra. Con `user_id` y sin esto, tiene una invitación sin aceptar.
    pub has_login: bool,
}

const MEMBER_SELECT: &str = "SELECT m.id, m.user_id, m.profile_id, m.is_owner, m.name, m.document_id, m.email,
        m.phone, m.license_number, m.license_category, m.license_expires_on, m.active,
        (m.accepted AND u.password_hash IS NOT NULL) AS has_login
    FROM members m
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
    sqlx::query_as::<_, MemberRow>(&format!("{MEMBER_SELECT} WHERE m.account_id = $1 AND m.user_id = $2 AND m.accepted"))
        .bind(account_id)
        .bind(user_id)
        .fetch_optional(c)
        .await
}

/// Las cuentas donde el usuario tiene una invitación sin aceptar.
pub async fn pending(c: &mut PgConnection, user_id: Uuid) -> sqlx::Result<Vec<Uuid>> {
    sqlx::query_scalar("SELECT account_id FROM members WHERE user_id = $1 AND NOT accepted").bind(user_id).fetch_all(c).await
}

/// Acepta las invitaciones pendientes, o las suelta si el correo ya no es el invitado.
/// Cada cuenta se toca desde ella misma, así que deja otra cuenta activa en la
/// transacción: va de último.
pub async fn settle_pending(c: &mut PgConnection, user_id: Uuid, accept: bool) -> sqlx::Result<()> {
    for account_id in pending(&mut *c, user_id).await? {
        sqlx::query("SELECT set_config('app.account_id', $1, true)").bind(account_id.to_string()).execute(&mut *c).await?;
        sqlx::query(
            "UPDATE members SET accepted = $3, user_id = CASE WHEN $3 THEN user_id END, updated_at = now()
             WHERE account_id = $1 AND user_id = $2 AND NOT accepted",
        )
        .bind(account_id)
        .bind(user_id)
        .bind(accept)
        .execute(&mut *c)
        .await?;
    }
    Ok(())
}

pub struct MemberInput {
    pub user_id: Option<Uuid>,
    /// Si el usuario ya puede entrar, o falta que abra la invitación.
    pub accepted: bool,
    pub profile_id: Uuid,
    pub is_owner: bool,
    pub name: String,
    pub document_id: Option<String>,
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
                              license_category, license_expires_on, active, document_id, accepted)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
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
    .bind(&m.document_id)
    .bind(m.accepted)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(c: &mut PgConnection, account_id: Uuid, id: Uuid, m: &MemberInput) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE members SET profile_id = $3, name = $4, email = $5, phone = $6, license_number = $7,
                license_category = $8, license_expires_on = $9, active = $10, user_id = $11,
                document_id = $12, accepted = $13, updated_at = now()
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
    .bind(&m.document_id)
    .bind(m.accepted)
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

/// Los vehículos asignados en toda la cuenta: (miembro, vehículo).
pub async fn assigned_vehicles(c: &mut PgConnection) -> sqlx::Result<Vec<(Uuid, Uuid)>> {
    sqlx::query_as("SELECT member_id, vehicle_id FROM member_vehicles").fetch_all(c).await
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
         WHERE m.account_id = $1 AND m.active AND m.accepted AND u.password_hash IS NOT NULL
           AND (p.vehicle_scope = 'all'
                OR EXISTS (SELECT 1 FROM member_vehicles mv WHERE mv.member_id = m.id AND mv.vehicle_id = $2))",
    )
    .bind(account_id)
    .bind(vehicle_id)
    .fetch_all(c)
    .await
}
