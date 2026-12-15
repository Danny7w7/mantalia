//! Unidades de distancia, cantidad de combustible y consumo.

use serde::{Deserialize, Serialize};

pub const LITERS_PER_GAL_US: f64 = 3.785_411_784;
pub const LITERS_PER_GAL_IMP: f64 = 4.546_09;
pub const KM_PER_MI: f64 = 1.609_344;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DistanceUnit {
    Km,
    Mi,
    /// Horas de uso (horómetro), para maquinaria.
    H,
}

impl DistanceUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "km" => Some(Self::Km),
            "mi" => Some(Self::Mi),
            "h" => Some(Self::H),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Km => "km",
            Self::Mi => "mi",
            Self::H => "h",
        }
    }
    pub fn label(self) -> &'static str {
        self.as_str()
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Km => "Kilómetros (km)",
            Self::Mi => "Millas (mi)",
            Self::H => "Horas de uso (h)",
        }
    }
    /// "Odómetro" o "Horómetro".
    pub fn meter_name(self) -> &'static str {
        match self {
            Self::H => "Horómetro",
            _ => "Odómetro",
        }
    }
    pub const ALL: [DistanceUnit; 3] = [Self::Km, Self::Mi, Self::H];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FuelKind {
    Liquid,
    Lpg,
    Cng,
    Electric,
}

impl FuelKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "liquid" => Some(Self::Liquid),
            "lpg" => Some(Self::Lpg),
            "cng" => Some(Self::Cng),
            "electric" => Some(Self::Electric),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Liquid => "liquid",
            Self::Lpg => "lpg",
            Self::Cng => "cng",
            Self::Electric => "electric",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Liquid => "Líquido (gasolina, diésel, etanol…)",
            Self::Lpg => "Gas licuado (GLP)",
            Self::Cng => "Gas natural (GNC)",
            Self::Electric => "Eléctrico",
        }
    }
    pub fn short_name(self) -> &'static str {
        match self {
            Self::Liquid => "Líquido",
            Self::Lpg => "GLP",
            Self::Cng => "GNC",
            Self::Electric => "Eléctrico",
        }
    }
    pub fn is_gas(self) -> bool {
        matches!(self, Self::Lpg | Self::Cng)
    }
    pub const ALL: [FuelKind; 4] = [Self::Liquid, Self::Lpg, Self::Cng, Self::Electric];
}

/// Unidad en la que se registra la cantidad de un repostaje.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuantityUnit {
    L,
    GalUs,
    GalImp,
    Kg,
    M3,
    Gge,
    Kwh,
}

impl QuantityUnit {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "l" => Some(Self::L),
            "gal_us" => Some(Self::GalUs),
            "gal_imp" => Some(Self::GalImp),
            "kg" => Some(Self::Kg),
            "m3" => Some(Self::M3),
            "gge" => Some(Self::Gge),
            "kwh" => Some(Self::Kwh),
            _ => None,
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::L => "l",
            Self::GalUs => "gal_us",
            Self::GalImp => "gal_imp",
            Self::Kg => "kg",
            Self::M3 => "m3",
            Self::Gge => "gge",
            Self::Kwh => "kwh",
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::GalUs | Self::GalImp => "gal",
            Self::Kg => "kg",
            Self::M3 => "m³",
            Self::Gge => "GGE",
            Self::Kwh => "kWh",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::L => "Litros (L)",
            Self::GalUs => "Galón americano (gal)",
            Self::GalImp => "Galón imperial (gal)",
            Self::Kg => "Kilogramos (kg)",
            Self::M3 => "Metros cúbicos (m³)",
            Self::Gge => "Galón equivalente de gasolina (GGE)",
            Self::Kwh => "Kilovatios hora (kWh)",
        }
    }
    /// Convierte a la unidad base de su familia: litros para líquidos; los
    /// gases y la electricidad se quedan en su propia unidad.
    pub fn to_base(self, quantity: f64) -> f64 {
        match self {
            Self::GalUs => quantity * LITERS_PER_GAL_US,
            Self::GalImp => quantity * LITERS_PER_GAL_IMP,
            _ => quantity,
        }
    }
    pub fn from_base(self, base: f64) -> f64 {
        match self {
            Self::GalUs => base / LITERS_PER_GAL_US,
            Self::GalImp => base / LITERS_PER_GAL_IMP,
            _ => base,
        }
    }
    /// Unidad con que la cuenta registra este tipo de combustible.
    pub fn for_fuel(kind: FuelKind, volume_unit: QuantityUnit, gas_unit: QuantityUnit) -> Self {
        match kind {
            FuelKind::Liquid => volume_unit,
            FuelKind::Lpg | FuelKind::Cng => gas_unit,
            FuelKind::Electric => Self::Kwh,
        }
    }
    pub const VOLUME: [QuantityUnit; 3] = [Self::L, Self::GalUs, Self::GalImp];
    pub const GAS: [QuantityUnit; 3] = [Self::Kg, Self::M3, Self::Gge];
}

