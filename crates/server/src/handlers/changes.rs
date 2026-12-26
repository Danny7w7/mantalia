//! Qué cambió en cada edición del historial: el valor anterior y el nuevo.
//!
//! Solo se muestran las columnas de `fields`. Una que no esté ahí no sale, así que un
//! dato nuevo o secreto (como el hash de una clave API) nunca aparece por accidente.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::Value;
use sqlx::PgConnection;
use uuid::Uuid;

use crate::fmt::Fmt;
use crate::forms::parse_date;
use crate::models::vehicle::{OWNERSHIP, VEHICLE_TYPES};

const MAX_TEXT: usize = 120;
const MAX_ITEMS: usize = 3;
const EMPTY: &str = "vacío";

#[derive(Debug, PartialEq, Serialize)]
pub struct FieldChange {
    field: &'static str,
    /// Sin valores: el dato es muy largo para mostrarlo, solo se sabe que cambió.
    before: Option<String>,
    after: Option<String>,
}

type Labels = &'static [(&'static str, &'static str)];

#[derive(Clone, Copy)]
enum Kind {
    Text,
    Money,
    Number,
    Date,
    Moment,
    Bool,
    Choice(Labels),
    /// El id de otro dato de la cuenta: se muestra su nombre.
    Link,
    Rates,
    Exceptions,
    Charges,
    /// Un dato largo: solo se dice que cambió.
    Long,
}
use Kind::*;

const FUELS: Labels = &[("liquid", "Líquido"), ("lpg", "GLP"), ("cng", "GNV"), ("electric", "Eléctrico")];
const DISTANCES: Labels = &[("km", "Kilómetros"), ("mi", "Millas"), ("h", "Horas")];
const CONTRACTS: Labels = &[("daily_rental", "Alquiler diario"), ("rent_to_own", "Liberación"), ("lease", "Arrendamiento")];
const FREQUENCIES: Labels = &[("daily", "Diaria"), ("weekly", "Semanal"), ("biweekly", "Quincenal"), ("monthly", "Mensual")];
const DOCUMENTS: Labels = &[
    ("soat", "SOAT"),
    ("technical_inspection", "Tecnomecánica"),
    ("insurance", "Póliza todo riesgo"),
    ("operation_card", "Tarjeta de operación"),
];
const PERIODS: Labels = &[("day", "Días"), ("week", "Semanas"), ("month", "Meses"), ("year", "Años")];
const VEHICLE_SCOPES: Labels = &[("all", "Todos"), ("assigned", "Solo los asignados")];
const DATA_SCOPES: Labels = &[("all", "Todos"), ("own", "Solo los propios")];
const WEEKDAYS: [&str; 7] = ["domingo", "lunes", "martes", "miércoles", "jueves", "viernes", "sábado"];

