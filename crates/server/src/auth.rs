//! Sesiones, contraseñas y el contexto de cada petición (usuario, cuenta,
//! perfil y vehículos visibles).

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::{Duration, Utc};
use mantalia_core::permissions::{Action, DataScope, Module, Permissions, VehicleScope};
use rand::RngCore;
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use uuid::Uuid;

use crate::db::{self, Tx};
use crate::error::{AppError, AppResult};
use crate::fmt::Fmt;
use crate::models::account::{self, AccountRow, UserAccount};
use crate::models::member::{self, MemberRow, ProfileRow};
use crate::models::user::{self, UserRow};
use crate::models::vehicle::{self, VehicleBrief};
use crate::AppState;

pub const SESSION_COOKIE: &str = "mantalia_session";
pub const FLASH_COOKIE: &str = "mantalia_flash";
const SESSION_DAYS: i64 = 30;

pub fn hash_password(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("no se pudo cifrar la contraseña: {e}"))
}

pub fn verify_password(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| Argon2::default().verify_password(password.as_bytes(), &parsed).is_ok())
        .unwrap_or(false)
}

/// Token aleatorio para cookies y enlaces. Se guarda solo su hash.
pub fn new_token() -> (String, Vec<u8>) {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_token(&token);
    (token, hash)
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub async fn create_session(db: &PgPool, user_id: Uuid, account_id: Option<Uuid>) -> sqlx::Result<String> {
    let (token, hash) = new_token();
    sqlx::query("INSERT INTO sessions (token_hash, user_id, account_id, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(hash)
        .bind(user_id)
        .bind(account_id)
        .bind(Utc::now() + Duration::days(SESSION_DAYS))
        .execute(db)
        .await?;
    Ok(token)
}

pub fn session_cookie(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, token))
        .path("/")
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Lax)
        .max_age(time_days(SESSION_DAYS))
        .build()
}

fn time_days(days: i64) -> cookie::time::Duration {
    cookie::time::Duration::days(days)
}

pub fn removal_cookie() -> Cookie<'static> {
    Cookie::build((SESSION_COOKIE, "")).path("/").max_age(time_days(0)).build()
}

/// Mensaje que se muestra una vez en la siguiente página.
pub fn flash(jar: CookieJar, message: &str) -> CookieJar {
    jar.add(
        Cookie::build((FLASH_COOKIE, urlencode(message)))
            .path("/")
            .same_site(SameSite::Lax)
            .max_age(time_days(1))
            .build(),
    )
}

fn urlencode(s: &str) -> String {
    let mut out = String::new();
    for b in s.as_bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn urldecode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Sesión iniciada, con o sin cuenta elegida.
#[derive(Debug, Clone)]
pub struct UserSession {
    pub user: UserRow,
    pub token_hash: Vec<u8>,
    pub account_id: Option<Uuid>,
    pub vehicle_id: Option<Uuid>,
}

impl FromRequestParts<AppState> for UserSession {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        if let Some(s) = parts.extensions.get::<UserSession>() {
            return Ok(s.clone());
        }
        let jar = CookieJar::from_headers(&parts.headers);
        let token = jar.get(SESSION_COOKIE).map(|c| c.value().to_string()).ok_or(AppError::Unauthorized)?;
        let hash = hash_token(&token);
        let row = sqlx::query_as::<_, (Uuid, Option<Uuid>, Option<Uuid>, chrono::DateTime<Utc>)>(
            "SELECT user_id, account_id, vehicle_id, expires_at FROM sessions WHERE token_hash = $1 AND expires_at > now()",
        )
        .bind(&hash)
        .fetch_optional(&state.db)
        .await?
        .ok_or(AppError::Unauthorized)?;
        // Renueva la sesión cuando le quedan menos de 15 días.
        if row.3 - Utc::now() < Duration::days(15) {
            sqlx::query("UPDATE sessions SET expires_at = $2 WHERE token_hash = $1")
                .bind(&hash)
                .bind(Utc::now() + Duration::days(SESSION_DAYS))
                .execute(&state.db)
                .await?;
        }
        let mut tx = db::scoped(&state.db, None, Some(row.0)).await?;
        let user = user::by_id(&mut tx, row.0).await?;
        tx.commit().await?;
        let s = UserSession { user, token_hash: hash, account_id: row.1, vehicle_id: row.2 };
        parts.extensions.insert(s.clone());
        Ok(s)
    }
}

impl axum::extract::OptionalFromRequestParts<AppState> for UserSession {
    type Rejection = std::convert::Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Option<Self>, Self::Rejection> {
        Ok(<UserSession as FromRequestParts<AppState>>::from_request_parts(parts, state).await.ok())
    }
}

/// Contexto completo de una petición dentro de una cuenta.
#[derive(Debug, Clone)]
pub struct Ctx {
    pub user: UserRow,
    pub token_hash: Vec<u8>,
    pub account: AccountRow,
    pub accounts: Vec<UserAccount>,
    pub member: MemberRow,
    pub profile: ProfileRow,
    pub vehicles: Vec<VehicleBrief>,
    /// Vehículo elegido arriba; None = todos los vehículos.
    pub current: Option<VehicleBrief>,
    pub fmt: Fmt,
    pub flash: Option<String>,
}

