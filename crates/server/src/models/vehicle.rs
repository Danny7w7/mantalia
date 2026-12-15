use mantalia_core::units::{DistanceUnit, FuelKind};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

pub const VEHICLE_TYPES: [(&str, &str); 6] = [
    ("car", "Carro"),
    ("motorcycle", "Moto"),
    ("truck", "Camión"),
    ("tractor", "Tractor"),
    ("machinery", "Maquinaria"),
    ("other", "Otro"),
];

pub fn vehicle_type_label(code: &str) -> &'static str {
    VEHICLE_TYPES.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or("Otro")
}

pub const OWNERSHIP: [(&str, &str); 6] = [
    ("own", "Propio"),
    ("partner", "De un socio"),
    ("third_party", "De un tercero"),
    ("rented", "Alquilado"),
    ("leased", "Leasing"),
    ("financed", "Financiado"),
];

pub fn ownership_label(code: &str) -> &'static str {
    OWNERSHIP.iter().find(|(c, _)| *c == code).map(|(_, l)| *l).unwrap_or("Propio")
}

/// Marcas comunes para sugerir mientras se escribe.
pub const BRANDS: &[&str] = &[
    "Audi", "Bajaj", "BMW", "BYD", "Chery", "Chevrolet", "Citroën", "Dacia", "DFSK", "Dodge", "Ducati", "Fiat",
    "Ford", "Foton", "Freightliner", "Great Wall", "Haval", "Hero", "Hino", "Honda", "Hyundai", "International",
    "Isuzu", "Iveco", "JAC", "Jeep", "Kawasaki", "Kenworth", "Kia", "KTM", "Land Rover", "Lexus", "Mahindra", "MAN",
    "Mazda", "Mercedes-Benz", "MG", "Mini", "Mitsubishi", "Nissan", "Opel", "Peugeot", "Porsche", "RAM",
    "Renault", "Royal Enfield", "Scania", "SEAT", "Škoda", "Subaru", "Suzuki", "Tesla", "Toyota", "TVS", "Volkswagen",
    "Volvo", "Yamaha",
];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct CustomField {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, FromRow)]
pub struct VehicleRow {
    pub id: Uuid,
    pub vehicle_type: String,
    pub brand: String,
    pub model: String,
    pub year: Option<i32>,
    pub name: Option<String>,
    pub plate: Option<String>,
    pub chassis: Option<String>,
    pub vin: Option<String>,
    pub distance_unit: String,
    pub fuel_kind: String,
    pub tank_capacity: Option<Decimal>,
    pub second_fuel_kind: Option<String>,
    pub second_tank_capacity: Option<Decimal>,
    pub ownership: String,
    pub owner_name: Option<String>,
    pub purchase_price: Option<Decimal>,
    pub sale_price: Option<Decimal>,
    pub speed_limit: Option<i32>,
    pub custom_fields: Json<Vec<CustomField>>,
    pub notes: Option<String>,
    pub active: bool,
}

/// Datos mínimos de un vehículo para selectores y listas.
#[derive(Debug, Clone, FromRow)]
pub struct VehicleBrief {
    pub id: Uuid,
    pub brand: String,
    pub model: String,
    pub name: Option<String>,
    pub plate: Option<String>,
    pub distance_unit: String,
    pub fuel_kind: String,
    pub second_fuel_kind: Option<String>,
    pub active: bool,
}

pub trait VehicleLabel {
    fn parts(&self) -> (&str, &str, Option<&str>, Option<&str>);
    /// Nombre para mostrar: apodo, o marca y modelo.
    fn label(&self) -> String {
        let (brand, model, name, plate) = self.parts();
        let base = match name {
            Some(n) if !n.trim().is_empty() => n.trim().to_string(),
            _ => format!("{brand} {model}"),
        };
        match plate {
            Some(p) if !p.trim().is_empty() && !base.contains(p.trim()) => format!("{} · {}", p.trim(), base),
            _ => base,
        }
    }
}

impl VehicleLabel for VehicleRow {
    fn parts(&self) -> (&str, &str, Option<&str>, Option<&str>) {
        (&self.brand, &self.model, self.name.as_deref(), self.plate.as_deref())
    }
}

