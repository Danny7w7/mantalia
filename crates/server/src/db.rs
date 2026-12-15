use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub type Tx = Transaction<'static, Postgres>;

pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    let pool = PgPoolOptions::new().max_connections(20).connect(url).await?;
    sqlx::migrate!("../../migrations").run(&pool).await?;
    Ok(pool)
}

/// Abre una transacción con la cuenta y el usuario activos. Row Level
/// Security usa estos valores para que solo se vean las filas de la cuenta.
pub async fn scoped(pool: &PgPool, account_id: Option<Uuid>, user_id: Option<Uuid>) -> sqlx::Result<Tx> {
    let mut tx = pool.begin().await?;
    sqlx::query("SELECT set_config('app.account_id', $1, true), set_config('app.user_id', $2, true)")
        .bind(account_id.map(|a| a.to_string()).unwrap_or_default())
        .bind(user_id.map(|u| u.to_string()).unwrap_or_default())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}