fn fields(table: &str) -> &'static [(&'static str, &'static str, Kind)] {
    match table {
        "vehicles" => &[
            ("plate", "Placa", Text),
            ("name", "Nombre", Text),
            ("vehicle_type", "Tipo", Choice(&VEHICLE_TYPES)),
            ("brand", "Marca", Text),
            ("model", "Modelo", Text),
            ("year", "Año", Text),
            ("color", "Color", Text),
            ("active", "Activo", Bool),
            ("ownership", "Propiedad", Choice(&OWNERSHIP)),
            ("owner_name", "Propietario", Text),
            ("purchase_price", "Precio de compra", Money),
            ("sale_price", "Precio de venta", Money),
            ("chassis", "Chasis", Text),
            ("vin", "VIN", Text),
            ("distance_unit", "Unidad de distancia", Choice(DISTANCES)),
            ("fuel_kind", "Combustible", Choice(FUELS)),
            ("tank_capacity", "Capacidad del tanque", Number),
            ("second_fuel_kind", "Segundo combustible", Choice(FUELS)),
            ("second_tank_capacity", "Capacidad del segundo tanque", Number),
            ("speed_limit", "Límite de velocidad", Number),
            ("custom_fields", "Campos personalizados", Long),
            ("notes", "Notas", Text),
        ],
        "entries" => &[
            ("vehicle_id", "Vehículo", Link),
            ("occurred_at", "Fecha", Moment),
            ("odometer", "Odómetro", Number),
            ("title", "Concepto", Text),
            ("amount", "Valor", Money),
            ("discount", "Descuento", Money),
            ("member_id", "Conductor", Link),
            ("place_id", "Lugar", Link),
            ("reason_id", "Motivo", Link),
            ("payment_method_id", "Método de pago", Link),
            ("income_type_id", "Tipo de ingreso", Link),
            ("contract_id", "Contrato", Long),
            ("is_deposit", "Es depósito", Bool),
            ("reference", "Referencia", Text),
            ("missed_previous", "Faltó un repostaje anterior", Bool),
            ("installments_count", "Número de cuotas", Number),
            ("installment_first", "Primera cuota", Date),
            ("installment_period", "Frecuencia de las cuotas", Choice(FREQUENCIES)),
            ("ended_at", "Llegada", Moment),
            ("end_odometer", "Odómetro final", Number),
            ("origin_id", "Origen", Link),
            ("destination_id", "Destino", Link),
            ("rate_per_distance", "Tarifa por distancia", Money),
            ("is_freight", "Es flete", Bool),
            ("cargo_type", "Tipo de carga", Text),
            ("contractor", "Contratante", Text),
            ("cargo_quantity", "Cantidad de carga", Number),
            ("cargo_unit", "Unidad de carga", Text),
            ("cargo_weight_kg", "Peso de la carga (kg)", Number),
            ("cargo_volume_m3", "Volumen de la carga (m³)", Number),
            ("form_id", "Formulario", Link),
            ("answers", "Respuestas", Long),
            ("notes", "Notas", Text),
        ],
        "reminders" => &[
            ("vehicle_id", "Vehículo", Link),
            ("type_id", "Tipo", Link),
            ("due_odometer", "Vence en el odómetro", Number),
            ("due_date", "Vence el", Date),
            ("repeat", "Se repite", Bool),
            ("repeat_distance", "Cada (distancia)", Number),
            ("repeat_every", "Cada (tiempo)", Number),
            ("repeat_unit", "Unidad de tiempo", Choice(PERIODS)),
            ("baseline_odometer", "Odómetro de partida", Number),
            ("baseline_date", "Fecha de partida", Date),
            ("completed_at", "Completado", Moment),
            ("notes", "Notas", Text),
        ],
        "contracts" => &[
            ("vehicle_id", "Vehículo", Link),
            ("driver_id", "Conductor", Link),
            ("kind", "Modalidad", Choice(CONTRACTS)),
            ("frequency", "Frecuencia", Choice(FREQUENCIES)),
            ("starts_on", "Inicio", Date),
            ("ends_on", "Terminación", Date),
            ("closed_on", "Cierre", Date),
            ("total_installments", "Total de cuotas", Number),
            ("rates", "Tarifa", Rates),
            ("exceptions", "Fechas con otro valor", Exceptions),
            ("charges", "Cobros adicionales", Charges),
            ("deposit_target", "Depósito acordado", Money),
        ],
        "vehicle_documents" => &[
            ("vehicle_id", "Vehículo", Link),
            ("type", "Tipo", Choice(DOCUMENTS)),
            ("number", "Número", Text),
            ("issuer", "Entidad", Text),
            ("issued_on", "Expedición", Date),
            ("expires_on", "Vencimiento", Date),
        ],
        "members" => &[
            ("name", "Nombre", Text),
            ("profile_id", "Perfil", Link),
            ("active", "Activo", Bool),
            ("accepted", "Acceso aceptado", Bool),
            ("email", "Correo", Text),
            ("phone", "Teléfono", Text),
            ("document_id", "Documento", Text),
            ("license_number", "Licencia", Text),
            ("license_category", "Categoría de la licencia", Text),
            ("license_expires_on", "Vencimiento de la licencia", Date),
        ],
        "profiles" => &[
            ("name", "Nombre", Text),
            ("vehicle_scope", "Vehículos que ve", Choice(VEHICLE_SCOPES)),
            ("data_scope", "Registros que ve", Choice(DATA_SCOPES)),
            ("permissions", "Permisos", Long),
        ],
        "catalog_items" => &[
            ("name", "Nombre", Text),
            ("address", "Dirección", Text),
            ("fuel_kind", "Combustible", Choice(FUELS)),
            ("separate_average", "Promedio aparte", Bool),
            ("active", "Activo", Bool),
        ],
        "checklist_forms" => &[
            ("title", "Título", Text),
            ("description", "Descripción", Text),
            ("questions", "Preguntas", Long),
            ("active", "Activo", Bool),
        ],
        "api_keys" => &[("name", "Nombre", Text), ("active", "Activa", Bool), ("expires_at", "Vence", Moment)],
        _ => &[],
    }
}

