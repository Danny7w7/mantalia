//! Usuarios de la cuenta: conductores, gestores y administradores.

use askama::Template;
use axum::extract::{Path, State};
use axum::response::{IntoResponse, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use chrono::{Duration, Utc};
use mantalia_core::permissions::{Action, Module, VehicleScope};
use uuid::Uuid;

use super::{done, render};
use crate::auth::{self, Ctx};
use crate::error::{AppError, AppResult};
use crate::forms::{valid_email, FormErrors, FormValues, Reader};
use crate::models::member::{self, MemberInput, MemberRow, ProfileRow};
use crate::models::user;
use crate::views::Opt;
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

pub struct MemberItem {
    pub id: String,
    pub name: String,
    pub initials: String,
    pub email: String,
    pub phone: String,
    pub profile: String,
    pub license: String,
    pub license_status: &'static str,
    pub vehicles: String,
    pub access: &'static str,
    pub access_class: &'static str,
    pub can_invite: bool,
    pub active: bool,
    pub is_owner: bool,
    pub is_me: bool,
    /// No se puede tocar a quien tiene más permisos que uno.
    pub manageable: bool,
}

#[derive(Template)]
#[template(path = "members/list.html")]
struct ListPage {
    ctx: Ctx,
    nav: &'static str,
    items: Vec<MemberItem>,
    can_create: bool,
    can_edit: bool,
    can_delete: bool,
}

pub async fn list(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Members, Action::View)?;
    let mut tx = ctx.tx(&state.db).await?;
    let rows = member::list(&mut tx, ctx.account.id).await?;
    let profiles = member::profiles(&mut tx).await?;
    tx.commit().await?;
    let today = ctx.fmt.today();
    let items = rows
        .iter()
        .map(|m| {
            let scope_all = profiles.iter().find(|p| p.id == m.profile_id).map(|p| p.vehicle_scope() == VehicleScope::All).unwrap_or(true);
            let (license, license_status) = match m.license_expires_on {
                Some(d) => {
                    let days = (d - today).num_days();
                    let status = if days < 0 { "overdue" } else if days <= 30 { "soon" } else { "ok" };
                    (format!("Vence {}", ctx.fmt.date(&d)), status)
                }
                None => (String::new(), ""),
            };
            let (access, access_class) = if m.has_login {
                ("Con acceso", "ok")
            } else if m.user_id.is_some() {
                ("Invitación pendiente", "soon")
            } else {
                ("Sin acceso a la app", "muted")
            };
            MemberItem {
                id: m.id.to_string(),
                name: m.name.clone(),
                initials: m.initials(),
                email: m.email_text().to_string(),
                phone: m.phone_text().to_string(),
                profile: m.profile_name.clone(),
                license,
                license_status,
                vehicles: match m.vehicle_count {
                    _ if scope_all => "Todos".into(),
                    1 => "1 asignado".into(),
                    n => format!("{n} asignados"),
                },
                access,
                access_class,
                can_invite: !m.has_login && m.email.is_some() && m.active,
                active: m.active,
                is_owner: m.is_owner,
                is_me: m.id == ctx.member.id,
                manageable: profiles.iter().find(|p| p.id == m.profile_id).map(|p| ctx.can_grant(p)).unwrap_or(false),
            }
        })
        .collect();
    let page = ListPage {
        nav: "members",
        items,
        can_create: ctx.can(Module::Members, Action::Create),
        can_edit: ctx.can(Module::Members, Action::Edit),
        can_delete: ctx.can(Module::Members, Action::Delete),
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub struct ProfileOpt {
    pub id: String,
    pub name: String,
    pub description: &'static str,
    pub assigned: bool,
}

pub struct VehicleCheck {
    pub id: String,
    pub label: String,
    pub checked: bool,
    pub active: bool,
}

#[derive(Template)]
#[template(path = "members/form.html")]
struct FormPage {
    ctx: Ctx,
    nav: &'static str,
    action: String,
    editing: bool,
    is_owner: bool,
    has_login: bool,
    v: FormValues,
    errors: FormErrors,
    profiles: Vec<ProfileOpt>,
    vehicles: Vec<VehicleCheck>,
    categories: Vec<Opt>,
}

/// Perfiles que este usuario puede asignar (nunca con más permisos que los suyos).
async fn grantable_profiles(tx: &mut sqlx::PgConnection, ctx: &Ctx) -> AppResult<Vec<ProfileRow>> {
    Ok(member::profiles(tx).await?.into_iter().filter(|p| ctx.can_grant(p)).collect())
}

/// Nadie puede cambiar a un usuario que tiene más permisos que él.
pub async fn require_manageable(tx: &mut sqlx::PgConnection, ctx: &Ctx, m: &MemberRow) -> AppResult<()> {
    let p = member::profile(tx, m.profile_id).await?;
    if ctx.can_grant(&p) {
        Ok(())
    } else {
        Err(AppError::Forbidden)
    }
}

async fn form_page(state: &AppState, ctx: Ctx, existing: Option<&MemberRow>, v: FormValues, errors: FormErrors) -> AppResult<Response> {
    let mut tx = ctx.tx(&state.db).await?;
    let profiles = grantable_profiles(&mut tx, &ctx).await?;
    tx.commit().await?;
    let vehicles = ctx
        .vehicles
        .iter()
        .map(|x| VehicleCheck { id: x.id.to_string(), label: x.display(), checked: v.contains("vehicles", &x.id.to_string()), active: x.active })
        .collect();
    let page = FormPage {
        nav: "members",
        action: existing.map(|m| format!("/members/{}", m.id)).unwrap_or_else(|| "/members".into()),
        editing: existing.is_some(),
        is_owner: existing.map(|m| m.is_owner).unwrap_or(false),
        has_login: existing.map(|m| m.has_login).unwrap_or(false),
        profiles: profiles
            .iter()
            .map(|p: &ProfileRow| ProfileOpt {
                id: p.id.to_string(),
                name: p.name.clone(),
                description: p.description(),
                assigned: p.vehicle_scope() == VehicleScope::Assigned,
            })
            .collect(),
        vehicles,
        categories: ["A1", "A2", "B1", "B2", "B3", "C1", "C2", "C3", "A", "B", "C", "D", "E"]
            .iter()
            .map(|c| Opt::new(*c, *c))
            .collect(),
        v,
        errors,
        ctx,
    };
    Ok(render(&page)?.into_response())
}

pub async fn new_page(State(state): State<AppState>, ctx: Ctx) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Create)?;
    let mut tx = ctx.tx(&state.db).await?;
    let driver = member::profile_by_key(&mut tx, "driver").await?;
    tx.commit().await?;
    let mut v = FormValues::default();
    v.set("profile", driver.id.to_string());
    v.set("active", "on");
    v.set("invite", "on");
    if let Some(cur) = &ctx.current {
        v.push("vehicles", cur.id.to_string());
    }
    form_page(&state, ctx, None, v, FormErrors::default()).await
}

