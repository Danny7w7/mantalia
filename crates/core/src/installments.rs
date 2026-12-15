//! Pago en cuotas: reparte un valor en N cuotas con su fecha.

use chrono::{Days, Months, NaiveDate};
use rust_decimal::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    Monthly,
    Biweekly,
    Weekly,
}

impl Period {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "monthly" => Some(Self::Monthly),
            "biweekly" => Some(Self::Biweekly),
            "weekly" => Some(Self::Weekly),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Monthly => "monthly",
            Self::Biweekly => "biweekly",
            Self::Weekly => "weekly",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Monthly => "Mensual",
            Self::Biweekly => "Cada 15 días",
            Self::Weekly => "Semanal",
        }
    }
    pub const ALL: [Period; 3] = [Self::Monthly, Self::Biweekly, Self::Weekly];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installment {
    pub number: i32,
    pub due_date: NaiveDate,
    pub amount: Decimal,
}

/// Reparte `total` en `count` cuotas. La diferencia por redondeo va a la última.
pub fn schedule(total: Decimal, count: i32, first: NaiveDate, period: Period) -> Vec<Installment> {
    let count = count.clamp(1, 99);
    let each = (total / Decimal::from(count)).round_dp(4);
    let mut out = Vec::with_capacity(count as usize);
    let mut assigned = Decimal::ZERO;
    for i in 0..count {
        let due_date = match period {
            Period::Monthly => first.checked_add_months(Months::new(i as u32)),
            Period::Biweekly => first.checked_add_days(Days::new(15 * i as u64)),
            Period::Weekly => first.checked_add_days(Days::new(7 * i as u64)),
        }
        .unwrap_or(first);
        let amount = if i == count - 1 { total - assigned } else { each };
        assigned += amount;
        out.push(Installment { number: i + 1, due_date, amount });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn splits_and_keeps_total() {
        let first = NaiveDate::from_ymd_opt(2026, 1, 31).unwrap();
        let s = schedule(dec!(100), 3, first, Period::Monthly);
        assert_eq!(s.len(), 3);
        assert_eq!(s.iter().map(|i| i.amount).sum::<Decimal>(), dec!(100));
        assert_eq!(s[1].due_date, NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
        assert_eq!(s[2].amount, dec!(33.3334));
    }
}
