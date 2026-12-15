use mantalia_core::checklist::Question;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct FormRow {
    pub id: Uuid,
    pub title: String,
    pub description: Option<String>,
    pub questions: Json<Vec<Question>>,
    pub active: bool,
    pub uses: i64,
}

const SELECT: &str = "SELECT f.id, f.title, f.description, f.questions, f.active,
        (SELECT count(*) FROM entries e WHERE e.form_id = f.id) AS uses
    FROM checklist_forms f";

pub async fn list(c: &mut PgConnection, only_active: bool) -> sqlx::Result<Vec<FormRow>> {
    sqlx::query_as::<_, FormRow>(&format!("{SELECT} WHERE ($1 = false OR f.active) ORDER BY lower(f.title)"))
        .bind(only_active)
        .fetch_all(c)
        .await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<FormRow> {
    sqlx::query_as::<_, FormRow>(&format!("{SELECT} WHERE f.id = $1")).bind(id).fetch_one(c).await
}

pub async fn insert(
    c: &mut PgConnection,
    account_id: Uuid,
    title: &str,
    description: Option<&str>,
    questions: &[Question],
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO checklist_forms (id, account_id, title, description, questions) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(id)
    .bind(account_id)
    .bind(title.trim())
    .bind(description)
    .bind(Json(questions))
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(
    c: &mut PgConnection,
    id: Uuid,
    title: &str,
    description: Option<&str>,
    questions: &[Question],
    active: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE checklist_forms SET title = $2, description = $3, questions = $4, active = $5, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(title.trim())
    .bind(description)
    .bind(Json(questions))
    .bind(active)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM checklist_forms WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}
