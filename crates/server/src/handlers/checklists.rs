//! API de los checklists: los formularios de la cuenta, con cuál se llena uno y lo que
//! se respondió. Guardarlos y borrarlos va por las acciones del panel (`api.rs`).

use std::collections::HashSet;

use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use mantalia_core::checklist::{self, FieldKind, Question};
use mantalia_core::permissions::{Action, Module};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::api::{body, optional, required, visible, ApiError};
use crate::auth::Ctx;
use crate::error::{AppError, AppResult};
use crate::models::entry::{self, EntryKind};
use crate::models::fleet::Checklist;
use crate::models::form::{self, FormRow};
use crate::views::Opt;
use crate::AppState;

// ---------------------------------------------------------------------------
// Formularios
// ---------------------------------------------------------------------------

#[derive(Serialize)]
pub struct FormView {
    id: Uuid,
    title: String,
    description: String,
    questions: Vec<Question>,
    active: bool,
    /// Cuántos checklists se han llenado con él.
    uses: i64,
}

impl From<FormRow> for FormView {
    fn from(f: FormRow) -> Self {
        Self {
            id: f.id,
            title: f.title,
            description: f.description.unwrap_or_default(),
            questions: f.questions.0,
            active: f.active,
            uses: f.uses,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FormsPage {
    kinds: Vec<Opt>,
    forms: Vec<FormView>,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
}

#[derive(Deserialize)]
pub struct FormBody {
    title: String,
    description: String,
    questions: Vec<Question>,
    active: bool,
}

pub async fn forms(State(state): State<AppState>, ctx: Result<Ctx, AppError>) -> Result<Json<FormsPage>, ApiError> {
    Ok(Json(page(&state, &ctx?).await?))
}

pub(crate) async fn page(state: &AppState, ctx: &Ctx) -> AppResult<FormsPage> {
    ctx.require(Module::Forms, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let forms = form::list(&mut tx, false).await?;
    tx.commit().await?;
    Ok(FormsPage {
        kinds: FieldKind::ALL.iter().map(|k| Opt::new(k.as_str(), k.label())).collect(),
        forms: forms.into_iter().map(FormView::from).collect(),
        can_create: ctx.can(Module::Forms, Action::Create),
        can_edit: ctx.can(Module::Forms, Action::Edit),
        can_delete: ctx.can(Module::Forms, Action::Delete),
    })
}

/// Las preguntas sin espacios ni opciones repetidas, cada una con su id.
fn check_questions(questions: Vec<Question>) -> AppResult<Vec<Question>> {
    if questions.is_empty() || questions.len() > 100 {
        return Err(AppError::BadRequest("agrega entre 1 y 100 preguntas".into()));
    }
    let mut ids = HashSet::new();
    let mut checked = Vec::with_capacity(questions.len());
    for (i, q) in questions.into_iter().enumerate() {
        let n = i + 1;
        let label = required(&q.label, 300, &format!("el texto de la pregunta {n}"))?;
        let mut options: Vec<String> = Vec::new();
        if q.kind.has_options() {
            for o in q.options.iter().map(|o| o.trim()).filter(|o| !o.is_empty()) {
                let o = required(o, 120, &format!("la opción de la pregunta {n}"))?;
                if !options.contains(&o) {
                    options.push(o);
                }
            }
            if options.is_empty() || options.len() > 50 {
                return Err(AppError::BadRequest(format!("la pregunta {n} necesita entre 1 y 50 opciones")));
            }
        }
        // Con el mismo id se compara con lo que se respondió antes.
        let mut id = q.id.trim().to_string();
        if id.is_empty() || id.len() > 60 || !ids.insert(id.clone()) {
            id = format!("q{}", Uuid::now_v7().simple());
            ids.insert(id.clone());
        }
        checked.push(Question { id, label, options, ..q });
    }
    Ok(checked)
}

struct Parsed {
    title: String,
    description: Option<String>,
    questions: Vec<Question>,
    active: bool,
}

fn parse(form: FormBody) -> AppResult<Parsed> {
    Ok(Parsed {
        title: required(&form.title, 120, "el título")?,
        description: optional(Some(&form.description), 500, "la descripción")?,
        questions: check_questions(form.questions)?,
        active: form.active,
    })
}

pub async fn create_form(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    sent: Result<Json<FormBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Forms, Action::Create)?;
    let f = parse(body(sent)?)?;
    let mut tx = ctx.tx(&state.db).await?;
    form::insert(&mut tx, ctx.account.id, &f.title, f.description.as_deref(), &f.questions).await?;
    tx.commit().await?;
    Ok(StatusCode::CREATED)
}

pub async fn update_form(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
    sent: Result<Json<FormBody>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Forms, Action::Edit)?;
    let f = parse(body(sent)?)?;
    let mut tx = ctx.tx(&state.db).await?;
    form::get(&mut tx, id).await?;
    form::update(&mut tx, id, &f.title, f.description.as_deref(), &f.questions, f.active).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn delete_form(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Forms, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    if form::get(&mut tx, id).await?.uses > 0 {
        let message = "ya hay checklists llenos con este formulario. Desactívalo en lugar de borrarlo";
        return Err(AppError::BadRequest(message.into()).into());
    }
    form::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

// ---------------------------------------------------------------------------
// Checklists
// ---------------------------------------------------------------------------

/// Los formularios que se pueden llenar. No hace falta permiso para verlos en la
/// configuración, solo para llenar un checklist.
pub async fn fillable(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
) -> Result<Json<Vec<FormView>>, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Checklist, Action::Create)?;
    let mut tx = ctx.tx(&state.db).await?;
    let forms = form::list(&mut tx, true).await?;
    tx.commit().await?;
    Ok(Json(forms.into_iter().map(FormView::from).collect()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChecklistPage {
    checklist: Checklist,
    title: String,
    vehicle: String,
    driver: String,
    /// Las que tenía el formulario al llenarlo.
    questions: Vec<Question>,
    /// Ids de las respuestas distintas a las del checklist anterior.
    changed: Vec<String>,
    can_edit: bool,
    can_delete: bool,
}

pub async fn show(
    State(state): State<AppState>,
    ctx: Result<Ctx, AppError>,
    Path(id): Path<Uuid>,
) -> Result<Json<ChecklistPage>, ApiError> {
    let ctx = ctx?;
    ctx.require(Module::Checklist, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let e = entry::get(&mut tx, id).await?;
    if e.kind() != EntryKind::Checklist || !visible(&ctx, &e) {
        return Err(AppError::NotFound.into());
    }
    let vehicle = ctx.vehicle(e.row.vehicle_id)?;
    let checklist = Checklist::from_entry(&e, &ctx.fmt);
    let previous = match e.row.form_id {
        Some(form) => entry::previous_answers(&mut tx, vehicle.id, form, e.row.occurred_at, Some(id)).await?,
        None => None,
    };
    tx.commit().await?;
    let questions = e.row.form_snapshot.as_ref().map(|s| s.0.clone()).unwrap_or_default();
    Ok(Json(ChecklistPage {
        changed: previous.map(|p| checklist::changed(&questions, &p, &checklist.answers)).unwrap_or_default(),
        title: e.headline(),
        vehicle: vehicle.display(),
        driver: e.row.member_name.clone().unwrap_or_default(),
        questions,
        checklist,
        // El panel solo corrige lo de los vehículos activos.
        can_edit: vehicle.active && ctx.can(Module::Checklist, Action::Edit),
        can_delete: vehicle.active && ctx.can(Module::Checklist, Action::Delete),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_get_an_id_and_clean_options() {
        let q = |id: &str, kind, options: &[&str]| Question {
            id: id.into(),
            label: " Frenos ".into(),
            kind,
            required: true,
            options: options.iter().map(|o| o.to_string()).collect(),
        };
        let checked = check_questions(vec![
            q("q1", FieldKind::Radio, &["Bien", " Bien", "", "Mal"]),
            q("q1", FieldKind::Text, &["sobra"]),
        ])
        .unwrap();
        assert_eq!(checked[0].options, ["Bien", "Mal"]);
        assert_eq!((checked[0].id.as_str(), checked[0].label.as_str()), ("q1", "Frenos"));
        assert_ne!(checked[1].id, "q1");
        assert!(checked[1].options.is_empty());
        assert!(check_questions(vec![]).is_err());
        assert!(check_questions(vec![q("q1", FieldKind::Select, &[" "])]).is_err());
    }
}
