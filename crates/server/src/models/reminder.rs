use chrono::{DateTime, NaiveDate, Utc};
use mantalia_core::reminders::{self, RepeatUnit};
use rust_decimal::prelude::*;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct ReminderRow {
    pub id: Uuid,
    pub vehicle_id: Uuid,
    pub target_kind: String,
    pub type_id: Uuid,
    pub type_name: String,
    pub repeat: bool,
    pub due_odometer: Option<Decimal>,
    pub due_date: Option<NaiveDate>,
    pub repeat_distance: Option<Decimal>,
    pub repeat_every: Option<i32>,
    pub repeat_unit: Option<String>,
    pub notes: Option<String>,
    pub completed_at: Option<DateTime<Utc>>,
    pub last_notified_at: Option<DateTime<Utc>>,
}

impl ReminderRow {
    pub fn repeat_unit(&self) -> Option<RepeatUnit> {
        self.repeat_unit.as_deref().and_then(RepeatUnit::parse)
    }
    pub fn target_label(&self) -> &'static str {
        if self.target_kind == "service" {
            "Servicio"
        } else {
            "Gasto"
        }
    }
    /// `distance`: la distancia de repetición ya formateada, con su unidad.
    pub fn repeat_text(&self, distance: Option<String>) -> String {
        if !self.repeat {
            return "Una sola vez".into();
        }
        let mut parts = Vec::new();
        parts.extend(distance);
        if let (Some(n), Some(u)) = (self.repeat_every, self.repeat_unit()) {
            parts.push(format!("{n} {}", u.label(n)));
        }
        if parts.is_empty() {
            "Se repite".into()
        } else {
            format!("Cada {}", parts.join(" o "))
        }
    }
}

const SELECT: &str = "SELECT r.id, r.vehicle_id, r.target_kind, r.type_id, c.name AS type_name,
        r.repeat, r.due_odometer, r.due_date, r.repeat_distance, r.repeat_every,
        r.repeat_unit, r.notes, r.completed_at, r.last_notified_at
    FROM reminders r JOIN catalog_items c ON c.id = r.type_id";

pub async fn list(c: &mut PgConnection, vehicle_ids: &[Uuid], include_completed: bool) -> sqlx::Result<Vec<ReminderRow>> {
    sqlx::query_as::<_, ReminderRow>(&format!(
        "{SELECT} WHERE r.vehicle_id = ANY($1) AND ($2 OR r.completed_at IS NULL)
         ORDER BY r.completed_at NULLS FIRST, r.due_date NULLS LAST, r.due_odometer NULLS LAST"
    ))
    .bind(vehicle_ids)
    .bind(include_completed)
    .fetch_all(c)
    .await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<ReminderRow> {
    sqlx::query_as::<_, ReminderRow>(&format!("{SELECT} WHERE r.id = $1")).bind(id).fetch_one(c).await
}

pub struct ReminderInput {
    pub vehicle_id: Uuid,
    pub target_kind: String,
    pub type_id: Uuid,
    pub repeat: bool,
    pub due_odometer: Option<Decimal>,
    pub due_date: Option<NaiveDate>,
    pub repeat_distance: Option<Decimal>,
    pub repeat_every: Option<i32>,
    pub repeat_unit: Option<RepeatUnit>,
    pub notes: Option<String>,
}

pub async fn save(
    c: &mut PgConnection,
    account_id: Uuid,
    id: Option<Uuid>,
    created_by: Uuid,
    r: &ReminderInput,
) -> sqlx::Result<Uuid> {
    match id {
        None => {
            let id = Uuid::now_v7();
            sqlx::query(
                "INSERT INTO reminders (id, account_id, vehicle_id, target_kind, type_id, repeat, due_odometer, due_date,
                    repeat_distance, repeat_every, repeat_unit, notes, created_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)",
            )
            .bind(id)
            .bind(account_id)
            .bind(r.vehicle_id)
            .bind(&r.target_kind)
            .bind(r.type_id)
            .bind(r.repeat)
            .bind(r.due_odometer)
            .bind(r.due_date)
            .bind(r.repeat_distance)
            .bind(r.repeat_every)
            .bind(r.repeat_unit.map(|u| u.as_str()))
            .bind(&r.notes)
            .bind(created_by)
            .execute(c)
            .await?;
            Ok(id)
        }
        Some(id) => {
            sqlx::query(
                "UPDATE reminders SET vehicle_id = $2, target_kind = $3, type_id = $4, repeat = $5, due_odometer = $6,
                    due_date = $7, repeat_distance = $8, repeat_every = $9, repeat_unit = $10, notes = $11,
                    completed_at = NULL, last_notified_at = NULL, updated_at = now()
                 WHERE id = $1",
            )
            .bind(id)
            .bind(r.vehicle_id)
            .bind(&r.target_kind)
            .bind(r.type_id)
            .bind(r.repeat)
            .bind(r.due_odometer)
            .bind(r.due_date)
            .bind(r.repeat_distance)
            .bind(r.repeat_every)
            .bind(r.repeat_unit.map(|u| u.as_str()))
            .bind(&r.notes)
            .execute(c)
            .await?;
            Ok(id)
        }
    }
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM reminders WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

pub async fn mark_notified(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("UPDATE reminders SET last_notified_at = now() WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Al registrar un gasto o servicio, los recordatorios abiertos de ese tipo en
/// ese vehículo se cumplen: si se repiten, se reprograman desde este registro;
/// si no, quedan completados. Devuelve cuántos se actualizaron.
pub async fn fulfil(
    c: &mut PgConnection,
    vehicle_id: Uuid,
    target_kind: &str,
    type_ids: &[Uuid],
    odometer: Option<Decimal>,
    date: NaiveDate,
) -> sqlx::Result<usize> {
    let open = sqlx::query_as::<_, ReminderRow>(&format!(
        "{SELECT} WHERE r.vehicle_id = $1 AND r.target_kind = $2 AND r.type_id = ANY($3) AND r.completed_at IS NULL"
    ))
    .bind(vehicle_id)
    .bind(target_kind)
    .bind(type_ids)
    .fetch_all(&mut *c)
    .await?;
    for r in &open {
        if r.repeat {
            let (odo, next_date) = reminders::next_due(
                odometer.and_then(|o| o.to_f64()),
                date,
                r.repeat_distance.and_then(|d| d.to_f64()),
                r.repeat_every,
                r.repeat_unit(),
            );
            // Si el registro no tiene odómetro, se mantiene el anterior más el intervalo.
            let odo = odo.or_else(|| match (r.due_odometer, r.repeat_distance) {
                (Some(d), Some(i)) => (d + i).to_f64(),
                _ => None,
            });
            sqlx::query(
                "UPDATE reminders SET due_odometer = $2, due_date = $3, last_notified_at = NULL, updated_at = now()
                 WHERE id = $1",
            )
            .bind(r.id)
            .bind(odo.and_then(Decimal::from_f64).map(|d| d.round_dp(1)))
            .bind(next_date.or(r.due_date))
            .execute(&mut *c)
            .await?;
        } else {
            sqlx::query("UPDATE reminders SET completed_at = now(), updated_at = now() WHERE id = $1")
                .bind(r.id)
                .execute(&mut *c)
                .await?;
        }
    }
    Ok(open.len())
}
