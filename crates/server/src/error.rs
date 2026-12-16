use askama::Template;
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Redirect, Response};

pub type AppResult<T> = Result<T, AppError>;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("no has iniciado sesión")]
    Unauthorized,
    #[error("se requiere una clave API activa")]
    UnauthorizedApi,
    #[error("primero crea una cuenta")]
    NoAccount,
    #[error("no tienes permiso para esta acción")]
    Forbidden,
    #[error("no encontramos lo que buscas")]
    NotFound,
    #[error("{0}")]
    Conflict(String),
    #[error("demasiados intentos. Espera un rato y vuelve a probar")]
    TooMany,
    #[error("{0}")]
    BadRequest(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

impl From<sqlx::Error> for AppError {
    fn from(e: sqlx::Error) -> Self {
        // Respaldo de la validación de los formularios: datos que PostgreSQL rechaza.
        let code = e.as_database_error().and_then(|d| d.code()).map(|c| c.to_string());
        match code.as_deref() {
            Some("22003") => return Self::BadRequest("hay un número demasiado grande".into()),
            Some("22021") => return Self::BadRequest("el texto tiene caracteres que no se admiten".into()),
            _ => {}
        }
        match e {
            sqlx::Error::RowNotFound => Self::NotFound,
            other => Self::Internal(other.into()),
        }
    }
}

impl From<askama::Error> for AppError {
    fn from(e: askama::Error) -> Self {
        Self::Internal(e.into())
    }
}

#[derive(Template)]
#[template(path = "error.html")]
struct ErrorPage<'a> {
    status: u16,
    title: &'a str,
    message: String,
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, title) = match &self {
            AppError::Unauthorized => return Redirect::to("/login").into_response(),
            AppError::UnauthorizedApi => (StatusCode::UNAUTHORIZED, "Clave API inválida"),
            AppError::NoAccount => return Redirect::to("/accounts/new").into_response(),
            AppError::Forbidden => (StatusCode::FORBIDDEN, "Sin permiso"),
            AppError::NotFound => (StatusCode::NOT_FOUND, "No encontrado"),
            AppError::Conflict(_) => (StatusCode::CONFLICT, "Conflicto"),
            AppError::BadRequest(_) => (StatusCode::BAD_REQUEST, "Revisa los datos"),
            AppError::TooMany => (StatusCode::TOO_MANY_REQUESTS, "Demasiados intentos"),
            AppError::Internal(e) => {
                tracing::error!(error = ?e, "error interno");
                (StatusCode::INTERNAL_SERVER_ERROR, "Algo salió mal")
            }
        };
        let message = match &self {
            AppError::Internal(_) => "Ocurrió un error inesperado. Inténtalo de nuevo.".to_string(),
            other => {
                let s = other.to_string();
                let mut c = s.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default() + "."
            }
        };
        let page = ErrorPage { status: status.as_u16(), title, message };
        match page.render() {
            Ok(html) => (status, Html(html)).into_response(),
            Err(_) => (status, title.to_string()).into_response(),
        }
    }
}

/// «ya hay otro» → «Ya hay otro.», para mostrarlo junto a un campo.
pub fn sentence(s: &str) -> String {
    let mut c = s.chars();
    let first: String = c.next().map(|x| x.to_uppercase().collect()).unwrap_or_default();
    format!("{first}{}.", c.as_str().trim_end_matches('.'))
}

/// Traduce un error de llave foránea al borrar algo que está en uso.
pub fn in_use_error(e: sqlx::Error, what: &str) -> AppError {
    if let sqlx::Error::Database(db) = &e {
        if db.code().as_deref() == Some("23503") {
            return AppError::BadRequest(format!(
                "no se puede borrar {what} porque está en uso. Puedes desactivarlo en su lugar"
            ));
        }
        if db.code().as_deref() == Some("23505") {
            return AppError::BadRequest("ya hay otro con ese nombre".into());
        }
    }
    e.into()
}
