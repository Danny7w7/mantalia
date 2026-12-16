//! Formato de valores según la configuración de la cuenta, para las plantillas.

use chrono::{DateTime, NaiveDate, NaiveDateTime, Utc};
use chrono_tz::Tz;
use mantalia_core::format::{self, CurrencyDisplay, DateFormat, MoneyFormat, NumberFormat};
use mantalia_core::units::{ConsumptionUnit, Consumption, DistanceUnit, FuelKind, QuantityUnit};
use rust_decimal::prelude::*;

use crate::models::account::AccountRow;

#[derive(Debug, Clone)]
pub struct Fmt {
    pub money: MoneyFormat,
    pub number: NumberFormat,
    pub date_format: DateFormat,
    pub tz: Tz,
    pub volume_unit: QuantityUnit,
    pub gas_unit: QuantityUnit,
    pub consumption_unit: ConsumptionUnit,
    pub three_decimals: bool,
}

impl Fmt {
    pub fn from_account(a: &AccountRow) -> Self {
        Self {
            money: MoneyFormat {
                currency: a.currency_code.trim().to_string(),
                number: NumberFormat::parse(&a.number_format),
                display: CurrencyDisplay::parse(&a.currency_display),
                show_decimals: a.show_money_decimals,
            },
            number: NumberFormat::parse(&a.number_format),
            date_format: DateFormat::parse(&a.date_format),
            tz: a.timezone.parse().unwrap_or(chrono_tz::UTC),
            volume_unit: QuantityUnit::parse(&a.volume_unit).unwrap_or(QuantityUnit::L),
            gas_unit: QuantityUnit::parse(&a.gas_unit).unwrap_or(QuantityUnit::Kg),
            consumption_unit: ConsumptionUnit::parse(&a.consumption_unit).unwrap_or(ConsumptionUnit::KmL),
            three_decimals: a.three_decimal_volume,
        }
    }

    /// El panel escribe los montos con el símbolo: lo que se mezcla con él, también.
    pub fn use_symbol(&mut self) {
        self.money.display = CurrencyDisplay::SymbolBefore;
    }

    pub fn currency(&self) -> &str {
        &self.money.currency
    }

    pub fn money(&self, v: &Decimal) -> String {
        self.money.format(*v)
    }

    pub fn money_f(&self, v: &f64) -> String {
        self.money.format_f64(*v)
    }

    pub fn money_signed(&self, v: &Decimal) -> String {
        if v.is_sign_positive() && !v.is_zero() {
            format!("+{}", self.money.format(*v))
        } else {
            self.money.format(*v)
        }
    }

    pub fn unit_price(&self, v: &Decimal) -> String {
        self.money.format_unit_price(*v)
    }

    /// Número sin decimales con separador de miles.
    pub fn int(&self, v: &f64) -> String {
        format::number_f64(*v, 0, self.number)
    }

    pub fn dec(&self, v: &f64, decimals: u32) -> String {
        format::number_f64(*v, decimals, self.number)
    }

    pub fn odo(&self, v: &Decimal) -> String {
        format::number_trim(*v, 1, self.number)
    }

    pub fn odo_f(&self, v: &f64) -> String {
        Decimal::from_f64(*v).map(|d| self.odo(&d)).unwrap_or_default()
    }

    pub fn qty(&self, v: &Decimal) -> String {
        format::number_trim(*v, if self.three_decimals { 3 } else { 2 }, self.number)
    }

    pub fn pct(&self, v: &f64) -> String {
        format!("{}\u{a0}%", format::number_f64(*v, 1, self.number))
    }

    pub fn date(&self, d: &NaiveDate) -> String {
        format::date(*d, self.date_format)
    }

    pub fn local(&self, t: &DateTime<Utc>) -> NaiveDateTime {
        t.with_timezone(&self.tz).naive_local()
    }

    pub fn local_date(&self, t: &DateTime<Utc>) -> NaiveDate {
        self.local(t).date()
    }

    pub fn datetime(&self, t: &DateTime<Utc>) -> String {
        format::datetime(self.local(t), self.date_format)
    }

    pub fn date_of(&self, t: &DateTime<Utc>) -> String {
        format::date(self.local_date(t), self.date_format)
    }

    /// Valor para un <input type="date">.
    pub fn input_date(&self, t: &DateTime<Utc>) -> String {
        self.local_date(t).format("%Y-%m-%d").to_string()
    }

    /// Valor para un <input type="time">.
    pub fn input_time(&self, t: &DateTime<Utc>) -> String {
        self.local(t).format("%H:%M").to_string()
    }

    pub fn now_local(&self) -> NaiveDateTime {
        Utc::now().with_timezone(&self.tz).naive_local()
    }

    pub fn today(&self) -> NaiveDate {
        self.now_local().date()
    }

    /// Convierte fecha y hora locales a UTC.
    pub fn to_utc(&self, local: NaiveDateTime) -> DateTime<Utc> {
        use chrono::offset::LocalResult;
        use chrono::TimeZone;
        match self.tz.from_local_datetime(&local) {
            LocalResult::Single(t) => t.with_timezone(&Utc),
            LocalResult::Ambiguous(a, _) => a.with_timezone(&Utc),
            LocalResult::None => self
                .tz
                .from_local_datetime(&(local + chrono::Duration::hours(1)))
                .earliest()
                .map(|t| t.with_timezone(&Utc))
                .unwrap_or_else(|| Utc.from_utc_datetime(&local)),
        }
    }

    pub fn quantity_unit(&self, kind: FuelKind) -> QuantityUnit {
        QuantityUnit::for_fuel(kind, self.volume_unit, self.gas_unit)
    }

    pub fn consumption(&self, distance: f64, unit: DistanceUnit, base_quantity: f64, kind: FuelKind) -> Option<Consumption> {
        mantalia_core::units::consumption(
            distance,
            unit,
            base_quantity,
            kind,
            self.consumption_unit,
            self.volume_unit,
            self.gas_unit,
        )
    }

    pub fn consumption_text(&self, c: &Consumption) -> String {
        format!("{} {}", format::number_f64(c.value, 2, self.number), c.symbol)
    }

    pub fn bytes(&self, v: &i64) -> String {
        format::bytes(*v)
    }
}

impl Fmt {
    /// Separadores y moneda en JSON para el JavaScript de la página.
    pub fn js_format(&self) -> String {
        let (thousands, decimal) = match self.number {
            NumberFormat::DotComma => (".", ","),
            NumberFormat::CommaDot => (",", "."),
            NumberFormat::SpaceComma => ("\u{202f}", ","),
        };
        let cur = self.currency();
        let (prefix, suffix) = match self.money.display {
            CurrencyDisplay::CodeAfter => (String::new(), format!("\u{a0}{cur}")),
            CurrencyDisplay::CodeBefore => (format!("{cur}\u{a0}"), String::new()),
            CurrencyDisplay::SymbolBefore => (format!("{}\u{a0}", format::currency_symbol(cur)), String::new()),
        };
        serde_json::json!({
            "thousands": thousands,
            "decimal": decimal,
            "prefix": prefix,
            "suffix": suffix,
            "moneyDecimals": self.money.decimals(),
        })
        .to_string()
    }
}