pub type Names = HashMap<Uuid, String>;

/// Los nombres de lo que puede citar un cambio.
pub async fn names(c: &mut PgConnection, account_id: Uuid) -> sqlx::Result<Names> {
    let rows: Vec<(Uuid, String)> = sqlx::query_as(
        "SELECT id, name FROM catalog_items WHERE account_id = $1
         UNION ALL SELECT id, name FROM members WHERE account_id = $1
         UNION ALL SELECT id, name FROM profiles WHERE account_id = $1
         UNION ALL SELECT id, title FROM checklist_forms WHERE account_id = $1
         UNION ALL SELECT id, COALESCE(NULLIF(plate, ''), NULLIF(name, ''), brand || ' ' || model)
                   FROM vehicles WHERE account_id = $1",
    )
    .bind(account_id)
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().collect())
}

pub fn between(fmt: &Fmt, names: &Names, table: &str, old: &Value, new: &Value) -> Vec<FieldChange> {
    fields(table)
        .iter()
        .filter_map(|&(column, field, kind)| {
            let (a, b) = (old.get(column).unwrap_or(&Value::Null), new.get(column).unwrap_or(&Value::Null));
            if a == b {
                return None;
            }
            let (before, after) = match kind {
                Long => return Some(FieldChange { field, before: None, after: None }),
                Rates | Exceptions | Charges => lists(fmt, kind, a, b),
                _ => (value(fmt, names, kind, a), value(fmt, names, kind, b)),
            };
            // 100 y 100.0, o vacío y nulo, son lo mismo para quien lo lee.
            (before != after).then_some(FieldChange { field, before: Some(before), after: Some(after) })
        })
        .collect()
}

fn decimal(v: &Value) -> Option<Decimal> {
    let s = v.as_number()?.to_string();
    s.parse().or_else(|_| Decimal::from_scientific(&s)).ok()
}

fn day(fmt: &Fmt, v: &Value) -> Option<String> {
    parse_date(v.as_str()?).map(|d| fmt.date(&d))
}

fn value(fmt: &Fmt, names: &Names, kind: Kind, v: &Value) -> String {
    let text = match kind {
        _ if v.is_null() => None,
        Money => decimal(v).map(|d| fmt.money(&d)),
        Number => decimal(v).map(|d| fmt.qty(&d)),
        Date => day(fmt, v),
        Moment => v.as_str().and_then(|s| DateTime::parse_from_rfc3339(s).ok()).map(|d| fmt.datetime(&d.with_timezone(&Utc))),
        Bool => v.as_bool().map(|b| if b { "Sí" } else { "No" }.to_string()),
        Choice(labels) => v.as_str().and_then(|s| labels.iter().find(|(key, _)| *key == s)).map(|(_, label)| label.to_string()),
        Link => Some(v.as_str().and_then(|s| s.parse().ok()).and_then(|id: Uuid| names.get(&id).cloned()).unwrap_or_else(|| "(borrado)".into())),
        _ => None,
    };
    let text = text.unwrap_or_else(|| match v {
        Value::Null => String::new(),
        Value::String(s) => s.trim().to_string(),
        other => other.to_string(),
    });
    match text.chars().count() {
        0 => EMPTY.into(),
        n if n > MAX_TEXT => text.chars().take(MAX_TEXT).chain(['…']).collect(),
        _ => text,
    }
}

/// De una lista solo importa lo que salió y lo que entró.
fn lists(fmt: &Fmt, kind: Kind, old: &Value, new: &Value) -> (String, String) {
    let none = Vec::new();
    let (a, b) = (old.as_array().unwrap_or(&none), new.as_array().unwrap_or(&none));
    let only = |these: &[Value], others: &[Value]| {
        let items: Vec<String> = these.iter().filter(|i| !others.contains(i)).map(|i| item(fmt, kind, i)).collect();
        match items.len() {
            0 => "—".to_string(),
            n if n > MAX_ITEMS => format!("{} y {} más", items[..MAX_ITEMS].join("; "), n - MAX_ITEMS),
            _ => items.join("; "),
        }
    };
    (only(a, b), only(b, a))
}

