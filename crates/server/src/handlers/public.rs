//! Páginas públicas: inicio, registro, inicio de sesión, contraseña e invitaciones.

use askama::Template;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::Form;
use axum_extra::extract::CookieJar;
use chrono::{Duration, Utc};
use uuid::Uuid;

use super::{render, PANEL};
use crate::auth::{self, UserSession};
use crate::db;
use crate::error::{AppError, AppResult};
use crate::forms::{valid_email, FormErrors, FormValues};
use crate::limits::Client;
use crate::models::{member, user};
use crate::AppState;

type Pairs = Form<Vec<(String, String)>>;

#[derive(Template)]
#[template(path = "public/home.html")]
struct HomePage;

pub async fn home(session: Option<UserSession>) -> AppResult<Response> {
    if session.is_some() {
        return Ok(Redirect::to(PANEL).into_response());
    }
    Ok(render(&HomePage)?.into_response())
}

#[derive(Template)]
#[template(path = "public/login.html")]
struct LoginPage {
    v: FormValues,
    errors: FormErrors,
    notice: Option<String>,
}

/// Página a la que se vuelve al entrar: solo rutas de este sitio.
fn next_page(v: &FormValues) -> &str {
    let next = v.get("next");
    let local = next.starts_with('/') && !next.starts_with("//") && !next.contains('\\');
    if local {
        next
    } else {
        PANEL
    }
}

pub async fn login_page(session: Option<UserSession>, Query(pairs): Query<Vec<(String, String)>>) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    if session.is_some() {
        return Ok(Redirect::to(next_page(&v)).into_response());
    }
    Ok(render(&LoginPage { v, errors: FormErrors::default(), notice: None })?.into_response())
}

pub async fn login(State(state): State<AppState>, client: Client, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    if state.limits.login(&client, v.get("email")).is_err() {
        let mut errors = FormErrors::default();
        errors.general("Demasiados intentos. Espera 15 minutos o crea una contraseña nueva con «Olvidé mi contraseña».");
        return Ok((StatusCode::TOO_MANY_REQUESTS, render(&LoginPage { v, errors, notice: None })?).into_response());
    }
    let mut tx = db::scoped(&state.db, None, None).await?;
    let found = user::by_email(&mut tx, v.get("email")).await?;
    tx.commit().await?;
    let ok = found
        .as_ref()
        .and_then(|u| u.password_hash.as_deref().map(|h| auth::verify_password(v.get("password"), h)))
        .unwrap_or(false);
    let Some(user) = found.filter(|_| ok) else {
        let mut errors = FormErrors::default();
        errors.general("El correo o la contraseña no coinciden.");
        return Ok(render(&LoginPage { v, errors, notice: None })?.into_response());
    };
    state.limits.login_ok(&client, v.get("email"));
    let token = auth::create_session(&state.db, user.id, None).await?;
    let jar = jar.add(auth::session_cookie(token, state.config.secure_cookies()));
    Ok((jar, Redirect::to(next_page(&v))).into_response())
}

#[derive(Template)]
#[template(path = "public/register.html")]
struct RegisterPage {
    v: FormValues,
    errors: FormErrors,
}

pub async fn register_page() -> AppResult<Response> {
    Ok(render(&RegisterPage { v: FormValues::default(), errors: FormErrors::default() })?.into_response())
}

