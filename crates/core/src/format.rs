//! Formato de números, dinero y fechas según la configuración de la cuenta.

use chrono::{Datelike, NaiveDate, NaiveDateTime, Timelike};
use rust_decimal::prelude::ToPrimitive;
use rust_decimal::{Decimal, RoundingStrategy};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NumberFormat {
    /// 1.234,56
    DotComma,
    /// 1,234.56
    CommaDot,
    /// 1 234,56
    SpaceComma,
}

impl NumberFormat {
    pub fn parse(s: &str) -> Self {
        match s {
            "comma_dot" => Self::CommaDot,
            "space_comma" => Self::SpaceComma,
            _ => Self::DotComma,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::DotComma => "dot_comma",
            Self::CommaDot => "comma_dot",
            Self::SpaceComma => "space_comma",
        }
    }
    pub fn example(self) -> &'static str {
        match self {
            Self::DotComma => "1.234,56",
            Self::CommaDot => "1,234.56",
            Self::SpaceComma => "1 234,56",
        }
    }
    fn separators(self) -> (&'static str, &'static str) {
        match self {
            Self::DotComma => (".", ","),
            Self::CommaDot => (",", "."),
            Self::SpaceComma => ("\u{202f}", ","),
        }
    }
    pub const ALL: [NumberFormat; 3] = [Self::DotComma, Self::CommaDot, Self::SpaceComma];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrencyDisplay {
    /// 1.000 COP
    CodeAfter,
    /// $ 1.000
    SymbolBefore,
    /// COP 1.000
    CodeBefore,
}

impl CurrencyDisplay {
    pub fn parse(s: &str) -> Self {
        match s {
            "symbol_before" => Self::SymbolBefore,
            "code_before" => Self::CodeBefore,
            _ => Self::CodeAfter,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::CodeAfter => "code_after",
            Self::SymbolBefore => "symbol_before",
            Self::CodeBefore => "code_before",
        }
    }
    pub const ALL: [CurrencyDisplay; 3] = [Self::CodeAfter, Self::SymbolBefore, Self::CodeBefore];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFormat {
    Dmy,
    Mdy,
    Ymd,
}

impl DateFormat {
    pub fn parse(s: &str) -> Self {
        match s {
            "mm/dd/yyyy" => Self::Mdy,
            "yyyy-mm-dd" => Self::Ymd,
            _ => Self::Dmy,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Dmy => "dd/mm/yyyy",
            Self::Mdy => "mm/dd/yyyy",
            Self::Ymd => "yyyy-mm-dd",
        }
    }
    pub const ALL: [DateFormat; 3] = [Self::Dmy, Self::Mdy, Self::Ymd];
}

/// Decimales que usa cada moneda (ISO 4217).
pub fn currency_minor_units(code: &str) -> u32 {
    match code {
        "BIF" | "CLP" | "DJF" | "GNF" | "ISK" | "JPY" | "KMF" | "KRW" | "PYG" | "RWF" | "UGX" | "UYI" | "VND"
        | "VUV" | "XAF" | "XOF" | "XPF" => 0,
        "BHD" | "IQD" | "JOD" | "KWD" | "LYD" | "OMR" | "TND" => 3,
        _ => 2,
    }
}

pub fn currency_symbol(code: &str) -> &str {
    match code {
        "USD" | "COP" | "MXN" | "ARS" | "CLP" | "CAD" | "AUD" | "NZD" | "SGD" | "HKD" | "CUP" | "SRD" | "TTD"
        | "BSD" | "BBD" | "BZD" | "JMD" | "XCD" | "GYD" | "FJD" | "LRD" | "NAD" | "SBD" | "KYD" => "$",
        "EUR" => "€",
        "GBP" | "GIP" | "FKP" | "SHP" => "£",
        "BRL" => "R$",
        "PEN" => "S/",
        "BOB" => "Bs",
        "VES" => "Bs.",
        "CRC" => "₡",
        "GTQ" => "Q",
        "HNL" => "L",
        "NIO" => "C$",
        "PYG" => "₲",
        "UYU" => "$U",
        "DOP" => "RD$",
        "PAB" => "B/.",
        "JPY" | "CNY" => "¥",
        "INR" => "₹",
        "KRW" => "₩",
        "TRY" => "₺",
        "RUB" => "₽",
        "UAH" => "₴",
        "ILS" => "₪",
        "PHP" => "₱",
        "NGN" => "₦",
        "VND" => "₫",
        "THB" => "฿",
        "PLN" => "zł",
        "CHF" => "CHF",
        "ZAR" => "R",
        _ => code,
    }
}

/// Formatea un número con separador de miles y la cantidad de decimales dada.
pub fn number(value: Decimal, decimals: u32, fmt: NumberFormat) -> String {
    let rounded = value.round_dp_with_strategy(decimals, RoundingStrategy::MidpointAwayFromZero);
    let negative = rounded.is_sign_negative() && !rounded.is_zero();
    let abs = rounded.abs();
    let text = format!("{:.*}", decimals as usize, abs);
    let (int_part, frac_part) = match text.split_once('.') {
        Some((i, f)) => (i.to_string(), Some(f.to_string())),
        None => (text, None),
    };
    let (group, dec) = fmt.separators();
    let mut grouped = String::new();
    let len = int_part.len();
    for (i, ch) in int_part.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            grouped.push_str(group);
        }
        grouped.push(ch);
    }
    let mut out = String::new();
    if negative {
        out.push('-');
    }
    out.push_str(&grouped);
    if let Some(f) = frac_part {
        if !f.is_empty() {
            out.push_str(dec);
            out.push_str(&f);
        }
    }
    out
}

