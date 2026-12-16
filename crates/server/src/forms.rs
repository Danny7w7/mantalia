//! Lectura y validación de formularios.

use std::collections::HashMap;
use std::str::FromStr;

use axum::body::Bytes;
use axum::extract::Multipart;
use chrono::{Datelike, NaiveDate};
use uuid::Uuid;

use crate::error::{AppError, AppResult};

/// Valores enviados por un formulario, en orden. Admite campos repetidos
/// (filas dinámicas) y se usa también para volver a pintar el formulario.
#[derive(Debug, Clone, Default)]
pub struct FormValues {
    pairs: Vec<(String, String)>,
}

impl FormValues {
    pub fn new(mut pairs: Vec<(String, String)>) -> Self {
        // PostgreSQL no admite el carácter nulo en textos.
        for (_, v) in pairs.iter_mut().filter(|(_, v)| v.contains('\0')) {
            v.retain(|c| c != '\0');
        }
        Self { pairs }
    }

    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.pairs.retain(|(k, _)| k != key);
        self.pairs.push((key.to_string(), value.into()));
    }

    pub fn get(&self, key: &str) -> &str {
        self.pairs.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str()).unwrap_or("")
    }

    pub fn all(&self, key: &str) -> Vec<&str> {
        self.pairs.iter().filter(|(k, _)| k == key).map(|(_, v)| v.as_str()).collect()
    }

    pub fn has(&self, key: &str) -> bool {
        !self.get(key).trim().is_empty()
    }

    pub fn is(&self, key: &str, value: &str) -> bool {
        self.get(key) == value
    }

    pub fn text(&self, key: &str) -> Option<String> {
        crate::models::opt(self.get(key))
    }
}

#[derive(Debug, Clone, Default)]
pub struct FormErrors {
    pub fields: HashMap<String, String>,
    pub general: Vec<String>,
}

impl FormErrors {
    pub fn add(&mut self, field: &str, msg: impl Into<String>) {
        self.fields.entry(field.to_string()).or_insert_with(|| msg.into());
    }
    pub fn general(&mut self, msg: impl Into<String>) {
        self.general.push(msg.into());
    }
    pub fn has(&self, field: &str) -> bool {
        self.fields.contains_key(field)
    }
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.general.is_empty()
    }
    pub fn any(&self) -> bool {
        !self.is_empty()
    }
}

/// Cada campo de texto de un formulario con archivos (las notas, por ejemplo).
const MAX_TEXT: usize = 20_000;
/// Fecha AAAA-MM-DD en un rango razonable: los extremos del calendario
/// desbordan los cálculos con zonas horarias y periodos.
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok().filter(|d| (1900..=2200).contains(&d.year()))
}

pub fn parse_uuid(s: &str) -> AppResult<Uuid> {
    Uuid::from_str(s.trim()).map_err(|_| AppError::NotFound)
}

pub fn valid_email(email: &str) -> bool {
    let e = email.trim();
    match e.split_once('@') {
        Some((user, domain)) => {
            !user.is_empty() && domain.contains('.') && !domain.starts_with('.') && !domain.ends_with('.') && !e.contains(' ')
        }
        None => false,
    }
}

pub struct Upload {
    pub file_name: String,
    pub content_type: String,
    pub bytes: Bytes,
}

/// Lee un formulario multipart: campos de texto y archivos.
pub async fn read_multipart(mut mp: Multipart) -> AppResult<(FormValues, Vec<Upload>)> {
    let mut pairs = Vec::new();
    let mut uploads = Vec::new();
    while let Some(field) = mp.next_field().await.map_err(|e| AppError::BadRequest(format!("formulario inválido: {e}")))? {
        let name = field.name().unwrap_or("").to_string();
        if let Some(file_name) = field.file_name().map(|s| s.to_string()) {
            let content_type = field.content_type().unwrap_or("application/octet-stream").to_string();
            let bytes = field.bytes().await.map_err(|e| AppError::BadRequest(format!("archivo inválido: {e}")))?;
            if !file_name.is_empty() && !bytes.is_empty() {
                uploads.push(Upload { file_name, content_type, bytes });
            }
        } else {
            let text = field.text().await.map_err(|e| AppError::BadRequest(format!("formulario inválido: {e}")))?;
            if text.chars().count() > MAX_TEXT {
                return Err(AppError::BadRequest(format!("un texto es demasiado largo (máximo {MAX_TEXT} caracteres)")));
            }
            pairs.push((name, text));
        }
    }
    Ok((FormValues::new(pairs), uploads))
}

/// Escapa texto para insertarlo en HTML.
pub fn escape_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

impl FormErrors {
    /// Mensaje de error de un campo, listo para la plantilla (con `|safe`).
    pub fn html(&self, field: &str) -> String {
        match self.fields.get(field) {
            Some(m) => format!("<p class=\"field-error\">{}</p>", escape_html(m)),
            None => String::new(),
        }
    }
    /// Clase CSS para marcar un campo con error.
    pub fn cls(&self, field: &str) -> &'static str {
        if self.has(field) { "invalid" } else { "" }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reader(pairs: &[(&str, &str)]) -> FormValues {
        FormValues::new(pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect())
    }

    #[test]
    fn fechas_fuera_de_rango() {
        assert!(parse_date("2026-12-15").is_some());
        assert!(parse_date("+262142-12-31").is_none());
        assert!(parse_date("0001-01-01").is_none());
        assert!(parse_date("2026-02-30").is_none());
    }

    #[test]
    fn quita_caracteres_nulos() {
        assert_eq!(reader(&[("name", "Ki\0a")]).get("name"), "Kia");
    }
}
