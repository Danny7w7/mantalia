//! Formularios de checklist: crear, editar y borrar.

use askama::Template;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use mantalia_core::checklist::{FieldKind, Question};
use mantalia_core::permissions::{Action, Module};
use uuid::Uuid;

use super::{done, render};
use crate::auth::Ctx;
use crate::error::AppResult;
use crate::forms::{FormErrors, FormValues};
use crate::models::form;
use crate::views::Opt;
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

pub struct FormItem {
    pub id: String,
    pub title: String,
    pub description: String,
    pub questions: usize,
    pub uses: i64,
    pub active: bool,
}

#[derive(Template)]
#[template(path = "settings/forms.html")]
struct FormsPage {
    ctx: Ctx,
    nav: &'static str,
    items: Vec<FormItem>,
    can_create: bool,
}

pub async fn forms_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let forms = form::list(&mut tx, false).await?;
    tx.commit().await?;
    let items = forms
        .into_iter()
        .map(|f| FormItem {
            id: f.id.to_string(),
            title: f.title,
            description: f.description.unwrap_or_default(),
            questions: f.questions.0.len(),
            uses: f.uses,
            active: f.active,
        })
        .collect();
    let page = FormsPage { nav: "settings", items, can_create: ctx.can(Module::Forms, Action::Create), ctx };
    Ok(render(&page)?.into_response())
}

#[derive(Template)]
#[template(path = "settings/form_builder.html")]
struct FormBuilderPage {
    ctx: Ctx,
    nav: &'static str,
    action: String,
    editing: bool,
    readonly: bool,
    can_delete: bool,
    title: String,
    description: String,
    active: bool,
    questions_json: String,
    kinds: Vec<Opt>,
    errors: FormErrors,
}

#[allow(clippy::too_many_arguments)]
fn builder_render(
    ctx: Ctx,
    id: Option<Uuid>,
    title: String,
    description: String,
    active: bool,
    questions: &[Question],
    errors: FormErrors,
) -> AppResult<Response> {
    let page = FormBuilderPage {
        nav: "settings",
        action: id.map(|id| format!("/settings/forms/{id}")).unwrap_or_else(|| "/settings/forms/new".into()),
        editing: id.is_some(),
        readonly: !ctx.can(Module::Forms, if id.is_some() { Action::Edit } else { Action::Create }),
        can_delete: id.is_some() && ctx.can(Module::Forms, Action::Delete),
        title,
        description,
        active,
        questions_json: serde_json::to_string(questions).unwrap_or_else(|_| "[]".into()),
        kinds: FieldKind::ALL.iter().map(|k| Opt::new(k.as_str(), k.label())).collect(),
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn form_new(ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Create)?;
    let q = vec![Question {
        id: "q1".into(),
        label: String::new(),
        kind: FieldKind::Radio,
        required: true,
        options: vec!["Bien".into(), "Con problemas".into()],
    }];
    builder_render(ctx, None, String::new(), String::new(), true, &q, FormErrors::default())
}

pub async fn form_edit(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let f = form::get(&mut tx, id).await?;
    tx.commit().await?;
    builder_render(ctx, Some(id), f.title, f.description.unwrap_or_default(), f.active, &f.questions.0, FormErrors::default())
}

fn parse_questions(raw: &str, errors: &mut FormErrors) -> Vec<Question> {
    let mut qs: Vec<Question> = match serde_json::from_str(raw) {
        Ok(q) => q,
        Err(_) => {
            errors.add("questions", "No se pudieron leer las preguntas.");
            return vec![];
        }
    };
    let mut seen = std::collections::HashSet::new();
    for (i, q) in qs.iter_mut().enumerate() {
        q.label = q.label.trim().to_string();
        q.options = q.options.iter().map(|o| o.trim().to_string()).filter(|o| !o.is_empty()).collect();
        if q.id.trim().is_empty() || !seen.insert(q.id.clone()) {
            q.id = format!("q{}", Uuid::now_v7().simple());
            seen.insert(q.id.clone());
        }
        if q.label.is_empty() {
            errors.add("questions", format!("La pregunta {} no tiene texto.", i + 1));
        }
        if q.kind.has_options() && q.options.is_empty() {
            errors.add("questions", format!("La pregunta {} necesita al menos una opción.", i + 1));
        }
        if !q.kind.has_options() {
            q.options.clear();
        }
    }
    if qs.is_empty() {
        errors.add("questions", "Agrega al menos una pregunta.");
    }
    qs
}

async fn form_save(state: AppState, ctx: Ctx, jar: CookieJar, id: Option<Uuid>, pairs: Vec<(String, String)>) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut errors = FormErrors::default();
    let title = v.get("title").trim().to_string();
    if title.is_empty() {
        errors.add("title", "Escribe un título.");
    }
    let questions = parse_questions(v.get("questions_json"), &mut errors);
    let description = v.text("description");
    let active = v.checked("active") || id.is_none();
    if errors.any() {
        return builder_render(ctx, id, title, description.unwrap_or_default(), active, &questions, errors);
    }
    let mut tx = ctx.tx(&state.db).await?;
    match id {
        Some(id) => form::update(&mut tx, id, &title, description.as_deref(), &questions, active).await?,
        None => {
            form::insert(&mut tx, ctx.account.id, &title, description.as_deref(), &questions).await?;
        }
    }
    tx.commit().await?;
    Ok(done(jar, "Formulario guardado.", "/settings/forms").into_response())
}

pub async fn form_create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Create)?;
    form_save(state, ctx, jar, None, pairs).await
}

pub async fn form_update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Edit)?;
    form_save(state, ctx, jar, Some(id), pairs).await
}

pub async fn form_delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Forms, Action::Delete)?;
    let mut tx = ctx.tx(&state.db).await?;
    let f = form::get(&mut tx, id).await?;
    if f.uses > 0 {
        tx.rollback().await?;
        return Ok(done(jar, "Este formulario ya tiene checklists registrados: desactívalo en lugar de borrarlo.", "/settings/forms").into_response());
    }
    form::delete(&mut tx, id).await?;
    tx.commit().await?;
    Ok(done(jar, "Formulario borrado.", "/settings/forms").into_response())
}
