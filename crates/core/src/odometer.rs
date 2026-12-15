//! Validación del odómetro: el valor solo puede aumentar con el tiempo.

use chrono::NaiveDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Reading {
    pub entry_id: Uuid,
    pub at: NaiveDateTime,
    pub odometer: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OdometerProblem {
    /// Debe ser al menos `min`, registrado en `min_at`.
    TooLow { min: f64, min_at: NaiveDateTime, max: Option<(f64, NaiveDateTime)> },
    /// Debe ser como máximo `max`, registrado en `max_at`.
    TooHigh { max: f64, max_at: NaiveDateTime, min: Option<(f64, NaiveDateTime)> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct OdometerError {
    pub problem: OdometerProblem,
    /// Ventana de fechas en que ese valor del odómetro sí sería coherente.
    pub date_window: Option<(Option<NaiveDateTime>, Option<NaiveDateTime>)>,
    /// Registro que choca con el nuevo valor.
    pub conflicting_entry: Uuid,
}

/// Comprueba que `odometer` en la fecha `at` esté entre la lectura anterior y
/// la siguiente. `readings` son los demás registros del vehículo (sin el que se
/// está editando). Se permite el mismo valor que un registro vecino.
pub fn validate(readings: &[Reading], at: NaiveDateTime, odometer: f64) -> Result<(), OdometerError> {
    // El máximo valor registrado antes y el mínimo registrado después.
    let max_before = readings.iter().filter(|r| r.at <= at).max_by(|a, b| a.odometer.total_cmp(&b.odometer));
    let min_after = readings.iter().filter(|r| r.at > at).min_by(|a, b| a.odometer.total_cmp(&b.odometer));

    if let Some(prev) = max_before {
        if odometer < prev.odometer {
            return Err(OdometerError {
                problem: OdometerProblem::TooLow {
                    min: prev.odometer,
                    min_at: prev.at,
                    max: min_after.map(|n| (n.odometer, n.at)),
                },
                date_window: date_window(readings, odometer),
                conflicting_entry: prev.entry_id,
            });
        }
    }
    if let Some(next) = min_after {
        if odometer > next.odometer {
            return Err(OdometerError {
                problem: OdometerProblem::TooHigh {
                    max: next.odometer,
                    max_at: next.at,
                    min: max_before.map(|p| (p.odometer, p.at)),
                },
                date_window: date_window(readings, odometer),
                conflicting_entry: next.entry_id,
            });
        }
    }
    Ok(())
}

/// Fechas entre las que el valor encajaría: después del último registro con
/// un odómetro menor o igual y antes del primero con uno mayor o igual.
fn date_window(readings: &[Reading], odometer: f64) -> Option<(Option<NaiveDateTime>, Option<NaiveDateTime>)> {
    let from = readings.iter().filter(|r| r.odometer <= odometer).map(|r| r.at).max();
    let to = readings.iter().filter(|r| r.odometer >= odometer).map(|r| r.at).min();
    match (from, to) {
        (Some(f), Some(t)) if f > t => None,
        (None, None) => None,
        w => Some(w),
    }
}

/// Último odómetro conocido (el mayor valor registrado hasta `at`, o en total).
pub fn last(readings: &[Reading]) -> Option<&Reading> {
    readings.iter().max_by(|a, b| a.odometer.total_cmp(&b.odometer).then(a.at.cmp(&b.at)))
}

/// Un salto mucho mayor que el último registro suele ser un dígito de más.
pub fn is_suspicious_jump(previous: f64, new_value: f64, hours: bool) -> bool {
    let limit = if hours { 1_000.0 } else { 10_000.0 };
    new_value - previous > limit && new_value > previous * 1.5
}

/// Un precio o total mucho mayor que el último del mismo combustible.
pub fn is_suspicious_price(previous: f64, new_value: f64) -> bool {
    previous > 0.0 && new_value > previous * 2.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(day: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 3, day).unwrap().and_hms_opt(10, 0, 0).unwrap()
    }
    fn r(day: u32, odo: f64) -> Reading {
        Reading { entry_id: Uuid::now_v7(), at: at(day), odometer: odo }
    }

    #[test]
    fn accepts_value_between_neighbors() {
        let rs = vec![r(1, 1000.0), r(10, 2000.0)];
        assert!(validate(&rs, at(5), 1500.0).is_ok());
        assert!(validate(&rs, at(5), 1000.0).is_ok());
        assert!(validate(&rs, at(5), 2000.0).is_ok());
    }

    #[test]
    fn rejects_value_lower_than_previous() {
        let rs = vec![r(1, 1000.0), r(10, 2000.0)];
        let e = validate(&rs, at(5), 900.0).unwrap_err();
        assert!(matches!(e.problem, OdometerProblem::TooLow { min, .. } if min == 1000.0));
        // 900 encajaría antes del día 1.
        assert_eq!(e.date_window, Some((None, Some(at(1)))));
    }

    #[test]
    fn rejects_value_higher_than_next() {
        let rs = vec![r(1, 1000.0), r(10, 2000.0)];
        let e = validate(&rs, at(5), 2500.0).unwrap_err();
        assert!(matches!(e.problem, OdometerProblem::TooHigh { max, .. } if max == 2000.0));
        assert_eq!(e.date_window, Some((Some(at(10)), None)));
    }

    #[test]
    fn suspicious_jump() {
        assert!(is_suspicious_jump(12_000.0, 120_000.0, false));
        assert!(!is_suspicious_jump(12_000.0, 12_400.0, false));
    }
}