fn item(fmt: &Fmt, kind: Kind, v: &Value) -> String {
    let date = |key: &str| v.get(key).and_then(|d| day(fmt, d)).unwrap_or_default();
    let money = |v: Option<&Value>| v.and_then(decimal).map(|d| fmt.money(&d)).unwrap_or_default();
    let reason = v.get("reason").and_then(Value::as_str).filter(|r| !r.is_empty()).map(|r| format!(" ({r})")).unwrap_or_default();
    let amount = money(v.get("amount"));
    match kind {
        Rates => {
            let days: Vec<String> = v
                .get("byWeekday")
                .and_then(Value::as_object)
                .into_iter()
                .flatten()
                .filter_map(|(d, m)| Some(format!("{} {}", WEEKDAYS.get(d.parse::<usize>().ok()?)?, money(Some(m)))))
                .collect();
            let days = if days.is_empty() { String::new() } else { format!(" ({})", days.join(", ")) };
            format!("{amount}{days} desde el {}", date("from"))
        }
        Exceptions if date("from") == date("to") => format!("{amount} el {}{reason}", date("from")),
        Exceptions => format!("{amount} del {} al {}{reason}", date("from"), date("to")),
        _ => format!("{amount} el {}{reason}", date("date")),
    }
}

#[cfg(test)]
mod tests {
    use mantalia_core::format::{CurrencyDisplay, DateFormat, MoneyFormat, NumberFormat};
    use mantalia_core::units::{ConsumptionUnit, QuantityUnit};
    use serde_json::json;

    use super::*;

    fn fmt() -> Fmt {
        let number = NumberFormat::parse("dot_comma");
        Fmt {
            money: MoneyFormat { currency: "COP".into(), number, display: CurrencyDisplay::parse("symbol_before"), show_decimals: false },
            number,
            date_format: DateFormat::parse("dd/mm/yyyy"),
            tz: chrono_tz::America::Bogota,
            volume_unit: QuantityUnit::L,
            gas_unit: QuantityUnit::Kg,
            consumption_unit: ConsumptionUnit::KmL,
            three_decimals: false,
        }
    }

    fn diff(table: &str, old: Value, new: Value) -> Vec<(&'static str, String, String)> {
        between(&fmt(), &Names::new(), table, &old, &new)
            .into_iter()
            .map(|c| (c.field, c.before.unwrap_or_default(), c.after.unwrap_or_default()))
            .collect()
    }

    #[test]
    fn shows_only_what_changed() {
        let old = json!({"odometer": 15200, "amount": 100, "notes": null, "updated_at": "a"});
        let new = json!({"odometer": 15800.0, "amount": 100.0, "notes": "", "updated_at": "b"});
        assert_eq!(diff("entries", old, new), [("Odómetro", "15.200".into(), "15.800".into())]);
    }

    #[test]
    fn links_show_names_and_deleted_ones_say_so() {
        let id = Uuid::from_u128(7);
        let names = Names::from([(id, "Gestor".to_string())]);
        let changes = between(&fmt(), &names, "members", &json!({"profile_id": Uuid::nil()}), &json!({"profile_id": id}));
        assert_eq!(changes, [FieldChange { field: "Perfil", before: Some("(borrado)".into()), after: Some("Gestor".into()) }]);
    }

    #[test]
    fn secrets_and_unknown_columns_never_show() {
        let changes = diff("api_keys", json!({"token_hash": "x", "prefix": "a", "active": true}), json!({"token_hash": "y", "prefix": "b", "active": false}));
        assert_eq!(changes, [("Activa", "Sí".into(), "No".into())]);
        assert!(diff("otra", json!({"a": 1}), json!({"a": 2})).is_empty());
    }

    #[test]
    fn lists_show_what_left_and_what_came() {
        let charge = |id: &str, amount: i32| json!({"id": id, "date": "2026-12-01", "amount": amount, "reason": "Patios"});
        let changes = diff("contracts", json!({"charges": [charge("a", 100)]}), json!({"charges": [charge("a", 100), charge("b", 127000)]}));
        assert_eq!(changes.len(), 1);
        assert_eq!((changes[0].0, changes[0].1.as_str()), ("Cobros adicionales", "—"));
        assert!(changes[0].2.contains("127.000") && changes[0].2.ends_with("(Patios)"), "{}", changes[0].2);
    }

    #[test]
    fn long_data_only_says_it_changed() {
        let changes = between(&fmt(), &Names::new(), "profiles", &json!({"permissions": 1}), &json!({"permissions": 2}));
        assert_eq!(changes, [FieldChange { field: "Permisos", before: None, after: None }]);
    }
}
