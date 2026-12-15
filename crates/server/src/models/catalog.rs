//! Listas editables de cada cuenta.

use mantalia_core::permissions::Module;
use mantalia_core::units::FuelKind;
use sqlx::{FromRow, PgConnection};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CatalogKind {
    Fuel,
    GasStation,
    Place,
    ExpenseType,
    ServiceType,
    IncomeType,
    Reason,
    PaymentMethod,
}

impl CatalogKind {
    pub const ALL: [CatalogKind; 8] = [
        Self::Fuel,
        Self::GasStation,
        Self::Place,
        Self::ServiceType,
        Self::ExpenseType,
        Self::IncomeType,
        Self::Reason,
        Self::PaymentMethod,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Fuel => "fuel",
            Self::GasStation => "gas_station",
            Self::Place => "place",
            Self::ExpenseType => "expense_type",
            Self::ServiceType => "service_type",
            Self::IncomeType => "income_type",
            Self::Reason => "reason",
            Self::PaymentMethod => "payment_method",
        }
    }

    pub fn slug(self) -> &'static str {
        match self {
            Self::Fuel => "fuels",
            Self::GasStation => "gas-stations",
            Self::Place => "places",
            Self::ExpenseType => "expense-types",
            Self::ServiceType => "service-types",
            Self::IncomeType => "income-types",
            Self::Reason => "reasons",
            Self::PaymentMethod => "payment-methods",
        }
    }

    pub fn from_slug(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.slug() == s)
    }

    pub fn plural(self) -> &'static str {
        match self {
            Self::Fuel => "Combustibles",
            Self::GasStation => "Gasolineras",
            Self::Place => "Lugares",
            Self::ExpenseType => "Tipos de gasto",
            Self::ServiceType => "Tipos de servicio",
            Self::IncomeType => "Tipos de ingreso",
            Self::Reason => "Motivos",
            Self::PaymentMethod => "Métodos de pago",
        }
    }

    /// Frase para mensajes: "el combustible", "la gasolinera"…
    pub fn with_article(self) -> &'static str {
        match self {
            Self::Fuel => "el combustible",
            Self::GasStation => "la gasolinera",
            Self::Place => "el lugar",
            Self::ExpenseType => "el tipo de gasto",
            Self::ServiceType => "el tipo de servicio",
            Self::IncomeType => "el tipo de ingreso",
            Self::Reason => "el motivo",
            Self::PaymentMethod => "el método de pago",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Fuel => "Los combustibles que aparecen al registrar un repostaje o una recarga.",
            Self::GasStation => "Estaciones donde repostas. Sirven para comparar precios y rendimiento.",
            Self::Place => "Talleres, clientes, bodegas y otros lugares para gastos, servicios y rutas.",
            Self::ExpenseType => "Categorías de gasto: seguros, impuestos, peajes, multas…",
            Self::ServiceType => "Trabajos de mantenimiento: cambio de aceite, frenos, neumáticos…",
            Self::IncomeType => "De dónde viene el dinero: alquiler, fletes, aplicaciones, reembolsos…",
            Self::Reason => "Para qué se usó el vehículo: trabajo, personal…",
            Self::PaymentMethod => "Cómo se pagó: efectivo, tarjeta, transferencia…",
        }
    }

    pub fn module(self) -> Module {
        match self {
            Self::Fuel => Module::Fuels,
            Self::GasStation => Module::GasStations,
            Self::Place => Module::Places,
            Self::ExpenseType => Module::ExpenseTypes,
            Self::ServiceType => Module::ServiceTypes,
            Self::IncomeType => Module::IncomeTypes,
            Self::Reason => Module::Reasons,
            Self::PaymentMethod => Module::PaymentMethods,
        }
    }

    pub fn has_address(self) -> bool {
        matches!(self, Self::GasStation | Self::Place)
    }

    pub fn is_fuel(self) -> bool {
        self == Self::Fuel
    }
}

#[derive(Debug, Clone, FromRow)]
pub struct CatalogItem {
    pub id: Uuid,
    pub kind: String,
    pub name: String,
    pub address: Option<String>,
    pub fuel_kind: Option<String>,
    pub separate_average: bool,
    pub system_key: Option<String>,
    pub active: bool,
}

impl CatalogItem {
    pub fn fuel(&self) -> FuelKind {
        self.fuel_kind.as_deref().and_then(FuelKind::parse).unwrap_or(FuelKind::Liquid)
    }
    pub fn fuel_label(&self) -> &'static str {
        self.fuel().short_name()
    }
    pub fn address_text(&self) -> &str {
        self.address.as_deref().unwrap_or("")
    }
}

