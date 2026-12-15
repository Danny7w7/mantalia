//! Periodos predefinidos para filtros e informes.

use chrono::{Datelike, Days, Months, NaiveDate};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    CurrentMonth,
    PreviousMonth,
    Last30Days,
    Last3Months,
    Last6Months,
    LastYear,
    All,
    Custom,
}

impl Preset {
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CurrentMonth => "current_month",
            Self::PreviousMonth => "previous_month",
            Self::Last30Days => "last_30_days",
            Self::Last3Months => "last_3_months",
            Self::Last6Months => "last_6_months",
            Self::LastYear => "last_year",
            Self::All => "all",
            Self::Custom => "custom",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::CurrentMonth => "Mes actual",
            Self::PreviousMonth => "Mes anterior",
            Self::Last30Days => "Últimos 30 días",
            Self::Last3Months => "Últimos 3 meses",
            Self::Last6Months => "Últimos 6 meses",
            Self::LastYear => "Último año",
            Self::All => "Todo el periodo",
            Self::Custom => "Personalizado",
        }
    }
    pub const ALL: [Preset; 8] = [
        Self::CurrentMonth,
        Self::PreviousMonth,
        Self::Last30Days,
        Self::Last3Months,
        Self::Last6Months,
        Self::LastYear,
        Self::All,
        Self::Custom,
    ];

    /// Rango de fechas (inclusivo). `None` en un extremo significa sin límite.
    pub fn range(self, today: NaiveDate) -> (Option<NaiveDate>, Option<NaiveDate>) {
        let month_start = first_of_month(today);
        match self {
            Self::CurrentMonth => (Some(month_start), Some(last_of_month(today))),
            Self::PreviousMonth => {
                let prev = month_start.checked_sub_months(Months::new(1)).unwrap_or(month_start);
                (Some(prev), Some(last_of_month(prev)))
            }
            Self::Last30Days => (today.checked_sub_days(Days::new(29)), Some(today)),
            Self::Last3Months => (today.checked_sub_months(Months::new(3)).map(|d| d + Days::new(1)), Some(today)),
            Self::Last6Months => (today.checked_sub_months(Months::new(6)).map(|d| d + Days::new(1)), Some(today)),
            Self::LastYear => (today.checked_sub_months(Months::new(12)).map(|d| d + Days::new(1)), Some(today)),
            Self::All | Self::Custom => (None, None),
        }
    }
}

pub fn first_of_month(d: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap_or(d)
}

pub fn last_of_month(d: NaiveDate) -> NaiveDate {
    first_of_month(d)
        .checked_add_months(Months::new(1))
        .and_then(|n| n.pred_opt())
        .unwrap_or(d)
}

/// Meses (año, mes) entre dos fechas, ambos incluidos.
pub fn months_between(from: NaiveDate, to: NaiveDate) -> Vec<(i32, u32)> {
    let mut out = Vec::new();
    let mut cur = first_of_month(from);
    let end = first_of_month(to);
    while cur <= end && out.len() < 600 {
        out.push((cur.year(), cur.month()));
        cur = match cur.checked_add_months(Months::new(1)) {
            Some(n) => n,
            None => break,
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_month_range() {
        let today = NaiveDate::from_ymd_opt(2026, 3, 15).unwrap();
        let (a, b) = Preset::PreviousMonth.range(today);
        assert_eq!(a, NaiveDate::from_ymd_opt(2026, 2, 1));
        assert_eq!(b, NaiveDate::from_ymd_opt(2026, 2, 28));
    }

    #[test]
    fn months_list() {
        let a = NaiveDate::from_ymd_opt(2025, 11, 20).unwrap();
        let b = NaiveDate::from_ymd_opt(2026, 2, 3).unwrap();
        assert_eq!(months_between(a, b), vec![(2025, 11), (2025, 12), (2026, 1), (2026, 2)]);
    }
}
