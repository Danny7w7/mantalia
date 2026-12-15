//! Lectura y validación de formularios.

use std::collections::HashMap;
use std::str::FromStr;

use axum::body::Bytes;
use axum::extract::Multipart;
use chrono::{Datelike, NaiveDate, NaiveTime};
use rust_decimal::Decimal;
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

    pub fn push(&mut self, key: &str, value: impl Into<String>) {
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

    /// Casilla marcada.
    pub fn checked(&self, key: &str) -> bool {
        matches!(self.get(key), "on" | "true" | "1" | "yes")
    }

    pub fn is(&self, key: &str, value: &str) -> bool {
        self.get(key) == value
    }

    /// Para <select> y casillas con varios valores.
    pub fn contains(&self, key: &str, value: &str) -> bool {
        self.pairs.iter().any(|(k, v)| k == key && v == value)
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

/// Lectores con validación que anotan el error en el campo.
pub struct Reader<'a> {
    pub v: &'a FormValues,
    pub errors: FormErrors,
}

impl<'a> Reader<'a> {
    pub fn new(v: &'a FormValues) -> Self {
        Self { v, errors: FormErrors::default() }
    }

    pub fn required(&mut self, key: &str, label: &str) -> String {
        let s = self.v.get(key).trim().to_string();
        if s.is_empty() {
            self.errors.add(key, format!("Falta {label}."));
        } else if s.chars().count() > MAX_NAME {
            self.errors.add(key, format!("Usa máximo {MAX_NAME} caracteres."));
        }
        s
    }

    pub fn decimal(&mut self, key: &str) -> Option<Decimal> {
        let value = parse_decimal_field(self.v.get(key)).unwrap_or_else(|| {
            self.errors.add(key, "Escribe un número válido.");
            None
        });
        if value.is_some_and(|d| d.abs() > max_for(key)) {
            self.errors.add(key, "El número es demasiado grande.");
            return None;
        }
        value
    }

    pub fn non_negative(&mut self, key: &str) -> Option<Decimal> {
        let d = self.decimal(key);
        if let Some(x) = d {
            if x.is_sign_negative() {
                self.errors.add(key, "No puede ser negativo.");
            }
        }
        d
    }

    pub fn int(&mut self, key: &str) -> Option<i32> {
        let s = self.v.get(key).trim();
        if s.is_empty() {
            return None;
        }
        match s.parse::<i32>() {
            Ok(n) if n.unsigned_abs() > MAX_INT => {
                self.errors.add(key, "El número es demasiado grande.");
                None
            }
            Ok(n) if n < 0 => {
                self.errors.add(key, "No puede ser negativo.");
                None
            }
            Ok(n) => Some(n),
            Err(_) => {
                self.errors.add(key, "Escribe un número entero.");
                None
            }
        }
    }

    pub fn uuid(&mut self, key: &str) -> Option<Uuid> {
        let s = self.v.get(key).trim();
        if s.is_empty() {
            return None;
        }
        match Uuid::from_str(s) {
            Ok(u) => Some(u),
            Err(_) => {
                self.errors.add(key, "Opción inválida.");
                None
            }
        }
    }

    pub fn date(&mut self, key: &str) -> Option<NaiveDate> {
        let s = self.v.get(key).trim();
        if s.is_empty() {
            return None;
        }
        match parse_date(s) {
            Some(d) => Some(d),
            None => {
                self.errors.add(key, "Fecha inválida.");
                None
            }
        }
    }

    pub fn time(&mut self, key: &str) -> NaiveTime {
        let s = self.v.get(key).trim();
        NaiveTime::parse_from_str(s, "%H:%M")
            .or_else(|_| NaiveTime::parse_from_str(s, "%H:%M:%S"))
            .unwrap_or(NaiveTime::MIN)
    }

    pub fn finish(self) -> FormErrors {
        self.errors
    }
}

/// Nombres, marcas, títulos…
const MAX_NAME: usize = 200;
/// Cada campo de texto de un formulario con archivos (las notas, por ejemplo).
const MAX_TEXT: usize = 20_000;
const MAX_INT: u32 = 1_000_000;
/// Dinero: deja margen en las columnas `numeric(18, 4)` para sumas y productos.
const MAX_MONEY: Decimal = Decimal::from_parts(1_215_752_191, 23, 0, false, 0); // 99.999.999.999
const MAX_MEASURE: Decimal = Decimal::from_parts(99_999_999, 0, 0, false, 0);

/// Tope de un campo numérico según lo que guarda: medidas o dinero.
fn max_for(key: &str) -> Decimal {
    let measure = key.contains("odometer") || key.contains("distance") || key.contains("capacity") || key.starts_with("qty") || key.starts_with("cargo_");
    if measure { MAX_MEASURE } else { MAX_MONEY }
}

/// Fecha AAAA-MM-DD en un rango razonable: los extremos del calendario
/// desbordan los cálculos con zonas horarias y periodos.
pub fn parse_date(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d").ok().filter(|d| (1900..=2200).contains(&d.year()))
}

/// "" → Ok(None); número válido → Ok(Some); inválido → None.
/// Redondea a 4 decimales, los mismos que guarda la base de datos.
pub fn parse_decimal_field(s: &str) -> Option<Option<Decimal>> {
    let t = s.trim().replace(' ', "");
    if t.is_empty() {
        return Some(None);
    }
    // Los <input type="number"> siempre envían punto decimal; si alguien
    // escribe "3,5" en un campo de texto, también se acepta.
    let normalized = if t.contains(',') && !t.contains('.') { t.replace(',', ".") } else { t.replace(',', "") };
    Decimal::from_str(&normalized).ok().filter(|d| d.abs() <= MAX_MONEY).map(|d| Some(d.round_dp(4)))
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
    fn topes_numericos() {
        assert_eq!(MAX_MONEY.to_string(), "99999999999");
        let v = reader(&[("amount", "100000000000"), ("odometer", "99999999999"), ("total", "99999999999"), ("price", "0.00000000001"), ("n", "-3")]);
        let mut r = Reader::new(&v);
        assert_eq!(r.non_negative("amount"), None);
        assert_eq!(r.non_negative("odometer"), None);
        assert_eq!(r.non_negative("total"), Some(MAX_MONEY));
        assert_eq!(r.non_negative("price"), Some(Decimal::ZERO));
        assert_eq!(r.int("n"), None);
        assert!(r.errors.has("amount") && r.errors.has("odometer") && r.errors.has("n") && !r.errors.has("total"));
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
