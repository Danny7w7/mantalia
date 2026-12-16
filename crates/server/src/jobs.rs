//! Tareas periódicas: avisos de recordatorios por correo y limpieza de sesiones.

use std::time::Duration;

use chrono::Utc;
use mantalia_core::reminders::{self, Status};
use rust_decimal::prelude::*;
use uuid::Uuid;

use crate::db;
use crate::fmt::Fmt;
use crate::models::{account, member, reminder, vehicle};
use crate::AppState;

pub fn spawn(state: AppState) {
    tokio::spawn(async move {
        // Primera pasada poco después de arrancar, luego cada hora.
        tokio::time::sleep(Duration::from_secs(30)).await;
        let mut tick = tokio::time::interval(Duration::from_secs(3600));
        loop {
            tick.tick().await;
            if let Err(e) = cleanup(&state).await {
                tracing::warn!(error = ?e, "limpieza de sesiones");
            }
            if let Err(e) = notify_reminders(&state).await {
                tracing::warn!(error = ?e, "avisos de recordatorios");
            }
        }
    });
}

async fn cleanup(state: &AppState) -> anyhow::Result<()> {
    sqlx::query("DELETE FROM sessions WHERE expires_at < now()").execute(&state.db).await?;
    sqlx::query("DELETE FROM user_tokens WHERE expires_at < now() - interval '7 days'").execute(&state.db).await?;
    let accounts: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM accounts").fetch_all(&state.db).await?;
    for account_id in accounts {
        let mut tx = db::scoped(&state.db, Some(account_id), None).await?;
        crate::models::api_key::prune_idempotency(&mut tx).await?;
        tx.commit().await?;
    }
    Ok(())
}

/// Envía un correo por cada recordatorio vencido o próximo que no se haya
/// avisado en la última semana.
async fn notify_reminders(state: &AppState) -> anyhow::Result<()> {
    let accounts: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM accounts").fetch_all(&state.db).await?;
    for account_id in accounts {
        let mut tx = db::scoped(&state.db, Some(account_id), None).await?;
        let acc = account::get(&mut tx, account_id).await?;
        let fmt = Fmt::from_account(&acc);
        let vehicles: Vec<(Uuid, String, String, String, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT id, brand, model, distance_unit, name, plate FROM vehicles WHERE active",
        )
        .fetch_all(&mut *tx)
        .await?;
        if vehicles.is_empty() {
            tx.commit().await?;
            continue;
        }
        let ids: Vec<Uuid> = vehicles.iter().map(|v| v.0).collect();
        let rows = reminder::list(&mut tx, &ids, false).await?;
        let odos = vehicle::last_odometers(&mut tx, &ids).await?;
        let today = fmt.today();
        for r in rows {
            if r.last_notified_at.map(|t| Utc::now() - t < chrono::Duration::days(7)).unwrap_or(false) {
                continue;
            }
            let due = reminders::due(
                r.due_odometer.and_then(|d| d.to_f64()),
                r.due_date,
                odos.get(&r.vehicle_id).and_then(|d| d.to_f64()),
                today,
                acc.reminder_advance_distance as f64,
                acc.reminder_advance_days as i64,
            );
            if due.status == Status::Ok {
                continue;
            }
            let Some(v) = vehicles.iter().find(|v| v.0 == r.vehicle_id) else { continue };
            let unit = mantalia_core::units::DistanceUnit::parse(&v.3).unwrap_or(mantalia_core::units::DistanceUnit::Km).label();
            let name = v.4.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| format!("{} {}", v.1, v.2));
            let label = match &v.5 {
                Some(p) if !p.is_empty() => format!("{p} · {name}"),
                _ => name,
            };
            let mut lines = Vec::new();
            if let (Some(o), Some(left)) = (r.due_odometer, due.distance_left) {
                lines.push(format!(
                    "Odómetro: {} {unit} ({})",
                    fmt.odo(&o),
                    if left >= 0.0 { format!("faltan {} {unit}", fmt.int(&left)) } else { format!("pasó hace {} {unit}", fmt.int(&-left)) }
                ));
            }
            if let (Some(d), Some(days)) = (r.due_date, due.days_left) {
                lines.push(format!("Fecha: {} ({})", fmt.date(&d), mantalia_core::format::relative_days(days).to_lowercase()));
            }
            let state_text = if due.status == Status::Overdue { "está vencido" } else { "vence pronto" };
            let subject = format!("{}: {} {state_text}", label, r.type_name);
            let body = format!(
                "El recordatorio «{}» del vehículo {label} {state_text}.\n\n{}\n\nCuando lo hagas, regístralo en Mantalia y el recordatorio se actualizará solo:\n{}/entries/new/{}?vehicle={}\n\nCuenta: {}\n",
                r.type_name,
                lines.join("\n"),
                state.config.base_url,
                r.target_kind,
                r.vehicle_id,
                acc.name
            );
            let emails = member::notification_emails(&mut tx, account_id, r.vehicle_id).await?;
            let mut sent = emails.is_empty();
            for email in &emails {
                sent |= state.mailer.send(email, &subject, &body).await;
            }
            // Si el correo falló, se intenta de nuevo en la siguiente pasada.
            if sent {
                reminder::mark_notified(&mut tx, r.id).await?;
            }
        }
        tx.commit().await?;
    }
    Ok(())
}
