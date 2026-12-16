use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub password_hash: Option<String>,
    pub name: String,
    /// Demostró que el correo es suyo: abrió un enlace que le llegó.
    pub verified: bool,
}

const COLUMNS: &str = "id, email, password_hash, name, email_verified_at IS NOT NULL AS verified";

pub async fn by_email(c: &mut PgConnection, email: &str) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(&format!("SELECT {COLUMNS} FROM users WHERE lower(email) = lower($1)"))
        .bind(email.trim())
        .fetch_optional(c)
        .await
}

/// Como `by_email`, pero el correo no puede cambiar hasta que termine la transacción.
pub async fn lock_by_email(c: &mut PgConnection, email: &str) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(&format!("SELECT {COLUMNS} FROM users WHERE lower(email) = lower($1) FOR UPDATE"))
        .bind(email.trim())
        .fetch_optional(c)
        .await
}

pub async fn by_id(c: &mut PgConnection, id: Uuid) -> sqlx::Result<UserRow> {
    sqlx::query_as::<_, UserRow>(&format!("SELECT {COLUMNS} FROM users WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

pub async fn create(c: &mut PgConnection, email: &str, name: &str, password_hash: Option<&str>) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query("INSERT INTO users (id, email, name, password_hash) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(email.trim())
        .bind(name.trim())
        .bind(password_hash)
        .execute(c)
        .await?;
    Ok(id)
}

/// Un correo nuevo queda sin comprobar.
pub async fn update_profile(c: &mut PgConnection, id: Uuid, name: &str, email: &str) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE users SET name = $2, email = $3, updated_at = now(),
                email_verified_at = CASE WHEN lower(email) = lower($3) THEN email_verified_at END
         WHERE id = $1",
    )
        .bind(id)
        .bind(name.trim())
        .bind(email.trim())
        .execute(c)
        .await?;
    Ok(())
}

pub async fn set_password(c: &mut PgConnection, id: Uuid, hash: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET password_hash = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(hash)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn verify_email(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET email_verified_at = now() WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Los enlaces que se enviaron al correo anterior dejan de servir.
pub async fn drop_links(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM user_tokens WHERE user_id = $1").bind(id).execute(c).await?;
    Ok(())
}
