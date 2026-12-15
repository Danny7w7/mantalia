use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub email: String,
    pub password_hash: Option<String>,
    pub name: String,
}

pub async fn by_email(c: &mut PgConnection, email: &str) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as::<_, UserRow>(
        "SELECT id, email, password_hash, name FROM users WHERE lower(email) = lower($1)",
    )
    .bind(email.trim())
    .fetch_optional(c)
    .await
}

pub async fn by_id(c: &mut PgConnection, id: Uuid) -> sqlx::Result<UserRow> {
    sqlx::query_as::<_, UserRow>("SELECT id, email, password_hash, name FROM users WHERE id = $1")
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

pub async fn update_profile(c: &mut PgConnection, id: Uuid, name: &str, email: &str) -> sqlx::Result<()> {
    sqlx::query("UPDATE users SET name = $2, email = $3, updated_at = now() WHERE id = $1")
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