impl FromRequestParts<AppState> for Ctx {
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Self::Rejection> {
        let session = UserSession::from_request_parts(parts, state).await?;
        let jar = CookieJar::from_headers(&parts.headers);
        let flash = jar.get(FLASH_COOKIE).map(|c| urldecode(c.value())).filter(|s| !s.is_empty());

        let mut tx = db::scoped(&state.db, None, Some(session.user.id)).await?;
        let accounts = account::for_user(&mut tx, session.user.id).await?;
        let active: Vec<&UserAccount> = accounts.iter().filter(|a| a.active).collect();
        let account_id = match session.account_id.filter(|id| active.iter().any(|a| a.id == *id)) {
            Some(id) => id,
            None => {
                let first = active.first().ok_or(AppError::NoAccount)?.id;
                sqlx::query("UPDATE sessions SET account_id = $2, vehicle_id = NULL WHERE token_hash = $1")
                    .bind(&session.token_hash)
                    .bind(first)
                    .execute(&mut *tx)
                    .await?;
                first
            }
        };
        tx.commit().await?;

        let mut tx = db::scoped(&state.db, Some(account_id), Some(session.user.id)).await?;
        let account = account::get(&mut tx, account_id).await?;
        let member = member::for_user(&mut tx, account_id, session.user.id).await?.ok_or(AppError::NoAccount)?;
        let profile = member::profile(&mut tx, member.profile_id).await?;
        let only_assigned = profile.vehicle_scope() == VehicleScope::Assigned;
        let vehicles = vehicle::accessible(&mut tx, member.id, only_assigned).await?;
        tx.commit().await?;

        let current = match session.vehicle_id {
            Some(id) if id.is_nil() => None,
            Some(id) => vehicles.iter().find(|v| v.id == id).cloned().or_else(|| default_vehicle(&vehicles)),
            None => default_vehicle(&vehicles),
        };
        let fmt = Fmt::from_account(&account);
        Ok(Ctx {
            user: session.user,
            token_hash: session.token_hash,
            account,
            accounts,
            member,
            profile,
            vehicles,
            current,
            fmt,
            flash,
        })
    }
}

fn default_vehicle(vehicles: &[VehicleBrief]) -> Option<VehicleBrief> {
    vehicles.iter().find(|v| v.active).or(vehicles.first()).cloned()
}

impl Ctx {
    pub fn can(&self, module: Module, action: Action) -> bool {
        self.profile.permissions.0.can(module, action)
    }

    /// Para las plantillas: `ctx.can_str("vehicles", "view")`.
    pub fn can_str(&self, module: &str, action: &str) -> bool {
        let action = match action {
            "view" => Action::View,
            "create" => Action::Create,
            "edit" => Action::Edit,
            "delete" => Action::Delete,
            _ => return false,
        };
        Module::parse(module).map(|m| self.can(m, action)).unwrap_or(false)
    }

    pub fn require(&self, module: Module, action: Action) -> AppResult<()> {
        if self.can(module, action) {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    pub fn is_admin(&self) -> bool {
        self.profile.is_admin() || self.member.is_owner
    }

    /// ¿Puede dar este alcance y estos permisos a otro usuario? Solo si él mismo los tiene.
    pub fn can_grant_rights(&self, vs: VehicleScope, ds: DataScope, perms: &Permissions) -> bool {
        self.is_admin()
            || ((self.profile.vehicle_scope() == VehicleScope::All || vs == VehicleScope::Assigned)
                && (self.profile.data_scope() == DataScope::All || ds == DataScope::Own)
                && self.profile.permissions.0.covers(perms))
    }

    pub fn can_grant(&self, p: &ProfileRow) -> bool {
        self.is_admin() || (!p.is_admin() && self.can_grant_rights(p.vehicle_scope(), p.data_scope(), &p.permissions.0))
    }

    pub fn require_admin(&self) -> AppResult<()> {
        if self.is_admin() {
            Ok(())
        } else {
            Err(AppError::Forbidden)
        }
    }

    /// Con alcance "registros propios" devuelve el miembro para filtrar.
    pub fn own_scope(&self) -> Option<Uuid> {
        (self.profile.data_scope() == DataScope::Own).then_some(self.member.id)
    }

    pub fn vehicle(&self, id: Uuid) -> AppResult<&VehicleBrief> {
        self.vehicles.iter().find(|v| v.id == id).ok_or(AppError::NotFound)
    }

    pub fn vehicle_ids(&self) -> Vec<Uuid> {
        self.vehicles.iter().map(|v| v.id).collect()
    }

    pub fn active_vehicles(&self) -> Vec<&VehicleBrief> {
        self.vehicles.iter().filter(|v| v.active).collect()
    }

    /// Vehículos del filtro de arriba: el elegido o todos.
    pub fn selected_ids(&self) -> Vec<Uuid> {
        match &self.current {
            Some(v) => vec![v.id],
            None => self.vehicle_ids(),
        }
    }

    pub fn is_current(&self, id: &Uuid) -> bool {
        self.current.as_ref().map(|v| v.id == *id).unwrap_or(false)
    }

    pub fn current_label(&self) -> String {
        self.current.as_ref().map(|v| v.display()).unwrap_or_else(|| "Todos los vehículos".into())
    }

    /// Tipos de registro que el usuario puede crear (para el menú "Registrar").
    pub fn creatable_kinds(&self) -> Vec<(&'static str, &'static str)> {
        crate::models::entry::EntryKind::ALL
            .into_iter()
            .filter(|k| self.can(k.module(), Action::Create))
            .map(|k| (k.as_str(), k.label()))
            .collect()
    }

    pub fn initials(&self) -> String {
        member::initials(&self.member.name)
    }

    pub fn has_many_accounts(&self) -> bool {
        self.accounts.len() > 1
    }

    pub fn is_fleet(&self) -> bool {
        self.vehicles.len() > 1
    }

    pub async fn tx(&self, db: &PgPool) -> sqlx::Result<Tx> {
        db::scoped(db, Some(self.account.id), Some(self.user.id)).await
    }
}
