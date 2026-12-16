pub mod account;
pub mod api_key;
pub mod attachment;
pub mod catalog;
pub mod entry;
pub mod fleet;
pub mod form;
pub mod member;
pub mod reminder;
pub mod user;
pub mod vehicle;

/// Convierte "" en None y recorta espacios.
pub fn opt(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}
