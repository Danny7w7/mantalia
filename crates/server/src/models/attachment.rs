use chrono::{DateTime, Utc};
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct AttachmentRow {
    pub id: Uuid,
    pub entry_id: Uuid,
    pub entry_kind: String,
    pub vehicle_id: Uuid,
    pub file_name: String,
    pub content_type: String,
    pub size_bytes: i64,
    pub storage_key: String,
    pub created_at: DateTime<Utc>,
}

impl AttachmentRow {
    pub fn is_image(&self) -> bool {
        self.content_type.starts_with("image/")
    }
}

/// Tipos de archivo permitidos.
pub const ALLOWED: &[&str] = &[
    "image/jpeg",
    "image/png",
    "image/webp",
    "image/gif",
    "application/pdf",
    "text/plain",
    "text/csv",
];
pub const MAX_FILE_BYTES: usize = 10 * 1024 * 1024;

const SELECT: &str = "SELECT a.id, a.entry_id, e.kind AS entry_kind, e.vehicle_id, a.file_name, a.content_type,
        a.size_bytes, a.storage_key, a.created_at
    FROM attachments a JOIN entries e ON e.id = a.entry_id";

pub async fn for_entry(c: &mut PgConnection, entry_id: Uuid) -> sqlx::Result<Vec<AttachmentRow>> {
    sqlx::query_as::<_, AttachmentRow>(&format!("{SELECT} WHERE a.entry_id = $1 ORDER BY a.created_at"))
        .bind(entry_id)
        .fetch_all(c)
        .await
}

pub async fn all(c: &mut PgConnection) -> sqlx::Result<Vec<AttachmentRow>> {
    sqlx::query_as::<_, AttachmentRow>(&format!("{SELECT} ORDER BY a.created_at DESC")).fetch_all(c).await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<AttachmentRow> {
    sqlx::query_as::<_, AttachmentRow>(&format!("{SELECT} WHERE a.id = $1")).bind(id).fetch_one(c).await
}

pub async fn used_bytes(c: &mut PgConnection) -> sqlx::Result<i64> {
    sqlx::query_scalar::<_, Option<i64>>("SELECT sum(size_bytes)::bigint FROM attachments")
        .fetch_one(c)
        .await
        .map(|v| v.unwrap_or(0))
}

pub async fn insert(
    c: &mut PgConnection,
    account_id: Uuid,
    entry_id: Uuid,
    file_name: &str,
    content_type: &str,
    size: i64,
    storage_key: &str,
    created_by: Uuid,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO attachments (id, account_id, entry_id, file_name, content_type, size_bytes, storage_key, created_by)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(account_id)
    .bind(entry_id)
    .bind(file_name)
    .bind(content_type)
    .bind(size)
    .bind(storage_key)
    .bind(created_by)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM attachments WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

pub async fn storage_keys_for_entry(c: &mut PgConnection, entry_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar::<_, String>("SELECT storage_key FROM attachments WHERE entry_id = $1")
        .bind(entry_id)
        .fetch_all(c)
        .await
}

pub async fn storage_keys_for_vehicle(c: &mut PgConnection, vehicle_id: Uuid) -> sqlx::Result<Vec<String>> {
    sqlx::query_scalar::<_, String>(
        "SELECT a.storage_key FROM attachments a JOIN entries e ON e.id = a.entry_id WHERE e.vehicle_id = $1",
    )
    .bind(vehicle_id)
    .fetch_all(c)
    .await
}

/// Espacio usado por tipo de registro.
pub async fn usage_by_kind(c: &mut PgConnection) -> sqlx::Result<Vec<(String, i64, i64)>> {
    sqlx::query_as::<_, (String, i64, i64)>(
        "SELECT e.kind, count(*)::bigint, sum(a.size_bytes)::bigint
         FROM attachments a JOIN entries e ON e.id = a.entry_id GROUP BY e.kind ORDER BY 3 DESC",
    )
    .fetch_all(c)
    .await
}
