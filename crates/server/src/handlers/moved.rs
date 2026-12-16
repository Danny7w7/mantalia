//! Lo que ahora se maneja en el panel: las direcciones de las páginas que había
//! antes abren lo mismo allá.

use axum::extract::{Path, Query, RawQuery};
use axum::response::Redirect;
use serde::Deserialize;
use uuid::Uuid;

use super::PANEL;
use crate::models::catalog::CatalogKind;
use crate::models::entry::EntryKind;

#[derive(Deserialize)]
pub struct ForVehicle {
    vehicle: Option<Uuid>,
}

/// Los filtros se llaman igual en el panel.
fn with_query(path: &str, query: Option<String>) -> Redirect {
    let query = query.map(|q| format!("?{q}")).unwrap_or_default();
    Redirect::to(&format!("{PANEL}{path}{query}"))
}

pub async fn history(RawQuery(q): RawQuery) -> Redirect {
    with_query("historico", q)
}

pub async fn reports(RawQuery(q): RawQuery) -> Redirect {
    with_query("informes", q)
}

pub async fn report(Path(tab): Path<String>, RawQuery(q): RawQuery) -> Redirect {
    // Solo letras: lo demás no es un informe y podría cambiar la dirección.
    let tab: String = tab.chars().filter(char::is_ascii_lowercase).collect();
    with_query(&format!("informes/{tab}"), q)
}

pub async fn home() -> Redirect {
    Redirect::to(PANEL)
}

pub async fn new_entry(Path(kind): Path<String>, Query(q): Query<ForVehicle>) -> Redirect {
    let Some(kind) = EntryKind::parse(&kind) else { return Redirect::to(PANEL) };
    let vehicle = q.vehicle.map(|id| format!("&vehicle={id}")).unwrap_or_default();
    Redirect::to(&format!("{PANEL}?new={}{vehicle}", kind.as_str()))
}

/// El detalle: desde ahí se corrige, si se puede.
pub async fn entry(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}historico?open={id}"))
}

pub async fn vehicles() -> Redirect {
    Redirect::to(&format!("{PANEL}vehiculos"))
}

pub async fn new_vehicle() -> Redirect {
    Redirect::to(&format!("{PANEL}?new=vehicle"))
}

pub async fn edit_vehicle(Path(id): Path<Uuid>) -> Redirect {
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

pub async fn members() -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios"))
}

pub async fn new_member() -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios?new=person"))
}

pub async fn edit_member(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios?edit=person&id={id}"))
}

pub async fn profiles() -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios/perfiles"))
}

pub async fn new_profile() -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios/perfiles?new=profile"))
}

pub async fn edit_profile(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}usuarios/perfiles?edit=profile&id={id}"))
}

pub async fn settings() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/cuenta"))
}

pub async fn my_user() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion"))
}

pub async fn list(Path(kind): Path<String>) -> Redirect {
    // Con una que no existe, el panel abre la primera.
    let kind = CatalogKind::from_slug(&kind).map(|k| k.slug()).unwrap_or_default();
    Redirect::to(&format!("{PANEL}configuracion/listas/{kind}"))
}

pub async fn files() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/archivos"))
}

pub async fn changes() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/cambios"))
}

pub async fn accounts() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/cuentas"))
}

pub async fn forms() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/checklists"))
}

pub async fn new_form() -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/checklists?new=checklist-form"))
}

pub async fn edit_form(Path(id): Path<Uuid>) -> Redirect {
    Redirect::to(&format!("{PANEL}configuracion/checklists?edit=checklist-form&id={id}"))
}