const COLUMNS: &str = "id, kind, name, address, fuel_kind, separate_average, system_key, active";

pub async fn list(c: &mut PgConnection, kind: CatalogKind, only_active: bool) -> sqlx::Result<Vec<CatalogItem>> {
    sqlx::query_as::<_, CatalogItem>(&format!(
        "SELECT {COLUMNS} FROM catalog_items WHERE kind = $1 AND ($2 = false OR active) ORDER BY lower(name)"
    ))
    .bind(kind.as_str())
    .bind(only_active)
    .fetch_all(c)
    .await
}

pub async fn all(c: &mut PgConnection) -> sqlx::Result<Vec<CatalogItem>> {
    sqlx::query_as::<_, CatalogItem>(&format!("SELECT {COLUMNS} FROM catalog_items ORDER BY lower(name)"))
        .fetch_all(c)
        .await
}

pub async fn get(c: &mut PgConnection, id: Uuid) -> sqlx::Result<CatalogItem> {
    sqlx::query_as::<_, CatalogItem>(&format!("SELECT {COLUMNS} FROM catalog_items WHERE id = $1"))
        .bind(id)
        .fetch_one(c)
        .await
}

/// Combustible sugerido para un vehículo nuevo: el primero de su tipo que no
/// se promedia aparte (los id v7 conservan el orden de creación).
pub async fn default_fuel(c: &mut PgConnection, kind: FuelKind) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM catalog_items WHERE kind = $1 AND fuel_kind = $2 AND active ORDER BY separate_average, id LIMIT 1",
    )
    .bind(CatalogKind::Fuel.as_str())
    .bind(kind.as_str())
    .fetch_optional(c)
    .await
}

pub struct NewItem<'a> {
    pub kind: CatalogKind,
    pub name: &'a str,
    pub address: Option<&'a str>,
    pub fuel_kind: Option<FuelKind>,
    pub separate_average: bool,
    pub system_key: Option<&'a str>,
}

pub async fn insert(c: &mut PgConnection, account_id: Uuid, item: NewItem<'_>) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO catalog_items (id, account_id, kind, name, address, fuel_kind, separate_average, system_key)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
    )
    .bind(id)
    .bind(account_id)
    .bind(item.kind.as_str())
    .bind(item.name.trim())
    .bind(item.address)
    .bind(item.fuel_kind.map(|f| f.as_str()))
    .bind(item.separate_average)
    .bind(item.system_key)
    .execute(c)
    .await?;
    Ok(id)
}

pub async fn update(
    c: &mut PgConnection,
    id: Uuid,
    name: &str,
    address: Option<&str>,
    fuel_kind: Option<FuelKind>,
    separate_average: bool,
    active: bool,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE catalog_items SET name = $2, address = $3, fuel_kind = COALESCE($4, fuel_kind),
                separate_average = $5, active = $6, updated_at = now()
         WHERE id = $1",
    )
    .bind(id)
    .bind(name.trim())
    .bind(address)
    .bind(fuel_kind.map(|f| f.as_str()))
    .bind(separate_average)
    .bind(active)
    .execute(c)
    .await?;
    Ok(())
}

pub async fn delete(c: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("DELETE FROM catalog_items WHERE id = $1").bind(id).execute(c).await?;
    Ok(())
}

/// Busca por nombre o lo crea (para "agregar nuevo" desde un formulario).
pub async fn find_or_create(c: &mut PgConnection, account_id: Uuid, kind: CatalogKind, name: &str) -> sqlx::Result<Uuid> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM catalog_items WHERE kind = $1 AND lower(name) = lower($2)",
    )
    .bind(kind.as_str())
    .bind(name.trim())
    .fetch_optional(&mut *c)
    .await?
    {
        return Ok(id);
    }
    insert(
        c,
        account_id,
        NewItem {
            kind,
            name,
            address: None,
            fuel_kind: kind.is_fuel().then_some(FuelKind::Liquid),
            separate_average: false,
            system_key: None,
        },
    )
    .await
}