impl VehicleLabel for VehicleBrief {
    fn parts(&self) -> (&str, &str, Option<&str>, Option<&str>) {
        (&self.brand, &self.model, self.name.as_deref(), self.plate.as_deref())
    }
}

impl VehicleBrief {
    pub fn display(&self) -> String {
        self.label()
    }
    pub fn unit(&self) -> DistanceUnit {
        DistanceUnit::parse(&self.distance_unit).unwrap_or(DistanceUnit::Km)
    }
    pub fn fuel(&self) -> FuelKind {
        FuelKind::parse(&self.fuel_kind).unwrap_or(FuelKind::Liquid)
    }
    pub fn second_fuel(&self) -> Option<FuelKind> {
        self.second_fuel_kind.as_deref().and_then(FuelKind::parse)
    }
}

impl VehicleRow {
    pub fn unit(&self) -> DistanceUnit {
        DistanceUnit::parse(&self.distance_unit).unwrap_or(DistanceUnit::Km)
    }
    pub fn fuel(&self) -> FuelKind {
        FuelKind::parse(&self.fuel_kind).unwrap_or(FuelKind::Liquid)
    }
    pub fn type_label(&self) -> &'static str {
        vehicle_type_label(&self.vehicle_type)
    }
    pub fn ownership_label(&self) -> &'static str {
        ownership_label(&self.ownership)
    }
}

const COLUMNS: &str = "id, vehicle_type, brand, model, year, name, plate, chassis, vin, distance_unit, fuel_kind,
    tank_capacity, second_fuel_kind, second_tank_capacity, ownership, owner_name, purchase_price, sale_price,
    speed_limit, custom_fields, notes, active";

const BRIEF: &str = "id, brand, model, name, plate, distance_unit, fuel_kind, second_fuel_kind, active";