pub async fn edit_page(State(state): State<AppState>, ctx: Ctx, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let m = member::get(&mut tx, ctx.account.id, id).await?;
    require_manageable(&mut tx, &ctx, &m).await?;
    let vehicles = member::vehicle_ids(&mut tx, id).await?;
    tx.commit().await?;
    let mut v = FormValues::default();
    v.set("name", m.name.clone());
    v.set("email", m.email.clone().unwrap_or_default());
    v.set("phone", m.phone.clone().unwrap_or_default());
    v.set("profile", m.profile_id.to_string());
    v.set("license_number", m.license_number.clone().unwrap_or_default());
    v.set("license_category", m.license_category.clone().unwrap_or_default());
    v.set("license_expires_on", m.license_expires_on.map(|d| d.format("%Y-%m-%d").to_string()).unwrap_or_default());
    if m.active {
        v.set("active", "on");
    }
    for vid in vehicles {
        v.push("vehicles", vid.to_string());
    }
    form_page(&state, ctx, Some(&m), v, FormErrors::default()).await
}

/// Envía el acceso: invitación con enlace si no tiene contraseña, o aviso si ya usa Mantalia.
/// Siempre al correo con el que entra el usuario: el enlace da acceso a su cuenta.
async fn send_access(state: &AppState, ctx: &Ctx, user_id: Uuid, name: &str) -> AppResult<bool> {
    let mut tx = ctx.tx(&state.db).await?;
    let u = user::by_id(&mut tx, user_id).await?;
    let body = if u.password_hash.is_some() {
        tx.commit().await?;
        format!(
            "Hola, {name}.\n\n{} te agregó a la cuenta «{}» en Mantalia.\n\nEntra con tu correo y contraseña de siempre: {}/login\n",
            ctx.member.name, ctx.account.name, state.config.base_url
        )
    } else {
        let (token, hash) = auth::new_token();
        sqlx::query("INSERT INTO user_tokens (token_hash, user_id, purpose, expires_at) VALUES ($1, $2, 'invitation', $3)")
            .bind(hash)
            .bind(user_id)
            .bind(Utc::now() + Duration::days(7))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        format!(
            "Hola, {name}.\n\n{} te invitó a la cuenta «{}» en Mantalia, para llevar el control de los vehículos.\n\nCrea tu contraseña con este enlace (vence en 7 días):\n{}/invitation/{token}\n",
            ctx.member.name, ctx.account.name, state.config.base_url
        )
    };
    Ok(state.mailer.send(&u.email, &format!("Acceso a «{}» en Mantalia", ctx.account.name), &body).await)
}

