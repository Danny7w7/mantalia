//! Recordatorios por kilometraje, por fecha o lo que ocurra primero.

use chrono::{Days, Months, NaiveDate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatUnit {
    Day,
    Week,
    Month,
    Year,
}

impl RepeatUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "day" => Some(Self::Day),
            "week" => Some(Self::Week),
            "month" => Some(Self::Month),
            "year" => Some(Self::Year),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
            Self::Year => "year",
        }
    }
    pub fn label(self, n: i32) -> &'static str {
        match (self, n == 1) {
            (Self::Day, true) => "día",
            (Self::Day, false) => "días",
            (Self::Week, true) => "semana",
            (Self::Week, false) => "semanas",
            (Self::Month, true) => "mes",
            (Self::Month, false) => "meses",
            (Self::Year, true) => "año",
            (Self::Year, false) => "años",
        }
    }
    pub const ALL: [RepeatUnit; 4] = [Self::Day, Self::Week, Self::Month, Self::Year];
}

pub fn add_period(date: NaiveDate, every: i32, unit: RepeatUnit) -> Option<NaiveDate> {
    let n = every.clamp(1, 10_000) as u32;
    match unit {
        RepeatUnit::Day => date.checked_add_days(Days::new(n as u64)),
        RepeatUnit::Week => date.checked_add_days(Days::new(7 * n as u64)),
        RepeatUnit::Month => date.checked_add_months(Months::new(n)),
        RepeatUnit::Year => date.checked_add_months(Months::new(12 * n)),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Overdue,
    Soon,
    Ok,
}

impl Status {
    pub fn css(self) -> &'static str {
        match self {
            Self::Overdue => "overdue",
            Self::Soon => "soon",
            Self::Ok => "ok",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Due {
    pub status: Status,
    /// Distancia que falta (negativa si ya pasó).
    pub distance_left: Option<f64>,
    /// Días que faltan (negativos si ya pasó).
    pub days_left: Option<i64>,
}

/// Estado de un recordatorio con el odómetro y la fecha actuales.
pub fn due(
    due_odometer: Option<f64>,
    due_date: Option<NaiveDate>,
    current_odometer: Option<f64>,
    today: NaiveDate,
    advance_distance: f64,
    advance_days: i64,
) -> Due {
    let distance_left = match (due_odometer, current_odometer) {
        (Some(d), Some(c)) => Some(d - c),
        (Some(d), None) => Some(d),
        _ => None,
    };
    let days_left = due_date.map(|d| (d - today).num_days());

    let by_distance = distance_left.map(|left| {
        if left <= 0.0 {
            Status::Overdue
        } else if left <= advance_distance {
            Status::Soon
        } else {
            Status::Ok
        }
    });
    let by_date = days_left.map(|left| {
        if left < 0 {
            Status::Overdue
        } else if left <= advance_days {
            Status::Soon
        } else {
            Status::Ok
        }
    });
    let status = match (by_distance, by_date) {
        (Some(a), Some(b)) => a.min(b),
        (Some(a), None) | (None, Some(a)) => a,
        (None, None) => Status::Ok,
    };
    Due { status, distance_left, days_left }
}

/// Próximo vencimiento de un recordatorio que se repite, contado desde el
/// registro que lo cumplió.
pub fn next_due(
    done_odometer: Option<f64>,
    done_date: NaiveDate,
    repeat_distance: Option<f64>,
    repeat_every: Option<i32>,
    repeat_unit: Option<RepeatUnit>,
) -> (Option<f64>, Option<NaiveDate>) {
    let odo = match (done_odometer, repeat_distance) {
        (Some(o), Some(d)) if d > 0.0 => Some(o + d),
        _ => None,
    };
    let date = match (repeat_every, repeat_unit) {
        (Some(n), Some(u)) if n > 0 => add_period(done_date, n, u),
        _ => None,
    };
    (odo, date)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn whichever_comes_first() {
        let today = d(2026, 12, 14);
        // Faltan 2.182 km pero solo 2 días: ya está cerca.
        let s = due(Some(133_857.0), Some(d(2026, 12, 16)), Some(131_675.0), today, 150.0, 3);
        assert_eq!(s.status, Status::Soon);
        assert_eq!(s.days_left, Some(2));
        // Pasado por kilometraje.
        let s = due(Some(129_619.0), None, Some(131_675.0), today, 150.0, 3);
        assert_eq!(s.status, Status::Overdue);
        assert_eq!(s.distance_left, Some(-2056.0));
    }

    #[test]
    fn next_due_adds_interval() {
        let (o, dt) = next_due(Some(10_000.0), d(2026, 1, 31), Some(5_000.0), Some(3), Some(RepeatUnit::Month));
        assert_eq!(o, Some(15_000.0));
        assert_eq!(dt, Some(d(2026, 4, 30)));
    }
}