pub async fn register(State(state): State<AppState>, client: Client, jar: CookieJar, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let mut errors = FormErrors::default();
    let name = v.get("name").trim().to_string();
    let email = v.get("email").trim().to_lowercase();
    let password = v.get("password");
    if name.is_empty() {
        errors.add("name", "Escribe tu nombre.");
    }
    if !valid_email(&email) {
        errors.add("email", "Escribe un correo válido.");
    }
    if password.chars().count() < 8 {
        errors.add("password", "Usa al menos 8 caracteres.");
    }
    if password != v.get("password2") {
        errors.add("password2", "Las contraseñas no coinciden.");
    }
    let mut tx = db::scoped(&state.db, None, None).await?;
    if errors.is_empty() {
        state.limits.register(&client)?;
        if let Some(existing) = user::by_email(&mut tx, &email).await? {
            if existing.password_hash.is_some() {
                errors.add("email", "Ya existe una cuenta con este correo. Inicia sesión.");
            }
        }
    }
    if errors.any() {
        return Ok(render(&RegisterPage { v, errors })?.into_response());
    }
    let hash = auth::hash_password(password)?;
    // Si el correo ya fue invitado a una cuenta, se completa ese usuario. La invitación sigue
    // pendiente: se acepta con el enlace que llega a ese correo.
    let user_id = match user::by_email(&mut tx, &email).await? {
        Some(u) => {
            user::set_password(&mut tx, u.id, &hash).await?;
            user::update_profile(&mut tx, u.id, &name, &email).await?;
            u.id
        }
        None => user::create(&mut tx, &email, &name, Some(&hash)).await?,
    };
    tx.commit().await?;
    let token = auth::create_session(&state.db, user_id, None).await?;
    let jar = jar.add(auth::session_cookie(token, state.config.secure_cookies()));
    Ok((jar, Redirect::to(PANEL)).into_response())
}

pub async fn logout(State(state): State<AppState>, jar: CookieJar) -> AppResult<Response> {
    if let Some(c) = jar.get(auth::SESSION_COOKIE) {
        sqlx::query("DELETE FROM sessions WHERE token_hash = $1")
            .bind(auth::hash_token(c.value()))
            .execute(&state.db)
            .await?;
    }
    let jar = jar.add(auth::removal_cookie());
    Ok((jar, Redirect::to("/login")).into_response())
}

#[derive(Template)]
#[template(path = "public/forgot.html")]
struct ForgotPage {
    v: FormValues,
    sent: bool,
}

pub async fn forgot_page() -> AppResult<Response> {
    Ok(render(&ForgotPage { v: FormValues::default(), sent: false })?.into_response())
}

pub async fn forgot(State(state): State<AppState>, client: Client, Form(pairs): Pairs) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    state.limits.forgot(&client, v.get("email"))?;
    let mut tx = db::scoped(&state.db, None, None).await?;
    if let Some(u) = user::by_email(&mut tx, v.get("email")).await? {
        let (token, hash) = auth::new_token();
        sqlx::query("INSERT INTO user_tokens (token_hash, user_id, purpose, expires_at) VALUES ($1, $2, 'reset_password', $3)")
            .bind(hash)
            .bind(u.id)
            .bind(Utc::now() + Duration::hours(2))
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        let link = format!("{}/reset-password/{token}", state.config.base_url);
        state
            .mailer
            .send(
                &u.email,
                "Restablece tu contraseña de Mantalia",
                &format!(
                    "Hola, {}.\n\nPara crear una contraseña nueva, abre este enlace (vence en 2 horas):\n\n{link}\n\nSi no lo pediste, ignora este correo.",
                    u.name
                ),
            )
            .await;
    }
    // Siempre la misma respuesta, para no revelar qué correos existen.
    Ok(render(&ForgotPage { v, sent: true })?.into_response())
}

async fn token_user(state: &AppState, token: &str, purpose: &str) -> AppResult<Option<user::UserRow>> {
    let mut tx = db::scoped(&state.db, None, None).await?;
    let user_id = sqlx::query_scalar::<_, Uuid>(
        "SELECT user_id FROM user_tokens WHERE token_hash = $1 AND purpose = $2 AND used_at IS NULL AND expires_at > now()",
    )
    .bind(auth::hash_token(token))
    .bind(purpose)
    .fetch_optional(&mut *tx)
    .await?;
    let user = match user_id {
        Some(id) => Some(user::by_id(&mut tx, id).await?),
        None => None,
    };
    tx.commit().await?;
    Ok(user)
}

#[derive(Template)]
#[template(path = "public/reset.html")]
struct ResetPage {
    valid: bool,
    invitation: bool,
    name: String,
    email: String,
    v: FormValues,
    errors: FormErrors,
}