struct Parsed {
    input: MemberInput,
    vehicles: Vec<Uuid>,
    invite: bool,
    errors: FormErrors,
}

fn parse(ctx: &Ctx, v: &FormValues, profiles: &[ProfileRow]) -> Parsed {
    let mut r = Reader::new(v);
    let name = r.required("name", "el nombre");
    let email = v.text("email").map(|e| e.to_lowercase());
    if let Some(e) = &email {
        if !valid_email(e) {
            r.errors.add("email", "Correo inválido.");
        }
    }
    let invite = v.checked("invite");
    if invite && email.is_none() {
        r.errors.add("email", "Para enviar el acceso hace falta el correo.");
    }
    let profile_id = r.uuid("profile").filter(|id| profiles.iter().any(|p| p.id == *id));
    if profile_id.is_none() {
        r.errors.add("profile", "Elige un perfil.");
    }
    let license_expires_on = r.date("license_expires_on");
    let vehicles: Vec<Uuid> = v
        .all("vehicles")
        .iter()
        .filter_map(|s| Uuid::parse_str(s).ok())
        .filter(|id| ctx.vehicles.iter().any(|x| x.id == *id))
        .collect();
    let input = MemberInput {
        user_id: None,
        profile_id: profile_id.unwrap_or_else(Uuid::nil),
        is_owner: false,
        name,
        email,
        phone: v.text("phone"),
        license_number: v.text("license_number"),
        license_category: v.text("license_category"),
        license_expires_on,
        active: v.checked("active"),
    };
    Parsed { input, vehicles, invite, errors: r.finish() }
}

async fn link_user(tx: &mut sqlx::PgConnection, account_id: Uuid, member_id: Option<Uuid>, email: &str, name: &str) -> AppResult<Result<Uuid, String>> {
    let user_id = match user::by_email(&mut *tx, email).await? {
        Some(u) => u.id,
        None => user::create(&mut *tx, email, name, None).await?,
    };
    let taken = sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS (SELECT 1 FROM members WHERE account_id = $1 AND user_id = $2 AND ($3::uuid IS NULL OR id <> $3))",
    )
    .bind(account_id)
    .bind(user_id)
    .bind(member_id)
    .fetch_one(&mut *tx)
    .await?;
    if taken {
        return Ok(Err("Ese correo ya pertenece a otro usuario de esta cuenta.".into()));
    }
    Ok(Ok(user_id))
}

pub async fn create(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Create)?;
    let v = FormValues::new(pairs);
    let mut tx = ctx.tx(&state.db).await?;
    let profiles = grantable_profiles(&mut tx, &ctx).await?;
    let Parsed { mut input, vehicles, invite, mut errors } = parse(&ctx, &v, &profiles);
    if errors.is_empty() && invite {
        let email = input.email.clone().unwrap_or_default();
        match link_user(&mut tx, ctx.account.id, None, &email, &input.name).await? {
            Ok(uid) => input.user_id = Some(uid),
            Err(msg) => errors.add("email", msg),
        }
    }
    if errors.any() {
        tx.rollback().await?;
        return form_page(&state, ctx, None, v, errors).await;
    }
    let id = member::insert(&mut tx, ctx.account.id, &input).await?;
    member::set_vehicles(&mut tx, ctx.account.id, id, &vehicles).await?;
    tx.commit().await?;
    let mut msg = format!("Agregamos a {}.", input.name);
    if let (true, Some(uid), Some(email)) = (invite, input.user_id, input.email.as_deref()) {
        msg = if send_access(&state, &ctx, uid, &input.name).await? {
            format!("Agregamos a {} y enviamos el acceso a {email}.", input.name)
        } else {
            format!("Agregamos a {}, pero no se pudo enviar el correo. Intenta de nuevo con «Enviar acceso».", input.name)
        };
    }
    Ok(done(jar, &msg, "/members").into_response())
}

