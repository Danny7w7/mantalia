pub mod accounts;
pub mod api;
pub mod checklists;
pub mod entries;
pub mod history;
pub mod lists;
pub mod me;
pub mod members;
pub mod moved;
pub mod profiles;
pub mod public;
pub mod reports;
pub mod settings;

use askama::Template;
use axum::response::{Html, Redirect};
use axum_extra::extract::CookieJar;

use crate::auth;
use crate::error::AppResult;

/// Página principal: a donde se llega al entrar.
pub const PANEL: &str = "/panel/";

pub fn render<T: Template>(t: &T) -> AppResult<Html<String>> {
    Ok(Html(t.render()?))
}

/// Redirige y deja un mensaje para la siguiente página.
pub fn done(jar: CookieJar, message: &str, to: &str) -> (CookieJar, Redirect) {
    (auth::flash(jar, message), Redirect::to(to))
}
