pub mod accounts;
pub mod api;
pub mod api_keys;
pub mod changes;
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
pub mod v1;

use askama::Template;
use axum::response::Html;

use crate::error::AppResult;

/// Página principal: a donde se llega al entrar.
pub const PANEL: &str = "/panel/";

pub fn render<T: Template>(t: &T) -> AppResult<Html<String>> {
    Ok(Html(t.render()?))
}
