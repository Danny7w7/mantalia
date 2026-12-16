//! Los vehículos y los recordatorios se manejan en el panel: las direcciones de
//! las páginas que había antes abren lo mismo allá.

use axum::extract::{Path, Query};
use axum::response::Redirect;
use serde::Deserialize;
use uuid::Uuid;

use super::PANEL;

#[derive(Deserialize)]
pub struct ForVehicle {
    vehicle: Option<Uuid>,
}

pub async fn list() -> Redirect {
    Redirect::to(&format!("{PANEL}vehiculos"))
}

pub async fn new_page() -> Redirect {
    Redirect::to(&format!("{PANEL}?new=vehicle"))
}

pub async fn edit_page(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}?edit=vehicle&id={id}"))
}

pub async fn reminders() -> Redirect {
    Redirect::to(&format!("{PANEL}mantenimiento"))
}

pub async fn new_reminder(Query(q): Query<ForVehicle>) -> Redirect {
    let vehicle = q.vehicle.map(|id| format!("&vehicle={id}")).unwrap_or_default();
    Redirect::to(&format!("{PANEL}?new=plan{vehicle}"))
}

pub async fn edit_reminder(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}?edit=plan&id={id}"))
}