/// Número con decimales opcionales: muestra hasta `max_decimals` y quita ceros
/// sobrantes (3,50 → 3,5; 4,00 → 4).
pub fn number_trim(value: Decimal, max_decimals: u32, fmt: NumberFormat) -> String {
    let rounded = value.round_dp_with_strategy(max_decimals, RoundingStrategy::MidpointAwayFromZero).normalize();
    let scale = rounded.scale().min(max_decimals);
    number(rounded, scale, fmt)
}

pub fn number_f64(value: f64, decimals: u32, fmt: NumberFormat) -> String {
    match Decimal::from_f64_retain(value) {
        Some(d) => number(d, decimals, fmt),
        None => "—".into(),
    }
}

/// Configuración para mostrar dinero de una cuenta.
#[derive(Debug, Clone)]
pub struct MoneyFormat {
    pub currency: String,
    pub number: NumberFormat,
    pub display: CurrencyDisplay,
    pub show_decimals: bool,
}

impl MoneyFormat {
    pub fn decimals(&self) -> u32 {
        if self.show_decimals {
            currency_minor_units(&self.currency)
        } else {
            0
        }
    }
    pub fn format(&self, value: Decimal) -> String {
        self.format_with(value, self.decimals())
    }
    /// Para precios unitarios, que suelen necesitar decimales aunque la cuenta no los muestre.
    pub fn format_unit_price(&self, value: Decimal) -> String {
        let decimals = if value.abs() < Decimal::from(100) { 2.max(self.decimals()) } else { self.decimals() };
        self.format_with(value, decimals)
    }
    pub fn format_with(&self, value: Decimal, decimals: u32) -> String {
        let rounded = value.round_dp_with_strategy(decimals, RoundingStrategy::MidpointAwayFromZero);
        let sign = if rounded.is_sign_negative() && !rounded.is_zero() { "-" } else { "" };
        let n = number(rounded.abs(), decimals, self.number);
        match self.display {
            CurrencyDisplay::CodeAfter => format!("{sign}{n}\u{a0}{}", self.currency),
            CurrencyDisplay::CodeBefore => format!("{sign}{}\u{a0}{n}", self.currency),
            CurrencyDisplay::SymbolBefore => format!("{sign}{}\u{a0}{n}", currency_symbol(&self.currency)),
        }
    }
    pub fn format_f64(&self, value: f64) -> String {
        Decimal::from_f64_retain(value).map(|d| self.format(d)).unwrap_or_else(|| "—".into())
    }
}

