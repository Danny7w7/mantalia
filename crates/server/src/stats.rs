//! Cálculos sobre los registros: consumo, distancia y resúmenes.

use std::collections::{BTreeMap, HashMap};

use chrono::{Datelike, NaiveDate};
use mantalia_core::consumption::{self, Cycle, RefuelPoint, Trend};
use mantalia_core::units::{Consumption, DistanceUnit, FuelKind};
use rust_decimal::prelude::*;
use uuid::Uuid;

use crate::fmt::Fmt;
use crate::models::entry::{Entry, Flow};

/// Lectura del odómetro con su fecha local.
#[derive(Debug, Clone, Copy)]
pub struct Point {
    pub date: NaiveDate,
    pub odometer: f64,
}

/// Lecturas por vehículo a partir de filas (vehículo, momento, odómetro).
pub fn points_from_rows(rows: &[(Uuid, chrono::DateTime<chrono::Utc>, Decimal)], fmt: &Fmt) -> HashMap<Uuid, Vec<Point>> {
    let mut out: HashMap<Uuid, Vec<Point>> = HashMap::new();
    for (vid, at, odo) in rows {
        if let Some(o) = odo.to_f64() {
            out.entry(*vid).or_default().push(Point { date: fmt.local_date(at), odometer: o });
        }
    }
    for v in out.values_mut() {
        v.sort_by(|a, b| a.date.cmp(&b.date).then(a.odometer.total_cmp(&b.odometer)));
    }
    out
}

/// Distancia recorrida por un vehículo entre dos fechas (incluidas): la
/// lectura más alta del periodo menos la última anterior al periodo (o la
/// primera del periodo si no hay anteriores).
pub fn distance_in(points: &[Point], from: Option<NaiveDate>, to: Option<NaiveDate>) -> f64 {
    let inside: Vec<&Point> = points
        .iter()
        .filter(|p| from.map(|f| p.date >= f).unwrap_or(true) && to.map(|t| p.date <= t).unwrap_or(true))
        .collect();
    let Some(max_in) = inside.iter().map(|p| p.odometer).max_by(f64::total_cmp) else {
        return 0.0;
    };
    let before = from.and_then(|f| points.iter().filter(|p| p.date < f).map(|p| p.odometer).max_by(f64::total_cmp));
    let base = before.unwrap_or_else(|| inside.iter().map(|p| p.odometer).min_by(f64::total_cmp).unwrap_or(max_in));
    (max_in - base).max(0.0)
}

/// Lo que recorrieron juntos los vehículos que se miden en `unit`.
pub fn distance_of_unit(
    points: &HashMap<Uuid, Vec<Point>>,
    unit: DistanceUnit,
    unit_of: impl Fn(Uuid) -> DistanceUnit,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> f64 {
    points.iter().filter(|(id, _)| unit_of(**id) == unit).map(|(_, p)| distance_in(p, from, to)).sum()
}

#[derive(Debug, Clone, Default)]
pub struct Money {
    pub cost: Decimal,
    pub income: Decimal,
    pub refuel: Decimal,
    pub expense: Decimal,
    pub service: Decimal,
    /// Compra de vehículos, si se separó de los gastos con `separate_purchases`.
    pub purchase: Decimal,
    pub freight: Decimal,
}

impl Money {
    pub fn balance(&self) -> Decimal {
        self.income - self.cost
    }
    pub fn add(&mut self, f: &Flow) {
        match (f.direction.as_str(), f.kind.as_str()) {
            ("income", "route") => {
                self.income += f.amount;
                self.freight += f.amount;
            }
            ("income", _) => self.income += f.amount,
            (_, "refuel") => {
                self.cost += f.amount;
                self.refuel += f.amount;
            }
            (_, "service") => {
                self.cost += f.amount;
                self.service += f.amount;
            }
            (_, PURCHASE) => {
                self.cost += f.amount;
                self.purchase += f.amount;
            }
            _ => {
                self.cost += f.amount;
                self.expense += f.amount;
            }
        }
    }
}

/// `kind` de lo que `separate_purchases` aparta de un gasto.
const PURCHASE: &str = "purchase";

/// Aparta de los gastos la compra de vehículos y devuelve cuánto suma. Con `count` queda
/// como un costo propio; sin él, sale de los flujos.
pub fn separate_purchases(flows: &mut Vec<Flow>, count: bool) -> Decimal {
    let bought: Vec<Flow> = flows
        .iter()
        .filter(|f| !f.purchase.is_zero())
        .map(|f| Flow { kind: PURCHASE.into(), amount: f.purchase, purchase: Decimal::ZERO, ..f.clone() })
        .collect();
    for f in flows.iter_mut() {
        f.amount -= std::mem::take(&mut f.purchase);
    }
    let total = bought.iter().map(|f| f.amount).sum();
    if count {
        flows.extend(bought);
    }
    total
}

pub fn money_in(flows: &[Flow], from: Option<NaiveDate>, to: Option<NaiveDate>) -> Money {
    let mut m = Money::default();
    for f in flows {
        if from.map(|d| f.flow_date >= d).unwrap_or(true) && to.map(|d| f.flow_date <= d).unwrap_or(true) {
            m.add(f);
        }
    }
    m
}

pub fn money_by_month(flows: &[Flow]) -> BTreeMap<(i32, u32), Money> {
    let mut out: BTreeMap<(i32, u32), Money> = BTreeMap::new();
    for f in flows {
        out.entry((f.flow_date.year(), f.flow_date.month())).or_default().add(f);
    }
    out
}

/// Ciclo de consumo con el valor ya convertido para mostrar.
#[derive(Debug, Clone)]
pub struct CycleView {
    pub cycle: Cycle,
    pub group: String,
    pub fuel: FuelKind,
    pub consumption: Option<Consumption>,
    pub trend: Option<(Trend, f64)>,
}

/// Agrupa los repostajes de un vehículo y calcula sus ciclos de consumo.
pub fn cycles_for_vehicle(refuels: &[&Entry], unit: DistanceUnit, fmt: &Fmt) -> Vec<CycleView> {
    let mut groups: BTreeMap<String, (FuelKind, Vec<RefuelPoint>)> = BTreeMap::new();
    for e in refuels {
        let Some(odo) = e.row.odometer.and_then(|d| d.to_f64()) else { continue };
        for l in &e.lines {
            let g = groups.entry(l.group_key()).or_insert_with(|| (l.fuel(), Vec::new()));
            g.1.push(RefuelPoint {
                entry_id: e.row.id,
                at: e.row.occurred_at.naive_utc(),
                odometer: odo,
                quantity: l.base_quantity(),
                cost: l.total.to_f64().unwrap_or(0.0),
                full_tank: l.full_tank,
                missed_previous: e.row.missed_previous,
            });
        }
    }
    let mut out = Vec::new();
    for (group, (fuel, points)) in groups {
        let cycles = consumption::cycles(&points);
        for (i, c) in cycles.iter().enumerate() {
            out.push(CycleView {
                consumption: fmt.consumption(c.distance, unit, c.quantity, fuel),
                trend: consumption::trend_vs_previous(&cycles, i),
                cycle: c.clone(),
                group: group.clone(),
                fuel,
            });
        }
    }
    out.sort_by(|a, b| a.cycle.end_at.cmp(&b.cycle.end_at));
    out
}

/// Consumo promedio ponderado de una lista de ciclos del mismo tipo de combustible.
pub fn average(cycles: &[&CycleView], unit: DistanceUnit, fmt: &Fmt) -> Option<Consumption> {
    let first = cycles.first()?;
    let refs: Vec<&Cycle> = cycles.iter().map(|c| &c.cycle).collect();
    let (d, q) = consumption::weighted_average(&refs)?;
    fmt.consumption(d, unit, q, first.fuel)
}

/// El grupo de combustible principal (el que más ciclos tiene).
pub fn main_group(cycles: &[CycleView]) -> Option<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for c in cycles {
        *counts.entry(c.group.as_str()).or_default() += 1;
    }
    counts.into_iter().max_by_key(|(_, n)| *n).map(|(g, _)| g.to_string())
}