/// Vehículos que puede ver un miembro (todos o solo los asignados).
pub async fn accessible(c: &mut PgConnection, member_id: Uuid, only_assigned: bool) -> sqlx::Result<Vec<VehicleBrief>> {
    sqlx::query_as::<_, VehicleBrief>(&format!(
        "SELECT {BRIEF} FROM vehicles v
         WHERE ($2 = false OR EXISTS (SELECT 1 FROM member_vehicles mv WHERE mv.vehicle_id = v.id AND mv.member_id = $1))
         ORDER BY v.active DESC, lower(coalesce(v.name, v.brand || ' ' || v.model))"
    ))
    .bind(member_id)
    .bind(only_assigned)
    .fetch_all(c)
    .await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<VehicleRow> {
    sqlx::query_as::<_, VehicleRow>(&format!("SELECT {COLUMNS} FROM vehicles WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

pub struct VehicleInput {
    pub vehicle_type: String,
    pub brand: String,
    pub model: String,
    pub year: Option<i32>,
    pub name: Option<String>,
    pub plate: Option<String>,
    pub chassis: Option<String>,
    pub vin: Option<String>,
    pub distance_unit: DistanceUnit,
    pub fuel_kind: FuelKind,
    pub tank_capacity: Option<Decimal>,
    pub second_fuel_kind: Option<FuelKind>,
    pub second_tank_capacity: Option<Decimal>,
    pub ownership: String,
    pub owner_name: Option<String>,
    pub purchase_price: Option<Decimal>,
    pub sale_price: Option<Decimal>,
    pub speed_limit: Option<i32>,
    pub custom_fields: Vec<CustomField>,
    pub notes: Option<String>,
    pub active: bool,
}

pub async fn insert(c: &mut PgConnection, account_id: Uuid, v: &VehicleInput) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO vehicles (id, account_id, vehicle_type, brand, model, year, name, plate, chassis, vin,
            distance_unit, fuel_kind, tank_capacity, second_fuel_kind, second_tank_capacity, ownership, owner_name,
            purchase_price, sale_price, speed_limit, custom_fields, notes, active)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)",
    )
    .bind(id)
    .bind(account_id)
    .bind(&v.vehicle_type)
    .bind(v.brand.trim())
    .bind(v.model.trim())
    .bind(v.year)
    .bind(&v.name)
    .bind(&v.plate)
    .bind(&v.chassis)
    .bind(&v.vin)
    .bind(v.distance_unit.as_str())
    .bind(v.fuel_kind.as_str())
    .bind(v.tank_capacity)
    .bind(v.second_fuel_kind.map(|f| f.as_str()))
    .bind(v.second_tank_capacity)
    .bind(&v.ownership)
    .bind(&v.owner_name)
    .bind(v.purchase_price)
    .bind(v.sale_price)
    .bind(v.speed_limit)
    .bind(Json(&v.custom_fields))
    .bind(&v.notes)
    .bind(v.active)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(c: &mut PgConnection, id: Uuid, v: &VehicleInput) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE vehicles SET vehicle_type = $2, brand = $3, model = $4, year = $5, name = $6, plate = $7,
            chassis = $8, vin = $9, distance_unit = $10, fuel_kind = $11, tank_capacity = $12,
            second_fuel_kind = $13, second_tank_capacity = $14, ownership = $15, owner_name = $16,
            purchase_price = $17, sale_price = $18, speed_limit = $19, custom_fields = $20, notes = $21,
            active = $22, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(&v.vehicle_type)
    .bind(v.brand.trim())
    .bind(v.model.trim())
    .bind(v.year)
    .bind(&v.name)
    .bind(&v.plate)
    .bind(&v.chassis)
    .bind(&v.vin)
    .bind(v.distance_unit.as_str())
    .bind(v.fuel_kind.as_str())
    .bind(v.tank_capacity)
    .bind(v.second_fuel_kind.map(|f| f.as_str()))
    .bind(v.second_tank_capacity)
    .bind(&v.ownership)
    .bind(&v.owner_name)
    .bind(v.purchase_price)
    .bind(v.sale_price)
    .bind(v.speed_limit)
    .bind(Json(&v.custom_fields))
    .bind(&v.notes)
    .bind(v.active)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn set_active(c: &mut PgConnection, id: Uuid, active: bool) -> sqlx::Result<()> {
    sqlx::query("UPDATE vehicles SET active = $2, updated_at = now() WHERE id = $1")
        .bind(id)
        .bind(active)
        .execute(c)
        .await?;
    Ok(())
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM vehicles WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Último odómetro de varios vehículos.
pub async fn last_odometers(c: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<std::collections::HashMap<Uuid, Decimal>> {
    let rows = sqlx::query_as::<_, (Uuid, Option<Decimal>)>(
        "SELECT vehicle_id, max(GREATEST(odometer, end_odometer)) FROM entries WHERE vehicle_id = ANY($1) GROUP BY vehicle_id",
    )
    .bind(ids)
    .fetch_all(c)
    .await?;
    Ok(rows.into_iter().filter_map(|(id, v)| v.map(|v| (id, v))).collect())
}

/// Último odómetro conocido de un vehículo, contando el final de las rutas.
pub async fn last_odometer(c: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Decimal>> {
    sqlx::query_scalar::<_, Option<Decimal>>(
        "SELECT max(v) FROM (
            SELECT odometer AS v FROM entries WHERE vehicle_id = $1
            UNION ALL SELECT end_odometer FROM entries WHERE vehicle_id = $1
         ) t",
    )
    .bind(id)
    .fetch_one(c)
    .await
}

/// Vehículos completos de una lista de ids.
pub async fn rows(c: &mut PgConnection, ids: &[Uuid]) -> sqlx::Result<Vec<VehicleRow>> {
    sqlx::query_as::<_, VehicleRow>(&format!(
        "SELECT {COLUMNS} FROM vehicles WHERE id = ANY($1)
         ORDER BY active DESC, lower(coalesce(name, brand || ' ' || model))"
    ))
    .bind(ids)
    .fetch_all(c)
    .await
}

pub async fn has_entries(c: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM entries WHERE vehicle_id = $1)").bind(id).fetch_one(c).await
}

pub async fn assign(c: &mut PgConnection, account_id: Uuid, member_id: Uuid, vehicle_id: Uuid) -> sqlx::Result<()> {
    sqlx::query(
        "INSERT INTO member_vehicles (member_id, vehicle_id, account_id) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
    )
    .bind(member_id)
    .bind(vehicle_id)
    .bind(account_id)
    .execute(c)
    .await?;
    Ok(())
}