pub async fn update(
    State(state): State<AppState>,
    ctx: Ctx,
    jar: CookieJar,
    Path(id): Path<Uuid>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Edit)?;
    let v = FormValues::new(pairs);
    let mut tx = ctx.tx(&state.db).await?;
    let existing = member::get(&mut tx, ctx.account.id, id).await?;
    require_manageable(&mut tx, &ctx, &existing).await?;
    let profiles = grantable_profiles(&mut tx, &ctx).await?;
    let Parsed { mut input, mut vehicles, invite, mut errors } = parse(&ctx, &v, &profiles);
    // Las asignaciones a vehículos que este usuario no ve se conservan.
    for vid in member::vehicle_ids(&mut tx, id).await? {
        if !ctx.vehicles.iter().any(|x| x.id == vid) {
            vehicles.push(vid);
        }
    }
    // Si cambia el correo de una invitación pendiente, esa invitación ya no vale:
    // el usuario anterior pertenece al correo anterior.
    input.user_id = existing.user_id.filter(|_| existing.has_login || input.email == existing.email);
    if existing.is_owner {
        // El dueño siempre es administrador y está activo.
        input.profile_id = existing.profile_id;
        input.active = true;
    }
    if id == ctx.member.id && !input.active {
        errors.add("active", "No puedes desactivarte a ti mismo.");
    }
    let send = invite && !existing.has_login;
    if errors.is_empty() && send && input.user_id.is_none() {
        let email = input.email.clone().unwrap_or_default();
        match link_user(&mut tx, ctx.account.id, Some(id), &email, &input.name).await? {
            Ok(uid) => input.user_id = Some(uid),
            Err(msg) => errors.add("email", msg),
        }
    }
    if errors.any() {
        tx.rollback().await?;
        return form_page(&state, ctx, Some(&existing), v, errors).await;
    }
    member::update(&mut tx, ctx.account.id, id, &input).await?;
    member::set_vehicles(&mut tx, ctx.account.id, id, &vehicles).await?;
    tx.commit().await?;
    let mut msg = "Usuario actualizado.".to_string();
    if send {
        if let (Some(uid), Some(email)) = (input.user_id, input.email.as_deref()) {
            msg = if send_access(&state, &ctx, uid, &input.name).await? {
                format!("Usuario actualizado. Enviamos el acceso a {email}.")
            } else {
                "Usuario actualizado, pero no se pudo enviar el correo.".into()
            };
        }
    }
    Ok(done(jar, &msg, "/members").into_response())
}

pub async fn invite(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Edit)?;
    let mut tx = ctx.tx(&state.db).await?;
    let m = member::get(&mut tx, ctx.account.id, id).await?;
    require_manageable(&mut tx, &ctx, &m).await?;
    if m.has_login {
        return Err(AppError::BadRequest("este usuario ya tiene acceso".into()));
    }
    let email = m.email.clone().ok_or_else(|| AppError::BadRequest("este usuario no tiene correo".into()))?;
    let uid = match link_user(&mut tx, ctx.account.id, Some(id), &email, &m.name).await? {
        Ok(uid) => uid,
        Err(msg) => return Err(AppError::BadRequest(msg.trim_end_matches('.').to_lowercase())),
    };
    sqlx::query("UPDATE members SET user_id = $2 WHERE id = $1").bind(id).bind(uid).execute(&mut *tx).await?;
    tx.commit().await?;
    let msg = if send_access(&state, &ctx, uid, &m.name).await? {
        format!("Enviamos el acceso a {email}.")
    } else {
        "No se pudo enviar el correo. Intenta de nuevo en unos minutos.".into()
    };
    Ok(done(jar, &msg, "/members").into_response())
}

pub async fn delete(State(state): State<AppState>, ctx: Ctx, jar: CookieJar, Path(id): Path<Uuid>) -> AppResult<Response> {
    ctx.require(Module::Members, Action::Delete)?;
    if id == ctx.member.id {
        return Err(AppError::BadRequest("no puedes borrarte a ti mismo".into()));
    }
    let mut tx = ctx.tx(&state.db).await?;
    let m = member::get(&mut tx, ctx.account.id, id).await?;
    if m.is_owner {
        return Err(AppError::BadRequest("el dueño de la cuenta no se puede borrar".into()));
    }
    require_manageable(&mut tx, &ctx, &m).await?;
    member::delete(&mut tx, ctx.account.id, id).await.map_err(|e| crate::error::in_use_error(e, "el usuario"))?;
    tx.commit().await?;
    Ok(done(jar, &format!("Borramos a {}. Sus registros se conservan.", m.name), "/members").into_response())
}