pub async fn reset_page(State(state): State<AppState>, Path(token): Path<String>) -> AppResult<Response> {
    let user = token_user(&state, &token, "reset_password").await?;
    Ok(render(&ResetPage {
        valid: user.is_some(),
        invitation: false,
        name: user.as_ref().map(|u| u.name.clone()).unwrap_or_default(),
        email: user.map(|u| u.email).unwrap_or_default(),
        v: FormValues::default(),
        errors: FormErrors::default(),
    })?
    .into_response())
}

pub async fn invitation_page(State(state): State<AppState>, Path(token): Path<String>) -> AppResult<Response> {
    let user = token_user(&state, &token, "invitation").await?;
    Ok(render(&ResetPage {
        valid: user.is_some(),
        invitation: true,
        name: user.as_ref().map(|u| u.name.clone()).unwrap_or_default(),
        email: user.map(|u| u.email).unwrap_or_default(),
        v: FormValues::default(),
        errors: FormErrors::default(),
    })?
    .into_response())
}

async fn set_password_with_token(
    state: AppState,
    jar: CookieJar,
    token: String,
    pairs: Vec<(String, String)>,
    purpose: &str,
) -> AppResult<Response> {
    let v = FormValues::new(pairs);
    let user = token_user(&state, &token, purpose).await?.ok_or(AppError::NotFound)?;
    let mut errors = FormErrors::default();
    let name = if purpose == "invitation" { v.get("name").trim().to_string() } else { user.name.clone() };
    if name.is_empty() {
        errors.add("name", "Escribe tu nombre.");
    }
    if v.get("password").chars().count() < 8 {
        errors.add("password", "Usa al menos 8 caracteres.");
    }
    if v.get("password") != v.get("password2") {
        errors.add("password2", "Las contraseñas no coinciden.");
    }
    if errors.any() {
        return Ok(render(&ResetPage {
            valid: true,
            invitation: purpose == "invitation",
            name: user.name,
            email: user.email,
            v,
            errors,
        })?
        .into_response());
    }
    let hash = auth::hash_password(v.get("password"))?;
    let mut tx = db::scoped(&state.db, None, Some(user.id)).await?;
    // El enlace sirve una sola vez, aunque lleguen dos envíos a la vez.
    let claimed = sqlx::query("UPDATE user_tokens SET used_at = now() WHERE token_hash = $1 AND used_at IS NULL")
        .bind(auth::hash_token(&token))
        .execute(&mut *tx)
        .await?
        .rows_affected();
    if claimed == 0 {
        return Err(AppError::NotFound);
    }
    user::set_password(&mut tx, user.id, &hash).await?;
    user::update_profile(&mut tx, user.id, &name, &user.email).await?;
    // Con la contraseña nueva, los demás enlaces y las sesiones abiertas dejan de servir.
    sqlx::query("UPDATE user_tokens SET used_at = now() WHERE user_id = $1 AND used_at IS NULL")
        .bind(user.id)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM sessions WHERE user_id = $1").bind(user.id).execute(&mut *tx).await?;
    // El enlace llegó a su correo: ya se sabe que es suyo.
    user::verify_email(&mut tx, user.id).await?;
    member::settle_pending(&mut tx, user.id, true).await?;
    tx.commit().await?;
    let session = auth::create_session(&state.db, user.id, None).await?;
    let jar = jar.add(auth::session_cookie(session, state.config.secure_cookies()));
    Ok((jar, Redirect::to(PANEL)).into_response())
}

pub async fn reset(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(token): Path<String>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    set_password_with_token(state, jar, token, pairs, "reset_password").await
}

pub async fn accept_invitation(
    State(state): State<AppState>,
    jar: CookieJar,
    Path(token): Path<String>,
    Form(pairs): Pairs,
) -> AppResult<Response> {
    set_password_with_token(state, jar, token, pairs, "invitation").await
}