/// Formato en que se muestra el consumo de combustibles líquidos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConsumptionUnit {
    KmL,
    KmGalUs,
    KmGalImp,
    L100km,
    GalUs100km,
    GalImp100km,
    MiL,
    MiGalUs,
    MiGalImp,
    L100mi,
    GalUs100mi,
    GalImp100mi,
}

impl ConsumptionUnit {
    pub const ALL: [ConsumptionUnit; 12] = [
        Self::KmL,
        Self::KmGalUs,
        Self::KmGalImp,
        Self::L100km,
        Self::GalUs100km,
        Self::GalImp100km,
        Self::MiL,
        Self::MiGalUs,
        Self::MiGalImp,
        Self::L100mi,
        Self::GalUs100mi,
        Self::GalImp100mi,
    ];
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|u| u.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::KmL => "km_l",
            Self::KmGalUs => "km_gal_us",
            Self::KmGalImp => "km_gal_imp",
            Self::L100km => "l_100km",
            Self::GalUs100km => "gal_us_100km",
            Self::GalImp100km => "gal_imp_100km",
            Self::MiL => "mi_l",
            Self::MiGalUs => "mi_gal_us",
            Self::MiGalImp => "mi_gal_imp",
            Self::L100mi => "l_100mi",
            Self::GalUs100mi => "gal_us_100mi",
            Self::GalImp100mi => "gal_imp_100mi",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::KmL => "km/L",
            Self::KmGalUs => "km/galón americano",
            Self::KmGalImp => "km/galón imperial",
            Self::L100km => "L/100 km",
            Self::GalUs100km => "galón americano/100 km",
            Self::GalImp100km => "galón imperial/100 km",
            Self::MiL => "mi/L",
            Self::MiGalUs => "mi/galón americano (mpg)",
            Self::MiGalImp => "mi/galón imperial (mpg)",
            Self::L100mi => "L/100 mi",
            Self::GalUs100mi => "galón americano/100 mi",
            Self::GalImp100mi => "galón imperial/100 mi",
        }
    }
    pub fn symbol(self) -> &'static str {
        match self {
            Self::KmL => "km/L",
            Self::KmGalUs | Self::KmGalImp => "km/gal",
            Self::L100km => "L/100km",
            Self::GalUs100km | Self::GalImp100km => "gal/100km",
            Self::MiL => "mi/L",
            Self::MiGalUs | Self::MiGalImp => "mpg",
            Self::L100mi => "L/100mi",
            Self::GalUs100mi | Self::GalImp100mi => "gal/100mi",
        }
    }
    fn distance(self) -> DistanceUnit {
        match self {
            Self::KmL | Self::KmGalUs | Self::KmGalImp | Self::L100km | Self::GalUs100km | Self::GalImp100km => {
                DistanceUnit::Km
            }
            _ => DistanceUnit::Mi,
        }
    }
    fn volume(self) -> QuantityUnit {
        match self {
            Self::KmL | Self::L100km | Self::MiL | Self::L100mi => QuantityUnit::L,
            Self::KmGalUs | Self::GalUs100km | Self::MiGalUs | Self::GalUs100mi => QuantityUnit::GalUs,
            _ => QuantityUnit::GalImp,
        }
    }
    fn per_hundred(self) -> bool {
        matches!(
            self,
            Self::L100km | Self::GalUs100km | Self::GalImp100km | Self::L100mi | Self::GalUs100mi | Self::GalImp100mi
        )
    }
    /// Para los formatos "por 100", un número menor es mejor.
    pub fn lower_is_better(self) -> bool {
        self.per_hundred()
    }
}

