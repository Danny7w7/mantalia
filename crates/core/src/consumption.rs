//! Consumo de combustible por ciclos de depósito lleno.
//!
//! El consumo se mide entre dos repostajes con el depósito lleno: al llenar se
//! cierra el ciclo anterior y empieza uno nuevo. Los repostajes parciales del
//! medio suman su cantidad al ciclo. Si un repostaje está marcado como
//! "olvidé registrar el anterior", el ciclo que estaba abierto se descarta.

use chrono::NaiveDateTime;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct RefuelPoint {
    pub entry_id: Uuid,
    pub at: NaiveDateTime,
    pub odometer: f64,
    /// Cantidad en la unidad base (litros, unidad de gas o kWh).
    pub quantity: f64,
    pub cost: f64,
    pub full_tank: bool,
    pub missed_previous: bool,
}

#[derive(Debug, Clone)]
pub struct Cycle {
    pub start_entry: Uuid,
    pub end_entry: Uuid,
    pub start_at: NaiveDateTime,
    pub end_at: NaiveDateTime,
    pub distance: f64,
    pub quantity: f64,
    pub cost: f64,
}

impl Cycle {
    pub fn distance_per_unit(&self) -> f64 {
        self.distance / self.quantity
    }
    pub fn days(&self) -> i64 {
        (self.end_at - self.start_at).num_days()
    }
}

/// Calcula los ciclos cerrados a partir de los repostajes de un mismo grupo de
/// combustible (por ejemplo, todos los líquidos de un vehículo).
pub fn cycles(points: &[RefuelPoint]) -> Vec<Cycle> {
    let mut sorted: Vec<&RefuelPoint> = points.iter().collect();
    sorted.sort_by(|a, b| a.odometer.total_cmp(&b.odometer).then(a.at.cmp(&b.at)));

    let mut out = Vec::new();
    let mut open: Option<&RefuelPoint> = None;
    let mut quantity = 0.0;
    let mut cost = 0.0;

    for p in sorted {
        if p.missed_previous {
            open = p.full_tank.then_some(p);
            quantity = 0.0;
            cost = 0.0;
            continue;
        }
        match open {
            Some(start) => {
                quantity += p.quantity;
                cost += p.cost;
                if p.full_tank {
                    let distance = p.odometer - start.odometer;
                    if distance > 0.0 && quantity > 0.0 {
                        out.push(Cycle {
                            start_entry: start.entry_id,
                            end_entry: p.entry_id,
                            start_at: start.at,
                            end_at: p.at,
                            distance,
                            quantity,
                            cost,
                        });
                    }
                    open = Some(p);
                    quantity = 0.0;
                    cost = 0.0;
                }
            }
            None => {
                if p.full_tank {
                    open = Some(p);
                    quantity = 0.0;
                    cost = 0.0;
                }
            }
        }
    }
    out
}

/// Promedio ponderado (distancia total / cantidad total) de varios ciclos.
pub fn weighted_average(cycles: &[&Cycle]) -> Option<(f64, f64)> {
    let distance: f64 = cycles.iter().map(|c| c.distance).sum();
    let quantity: f64 = cycles.iter().map(|c| c.quantity).sum();
    (distance > 0.0 && quantity > 0.0).then_some((distance, quantity))
}

/// Compara el último ciclo con el promedio de los 5 anteriores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trend {
    Better,
    Worse,
    InLine,
}

/// `ratio` es distancia/cantidad (más alto es mejor). Devuelve la tendencia y
/// la diferencia porcentual frente a los 5 ciclos anteriores.
pub fn trend_vs_previous(all: &[Cycle], index: usize) -> Option<(Trend, f64)> {
    if index == 0 {
        return None;
    }
    let from = index.saturating_sub(5);
    let prev: Vec<&Cycle> = all[from..index].iter().collect();
    let (d, q) = weighted_average(&prev)?;
    let avg = d / q;
    let current = all[index].distance_per_unit();
    let diff = (current - avg) / avg * 100.0;
    let trend = if diff.abs() < 3.0 {
        Trend::InLine
    } else if diff > 0.0 {
        Trend::Better
    } else {
        Trend::Worse
    };
    Some((trend, diff))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn at(day: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 1, day).unwrap().and_hms_opt(8, 0, 0).unwrap()
    }

    fn p(day: u32, odo: f64, qty: f64, full: bool, missed: bool) -> RefuelPoint {
        RefuelPoint {
            entry_id: Uuid::now_v7(),
            at: at(day),
            odometer: odo,
            quantity: qty,
            cost: qty * 10.0,
            full_tank: full,
            missed_previous: missed,
        }
    }

    #[test]
    fn full_to_full_cycle_includes_partials() {
        let pts = vec![
            p(1, 1000.0, 40.0, true, false),
            p(3, 1200.0, 10.0, false, false),
            p(5, 1500.0, 25.0, true, false),
        ];
        let c = cycles(&pts);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].distance, 500.0);
        assert_eq!(c[0].quantity, 35.0);
        assert_eq!(c[0].distance_per_unit(), 500.0 / 35.0);
    }

    #[test]
    fn missed_previous_breaks_cycle() {
        let pts = vec![
            p(1, 1000.0, 40.0, true, false),
            p(5, 1500.0, 30.0, true, true),
            p(9, 1900.0, 20.0, true, false),
        ];
        let c = cycles(&pts);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].distance, 400.0);
        assert_eq!(c[0].quantity, 20.0);
    }

    #[test]
    fn partial_before_first_full_is_ignored() {
        let pts = vec![p(1, 900.0, 5.0, false, false), p(2, 1000.0, 40.0, true, false)];
        assert!(cycles(&pts).is_empty());
    }
}