pub fn date(d: NaiveDate, fmt: DateFormat) -> String {
    match fmt {
        DateFormat::Dmy => format!("{:02}/{:02}/{:04}", d.day(), d.month(), d.year()),
        DateFormat::Mdy => format!("{:02}/{:02}/{:04}", d.month(), d.day(), d.year()),
        DateFormat::Ymd => format!("{:04}-{:02}-{:02}", d.year(), d.month(), d.day()),
    }
}

pub fn datetime(dt: NaiveDateTime, fmt: DateFormat) -> String {
    format!("{} {:02}:{:02}", date(dt.date(), fmt), dt.hour(), dt.minute())
}

pub const MONTHS: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

pub const MONTHS_SHORT: [&str; 12] = ["ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic"];

/// "14 dic"
pub fn day_month(d: NaiveDate) -> String {
    format!("{:02} {}", d.day(), MONTHS_SHORT[d.month0() as usize])
}

/// "Diciembre 2026"
pub fn month_year(year: i32, month: u32) -> String {
    let m = MONTHS[(month - 1) as usize];
    let mut c = m.chars();
    let cap: String = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
    format!("{cap} {year}")
}

/// "12/2026"
pub fn month_short(year: i32, month: u32) -> String {
    format!("{month:02}/{year}")
}

/// Texto relativo: "Hoy", "Ayer", "Mañana", "Hace 3 días", "En 5 días".
pub fn relative_days(days: i64) -> String {
    match days {
        0 => "Hoy".into(),
        -1 => "Ayer".into(),
        1 => "Mañana".into(),
        d if d < 0 => format!("Hace {} días", -d),
        d => format!("En {d} días"),
    }
}

pub fn decimal_to_f64(d: Decimal) -> f64 {
    d.to_f64().unwrap_or(0.0)
}

pub fn bytes(size: i64) -> String {
    let mb = size as f64 / 1_048_576.0;
    if mb >= 1.0 {
        format!("{mb:.2} MB")
    } else {
        format!("{:.0} KB", (size as f64 / 1024.0).max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;

    #[test]
    fn groups_thousands() {
        assert_eq!(number(dec!(1234567.891), 2, NumberFormat::DotComma), "1.234.567,89");
        assert_eq!(number(dec!(1234567.891), 0, NumberFormat::CommaDot), "1,234,568");
        assert_eq!(number(dec!(-950), 0, NumberFormat::DotComma), "-950");
        assert_eq!(number(dec!(0), 2, NumberFormat::CommaDot), "0.00");
    }

    #[test]
    fn trims_zeros() {
        assert_eq!(number_trim(dec!(3.500), 3, NumberFormat::DotComma), "3,5");
        assert_eq!(number_trim(dec!(4.000), 3, NumberFormat::DotComma), "4");
    }

    #[test]
    fn money_formats() {
        let f = MoneyFormat {
            currency: "COP".into(),
            number: NumberFormat::DotComma,
            display: CurrencyDisplay::CodeAfter,
            show_decimals: false,
        };
        assert_eq!(f.format(dec!(134000)), "134.000\u{a0}COP");
        assert_eq!(f.format(dec!(-134000)), "-134.000\u{a0}COP");
        let usd = MoneyFormat {
            currency: "USD".into(),
            number: NumberFormat::CommaDot,
            display: CurrencyDisplay::SymbolBefore,
            show_decimals: true,
        };
        assert_eq!(usd.format(dec!(1500.5)), "$\u{a0}1,500.50");
        assert_eq!(usd.format(dec!(-1500.5)), "-$\u{a0}1,500.50");
        assert_eq!(usd.format(dec!(-0.001)), "$\u{a0}0.00");
        let code_before = MoneyFormat {
            currency: "COP".into(),
            number: NumberFormat::DotComma,
            display: CurrencyDisplay::CodeBefore,
            show_decimals: false,
        };
        assert_eq!(code_before.format(dec!(-27)), "-COP\u{a0}27");
    }

    #[test]
    fn dates() {
        let d = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        assert_eq!(date(d, DateFormat::Dmy), "04/12/2026");
        assert_eq!(date(d, DateFormat::Mdy), "12/04/2026");
        assert_eq!(day_month(d), "04 dic");
        assert_eq!(month_year(2026, 12), "Diciembre 2026");
    }
}