/// Un consumo calculado, listo para mostrar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Consumption {
    pub value: f64,
    pub symbol: &'static str,
    pub lower_is_better: bool,
}

/// Calcula el consumo con la distancia en la unidad del vehículo y la cantidad
/// en la unidad base de su familia (litros, unidad de gas o kWh).
pub fn consumption(
    distance: f64,
    vehicle_unit: DistanceUnit,
    base_quantity: f64,
    fuel: FuelKind,
    display: ConsumptionUnit,
    volume_unit: QuantityUnit,
    gas_unit: QuantityUnit,
) -> Option<Consumption> {
    if distance <= 0.0 || base_quantity <= 0.0 {
        return None;
    }
    if vehicle_unit == DistanceUnit::H {
        // Maquinaria: cantidad por hora de uso.
        let unit = QuantityUnit::for_fuel(fuel, volume_unit, gas_unit);
        let quantity = unit.from_base(base_quantity);
        let symbol = match unit {
            QuantityUnit::L => "L/h",
            QuantityUnit::GalUs | QuantityUnit::GalImp => "gal/h",
            QuantityUnit::Kg => "kg/h",
            QuantityUnit::M3 => "m³/h",
            QuantityUnit::Gge => "GGE/h",
            QuantityUnit::Kwh => "kWh/h",
        };
        return Some(Consumption { value: quantity / distance, symbol, lower_is_better: true });
    }
    match fuel {
        FuelKind::Liquid => {
            let dist = convert_distance(distance, vehicle_unit, display.distance());
            let vol = display.volume().from_base(base_quantity);
            let value = if display.per_hundred() { vol * 100.0 / dist } else { dist / vol };
            Some(Consumption { value, symbol: display.symbol(), lower_is_better: display.lower_is_better() })
        }
        FuelKind::Lpg | FuelKind::Cng => {
            let symbol = match (vehicle_unit, gas_unit) {
                (DistanceUnit::Mi, QuantityUnit::Kg) => "mi/kg",
                (DistanceUnit::Mi, QuantityUnit::M3) => "mi/m³",
                (DistanceUnit::Mi, _) => "mi/GGE",
                (_, QuantityUnit::Kg) => "km/kg",
                (_, QuantityUnit::M3) => "km/m³",
                _ => "km/GGE",
            };
            Some(Consumption { value: distance / base_quantity, symbol, lower_is_better: false })
        }
        FuelKind::Electric => {
            let symbol = if vehicle_unit == DistanceUnit::Mi { "mi/kWh" } else { "km/kWh" };
            Some(Consumption { value: distance / base_quantity, symbol, lower_is_better: false })
        }
    }
}

pub fn convert_distance(value: f64, from: DistanceUnit, to: DistanceUnit) -> f64 {
    match (from, to) {
        (DistanceUnit::Km, DistanceUnit::Mi) => value / KM_PER_MI,
        (DistanceUnit::Mi, DistanceUnit::Km) => value * KM_PER_MI,
        _ => value,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn km_per_gallon_from_liters() {
        // 300 km con 3 galones americanos = 100 km/gal.
        let liters = QuantityUnit::GalUs.to_base(3.0);
        let c = consumption(
            300.0,
            DistanceUnit::Km,
            liters,
            FuelKind::Liquid,
            ConsumptionUnit::KmGalUs,
            QuantityUnit::GalUs,
            QuantityUnit::Kg,
        )
        .unwrap();
        assert!((c.value - 100.0).abs() < 1e-9);
        assert_eq!(c.symbol, "km/gal");
    }

    #[test]
    fn liters_per_hundred() {
        let c = consumption(
            500.0,
            DistanceUnit::Km,
            40.0,
            FuelKind::Liquid,
            ConsumptionUnit::L100km,
            QuantityUnit::L,
            QuantityUnit::Kg,
        )
        .unwrap();
        assert!((c.value - 8.0).abs() < 1e-9);
        assert!(c.lower_is_better);
    }

    #[test]
    fn hours_vehicle_uses_quantity_per_hour() {
        let c = consumption(
            10.0,
            DistanceUnit::H,
            50.0,
            FuelKind::Liquid,
            ConsumptionUnit::KmL,
            QuantityUnit::L,
            QuantityUnit::Kg,
        )
        .unwrap();
        assert_eq!(c.symbol, "L/h");
        assert!((c.value - 5.0).abs() < 1e-9);
    }
}