/// Valores iniciales de una cuenta nueva, con documentos típicos del país.
pub async fn seed(c: &mut PgConnection, account_id: Uuid, country: &str) -> sqlx::Result<()> {
    let fuels: &[(&str, FuelKind, bool)] = &[
        ("Gasolina", FuelKind::Liquid, false),
        ("Gasolina premium", FuelKind::Liquid, false),
        ("Diésel", FuelKind::Liquid, false),
        ("Diésel premium", FuelKind::Liquid, false),
        ("Etanol", FuelKind::Liquid, false),
        ("GLP", FuelKind::Lpg, false),
        ("GNC", FuelKind::Cng, false),
        ("Eléctrico (carga lenta)", FuelKind::Electric, false),
        ("Eléctrico (carga rápida)", FuelKind::Electric, false),
        ("AdBlue", FuelKind::Liquid, true),
    ];
    for (name, kind, separate) in fuels {
        insert(
            c,
            account_id,
            NewItem {
                kind: CatalogKind::Fuel,
                name,
                address: None,
                fuel_kind: Some(*kind),
                separate_average: *separate,
                system_key: None,
            },
        )
        .await?;
    }

    let services: &[(&str, Option<&str>)] = &[
        ("Cambio de aceite", Some("oil_change")),
        ("Filtro de aceite", None),
        ("Filtro de aire", None),
        ("Filtro de combustible", None),
        ("Aire acondicionado", None),
        ("Batería", None),
        ("Líquido de frenos", None),
        ("Pastillas de freno", None),
        ("Suspensión / amortiguadores", None),
        ("Luces", None),
        ("Neumáticos nuevos", None),
        ("Neumáticos - presión", None),
        ("Neumáticos - rotación", Some("tire_rotation")),
        ("Neumáticos - alineación y balanceo", None),
        ("Mantenimiento programado", Some("scheduled_maintenance")),
        ("Mano de obra", None),
        ("Correas", None),
        ("Lavado", None),
    ];
    for (name, key) in services {
        insert(
            c,
            account_id,
            NewItem { kind: CatalogKind::ServiceType, name, address: None, fuel_kind: None, separate_average: false, system_key: *key },
        )
        .await?;
    }

    let mut expenses: Vec<(&str, Option<&str>)> = vec![
        ("Financiación", None),
        ("Multa", None),
        ("Estacionamiento", None),
        ("Registro / matrícula", Some("registration")),
        ("Impuestos", Some("taxes")),
        ("Reembolso", None),
        ("Peajes", None),
        ("Seguro", Some("insurance")),
        ("Alquiler del vehículo", None),
        ("GPS / rastreo", None),
    ];
    let country_docs: &[&str] = match country {
        "CO" => &["SOAT", "Revisión técnico-mecánica"],
        "PE" => &["SOAT", "Revisión técnica"],
        "BO" => &["SOAT", "Inspección técnica"],
        "ES" => &["ITV"],
        "MX" => &["Verificación vehicular", "Tenencia"],
        "AR" => &["VTV", "Patente"],
        "CL" => &["Permiso de circulación", "Revisión técnica", "SOAP"],
        "EC" => &["Matrícula", "SPPAT"],
        "UY" => &["Patente", "SOA"],
        "PY" => &["Habilitación", "SOAPA"],
        "VE" => &["RCV"],
        "CR" => &["Marchamo", "RTV"],
        "PA" => &["Revisado vehicular", "Placa"],
        "GT" | "HN" | "SV" | "NI" => &["Calcomanía / tarjeta de circulación"],
        "DO" => &["Marbete"],
        "BR" => &["IPVA", "Licenciamiento"],
        "PT" => &["IUC", "Inspeção"],
        "US" => &["Inspección"],
        _ => &[],
    };
    for doc in country_docs {
        expenses.push((doc, Some("country_doc")));
    }
    for (name, key) in expenses {
        insert(
            c,
            account_id,
            NewItem { kind: CatalogKind::ExpenseType, name, address: None, fuel_kind: None, separate_average: false, system_key: key },
        )
        .await?;
    }

    for name in [
        "Alquiler",
        "Flete",
        "Aplicación de transporte",
        "Viaje compartido",
        "Reembolso",
        "Venta del vehículo",
    ] {
        insert(
            c,
            account_id,
            NewItem { kind: CatalogKind::IncomeType, name, address: None, fuel_kind: None, separate_average: false, system_key: None },
        )
        .await?;
    }
    for name in ["Trabajo", "Personal"] {
        insert(
            c,
            account_id,
            NewItem { kind: CatalogKind::Reason, name, address: None, fuel_kind: None, separate_average: false, system_key: None },
        )
        .await?;
    }
    for name in ["Efectivo", "Tarjeta de crédito", "Tarjeta de débito", "Transferencia"] {
        insert(
            c,
            account_id,
            NewItem {
                kind: CatalogKind::PaymentMethod,
                name,
                address: None,
                fuel_kind: None,
                separate_average: false,
                system_key: None,
            },
        )
        .await?;
    }
    Ok(())
}