/// Variación porcentual entre dos valores (None si el anterior es cero).
pub fn change_pct(current: f64, previous: f64) -> Option<f64> {
    (previous.abs() > f64::EPSILON).then(|| (current - previous) / previous.abs() * 100.0)
}

pub fn f(v: Decimal) -> f64 {
    v.to_f64().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(m: u32, d: u32, odo: f64) -> Point {
        Point { date: NaiveDate::from_ymd_opt(2026, m, d).unwrap(), odometer: odo }
    }

    #[test]
    fn distance_uses_reading_before_period() {
        let pts = vec![p(1, 20, 1000.0), p(2, 3, 1300.0), p(2, 25, 1800.0), p(3, 2, 1900.0)];
        let feb = (NaiveDate::from_ymd_opt(2026, 2, 1), NaiveDate::from_ymd_opt(2026, 2, 28));
        assert_eq!(distance_in(&pts, feb.0, feb.1), 800.0);
        assert_eq!(distance_in(&pts, None, None), 900.0);
    }

    #[test]
    fn la_compra_del_vehiculo_se_aparta_de_los_gastos() {
        let flow = |amount: i64, purchase: i64| Flow {
            vehicle_id: Uuid::from_u128(1),
            kind: "expense".into(),
            member_id: None,
            reason_id: None,
            place_id: None,
            direction: "cost".into(),
            flow_date: NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(),
            amount: amount.into(),
            purchase: purchase.into(),
        };
        // Una compra con la matrícula en el mismo gasto, y un gasto cualquiera.
        let flows = vec![flow(3_500, 3_300), flow(40, 0)];
        for (count, cost, purchase) in [(false, 240, 0), (true, 3_540, 3_300)] {
            let mut flows = flows.clone();
            assert_eq!(separate_purchases(&mut flows, count), Decimal::from(3_300));
            let m = money_in(&flows, None, None);
            assert_eq!((m.cost, m.expense, m.purchase), (cost.into(), 240.into(), purchase.into()));
        }
    }

    #[test]
    fn cada_unidad_suma_aparte() {
        let day = |d| NaiveDate::from_ymd_opt(2026, 12, d).unwrap();
        let trip = |a, b| vec![Point { date: day(1), odometer: a }, Point { date: day(9), odometer: b }];
        let tractor = Uuid::from_u128(3);
        let points = HashMap::from([(Uuid::from_u128(1), trip(100.0, 600.0)), (Uuid::from_u128(2), trip(0.0, 300.0)), (tractor, trip(50.0, 80.5))]);
        let of = |unit| distance_of_unit(&points, unit, |id| if id == tractor { DistanceUnit::H } else { DistanceUnit::Km }, None, None);
        assert_eq!((of(DistanceUnit::Km), of(DistanceUnit::H), of(DistanceUnit::Mi)), (800.0, 30.5, 0.0));
    }
}
