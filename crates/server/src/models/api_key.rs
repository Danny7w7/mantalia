//! Credenciales de API (claves Bearer) y registro de idempotencia.

use chrono::{DateTime, Utc};
use rand::RngCore;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{FromRow, PgConnection, PgPool};
use uuid::Uuid;

pub const TOKEN_PREFIX: &str = "mnt_";
const SECRET_BYTES: usize = 32;

/// Genera un token nuevo con formato `mnt_<64 hex>`, su prefijo visible y su hash SHA-256.
pub fn generate_token() -> (String, String, Vec<u8>) {
    let mut bytes = [0u8; SECRET_BYTES];
    rand::thread_rng().fill_bytes(&mut bytes);
    let hex = encode_hex(&bytes);
    let token = format!("{TOKEN_PREFIX}{hex}");
    let prefix = format!("{TOKEN_PREFIX}{}", &hex[..8]);
    let hash = hash_token(&token);
    (token, prefix, hash)
}

pub fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Comprueba que el token tenga el formato `mnt_<64 hex>` antes de consultar la base.
pub fn valid_token_format(token: &str) -> bool {
    let Some(rest) = token.strip_prefix(TOKEN_PREFIX) else {
        return false;
    };
    rest.len() == SECRET_BYTES * 2 && rest.bytes().all(|b| b.is_ascii_hexdigit())
}

#[derive(Debug, Clone, FromRow)]
pub struct ApiKeyAuth {
    pub id: Uuid,
    pub account_id: Uuid,
    pub member_id: Uuid,
    pub user_id: Uuid,
    pub last_used_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, FromRow)]
pub struct ApiKeyRow {
    pub id: Uuid,
    pub member_id: Uuid,
    pub member_name: String,
    pub profile_name: String,
    pub member_active: bool,
    pub name: String,
    pub prefix: String,
    pub active: bool,
    pub last_used_at: Option<DateTime<Utc>>,
    pub expires_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

/// Busca una credencial activa y vigente a partir de su hash SHA-256.
pub async fn resolve_by_hash(pool: &PgPool, token_hash: &[u8]) -> sqlx::Result<Option<ApiKeyAuth>> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.api_key_hash', $1, true)")
        .bind(encode_hex(token_hash))
        .execute(&mut *tx)
        .await?;
    let row = sqlx::query_as::<_, ApiKeyAuth>(
        "SELECT id, account_id, member_id, user_id, last_used_at
         FROM api_keys
         WHERE token_hash = $1
           AND active
           AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(token_hash)
    .fetch_optional(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(row)
}

pub async fn touch_last_used(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE api_keys SET last_used_at = now() WHERE id = $1")
        .bind(id)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn list(c: &mut PgConnection) -> sqlx::Result<Vec<ApiKeyRow>> {
    sqlx::query_as::<_, ApiKeyRow>(
        "SELECT k.id, k.member_id, m.name AS member_name, p.name AS profile_name, m.active AS member_active,
                k.name, k.prefix, k.active, k.last_used_at, k.expires_at, k.created_at
         FROM api_keys k
         JOIN members m ON m.id = k.member_id
         JOIN profiles p ON p.id = m.profile_id
         ORDER BY k.created_at DESC",
    )
    .fetch_all(c)
    .await
}

pub struct NewApiKey<'a> {
    pub account_id: Uuid,
    pub member_id: Uuid,
    pub user_id: Uuid,
    pub name: &'a str,
    pub prefix: &'a str,
    pub token_hash: &'a [u8],
    pub expires_at: Option<DateTime<Utc>>,
    pub created_by: Uuid,
}

pub async fn insert(c: &mut PgConnection, k: NewApiKey<'_>) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO api_keys (id, account_id, member_id, user_id, name, prefix, token_hash, expires_at, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)",
    )
    .bind(id)
    .bind(k.account_id)
    .bind(k.member_id)
    .bind(k.user_id)
    .bind(k.name.trim())
    .bind(k.prefix)
    .bind(k.token_hash)
    .bind(k.expires_at)
    .bind(k.created_by)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(c: &mut PgConnection, id: Uuid, name: &str, active: bool) -> sqlx::Result<bool> {
    let res = sqlx::query(
        "UPDATE api_keys SET name = $2, active = $3, updated_at = now() WHERE id = $1",
    )
    .bind(id)
    .bind(name.trim())
    .bind(active)
    .execute(c)
    .await?;
    Ok(res.rows_affected() > 0)
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    let res = sqlx::query("DELETE FROM api_keys WHERE id = $1")
        .bind(id)
        .execute(c)
        .await?;
    Ok(res.rows_affected() > 0)
}

// ---------------------------------------------------------------------------
// Idempotencia (Idempotency-Key)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, FromRow)]
pub struct IdempotencyRecord {
    pub method: String,
    pub path: String,
    pub request_hash: Vec<u8>,
    pub response_body: Option<Value>,
    pub location: Option<String>,
}

pub async fn get_idempotency(c: &mut PgConnection, account_id: Uuid, key: Uuid) -> sqlx::Result<Option<IdempotencyRecord>> {
    sqlx::query_as::<_, IdempotencyRecord>(
        "SELECT method, path, request_hash, response_body, location
         FROM api_idempotency
         WHERE account_id = $1 AND key = $2",
    )
    .bind(account_id)
    .bind(key)
    .fetch_optional(c)
    .await
}

pub async fn save_idempotency(
    c: &mut PgConnection,
    account_id: Uuid,
    key: Uuid,
    method: &str,
    path: &str,
    request_hash: &[u8],
    status_code: u16,
    response_body: Option<&Value>,
    location: Option<&str>,
) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO api_idempotency (account_id, key, method, path, request_hash, status_code, response_body, location)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
         ON CONFLICT (account_id, key) DO NOTHING",
    )
    .bind(account_id)
    .bind(key)
    .bind(method)
    .bind(path)
    .bind(request_hash)
    .bind(status_code as i16)
    .bind(response_body)
    .bind(location)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn prune_idempotency(c: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM api_idempotency WHERE created_at < now() - interval '7 days'")
        .execute(c)
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_valid_unique_tokens_with_prefix() {
        let (t1, p1, h1) = generate_token();
        let (t2, p2, h2) = generate_token();
        assert!(t1.starts_with(TOKEN_PREFIX));
        assert_eq!(t1.len(), TOKEN_PREFIX.len() + 64);
        assert_eq!(p1.len(), TOKEN_PREFIX.len() + 8);
        assert!(t1.starts_with(&p1));
        assert!(valid_token_format(&t1));
        assert!(valid_token_format(&t2));
        assert_ne!(t1, t2);
        assert_ne!(h1, h2);
        assert_ne!(p1, p2);
        assert_eq!(h1.len(), 32);
        assert_eq!(hash_token(&t1), h1);
    }

    #[test]
    fn rejects_invalid_token_formats() {
        assert!(!valid_token_format(""));
        assert!(!valid_token_format("mnt_1234"));
        assert!(!valid_token_format(&"a".repeat(64)));
        assert!(!valid_token_format(&format!("mnt_{}", "g".repeat(64))));
        assert!(valid_token_format(&format!("mnt_{}", "a".repeat(64))));
    }
}
