//! Perfiles y permisos: qué puede ver, registrar, editar y borrar cada miembro.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Module {
    // Registros
    Refuel,
    Expense,
    Income,
    Service,
    Route,
    Checklist,
    Reminder,
    Reading,
    Report,
    // Tipos y categorías
    Fuels,
    GasStations,
    Places,
    ExpenseTypes,
    ServiceTypes,
    IncomeTypes,
    Reasons,
    PaymentMethods,
    // Administración
    Vehicles,
    Members,
    Profiles,
    Forms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Records,
    Catalogs,
    Admin,
}

impl Module {
    pub const ALL: [Module; 21] = [
        Self::Refuel,
        Self::Expense,
        Self::Income,
        Self::Service,
        Self::Route,
        Self::Checklist,
        Self::Reminder,
        Self::Reading,
        Self::Report,
        Self::Fuels,
        Self::GasStations,
        Self::Places,
        Self::ExpenseTypes,
        Self::ServiceTypes,
        Self::IncomeTypes,
        Self::Reasons,
        Self::PaymentMethods,
        Self::Vehicles,
        Self::Members,
        Self::Profiles,
        Self::Forms,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Refuel => "refuel",
            Self::Expense => "expense",
            Self::Income => "income",
            Self::Service => "service",
            Self::Route => "route",
            Self::Checklist => "checklist",
            Self::Reminder => "reminder",
            Self::Reading => "reading",
            Self::Report => "report",
            Self::Fuels => "fuels",
            Self::GasStations => "gas_stations",
            Self::Places => "places",
            Self::ExpenseTypes => "expense_types",
            Self::ServiceTypes => "service_types",
            Self::IncomeTypes => "income_types",
            Self::Reasons => "reasons",
            Self::PaymentMethods => "payment_methods",
            Self::Vehicles => "vehicles",
            Self::Members => "members",
            Self::Profiles => "profiles",
            Self::Forms => "forms",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|m| m.as_str() == s)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Refuel => "Repostajes",
            Self::Expense => "Gastos",
            Self::Income => "Ingresos",
            Self::Service => "Servicios",
            Self::Route => "Rutas",
            Self::Checklist => "Checklists",
            Self::Reminder => "Recordatorios",
            Self::Reading => "Lecturas",
            Self::Report => "Informes",
            Self::Fuels => "Combustibles",
            Self::GasStations => "Gasolineras",
            Self::Places => "Lugares",
            Self::ExpenseTypes => "Tipos de gasto",
            Self::ServiceTypes => "Tipos de servicio",
            Self::IncomeTypes => "Tipos de ingreso",
            Self::Reasons => "Motivos",
            Self::PaymentMethods => "Métodos de pago",
            Self::Vehicles => "Vehículos",
            Self::Members => "Usuarios",
            Self::Profiles => "Perfiles",
            Self::Forms => "Formularios",
        }
    }

    pub fn group(self) -> Group {
        match self {
            Self::Refuel
            | Self::Expense
            | Self::Income
            | Self::Service
            | Self::Route
            | Self::Checklist
            | Self::Reminder
            | Self::Reading
            | Self::Report => Group::Records,
            Self::Fuels
            | Self::GasStations
            | Self::Places
            | Self::ExpenseTypes
            | Self::ServiceTypes
            | Self::IncomeTypes
            | Self::Reasons
            | Self::PaymentMethods => Group::Catalogs,
            Self::Vehicles | Self::Members | Self::Profiles | Self::Forms => Group::Admin,
        }
    }

    /// Los informes solo tienen permiso de ver.
    pub fn view_only(self) -> bool {
        self == Self::Report
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    View,
    Create,
    Edit,
    Delete,
}

impl Action {
    pub const ALL: [Action; 4] = [Self::View, Self::Create, Self::Edit, Self::Delete];
    pub fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Create => "create",
            Self::Edit => "edit",
            Self::Delete => "delete",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::View => "Ver",
            Self::Create => "Registrar",
            Self::Edit => "Editar",
            Self::Delete => "Borrar",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rights {
    #[serde(default)]
    pub view: bool,
    #[serde(default)]
    pub create: bool,
    #[serde(default)]
    pub edit: bool,
    #[serde(default)]
    pub delete: bool,
}

impl Rights {
    pub const ALL: Rights = Rights { view: true, create: true, edit: true, delete: true };
    pub const NO_DELETE: Rights = Rights { view: true, create: true, edit: true, delete: false };
    pub const NONE: Rights = Rights { view: false, create: false, edit: false, delete: false };
    pub fn has(self, action: Action) -> bool {
        match action {
            Action::View => self.view,
            Action::Create => self.create,
            Action::Edit => self.edit,
            Action::Delete => self.delete,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Permissions(pub BTreeMap<Module, Rights>);

impl Permissions {
    pub fn get(&self, module: Module) -> Rights {
        self.0.get(&module).copied().unwrap_or_default()
    }
    pub fn can(&self, module: Module, action: Action) -> bool {
        self.get(module).has(action)
    }
    pub fn set(&mut self, module: Module, rights: Rights) {
        self.0.insert(module, rights);
    }

    /// true si estos permisos incluyen todos los de `other`. Se usa para que nadie
    /// pueda dar más acceso del que tiene.
    pub fn covers(&self, other: &Permissions) -> bool {
        Module::ALL.into_iter().all(|m| {
            let (mine, theirs) = (self.get(m), other.get(m));
            Action::ALL
                .into_iter()
                .filter(|a| !m.view_only() || *a == Action::View)
                .all(|a| mine.has(a) || !theirs.has(a))
        })
    }

    pub fn full() -> Self {
        Self(Module::ALL.into_iter().map(|m| (m, Rights::ALL)).collect())
    }

    /// Gestor: todo menos administrar perfiles.
    pub fn manager() -> Self {
        let mut p = Self::full();
        p.set(Module::Profiles, Rights { view: true, ..Rights::NONE });
        p
    }

    /// Conductor: registra y edita lo suyo, sin borrar ni administrar.
    pub fn driver() -> Self {
        let mut p = Self::default();
        for m in Module::ALL {
            let rights = match m.group() {
                Group::Records if m == Module::Report => Rights::NONE,
                Group::Records | Group::Catalogs => Rights::NO_DELETE,
                Group::Admin => Rights::NONE,
            };
            p.set(m, rights);
        }
        p
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VehicleScope {
    All,
    Assigned,
}

impl VehicleScope {
    pub fn parse(s: &str) -> Self {
        if s == "assigned" {
            Self::Assigned
        } else {
            Self::All
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Assigned => "assigned",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos los vehículos",
            Self::Assigned => "Vehículos asignados",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataScope {
    All,
    Own,
}

impl DataScope {
    pub fn parse(s: &str) -> Self {
        if s == "own" {
            Self::Own
        } else {
            Self::All
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Own => "own",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "Todos los registros",
            Self::Own => "Registros propios",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driver_cannot_delete_or_admin() {
        let p = Permissions::driver();
        assert!(p.can(Module::Refuel, Action::Create));
        assert!(!p.can(Module::Refuel, Action::Delete));
        assert!(!p.can(Module::Vehicles, Action::View));
        assert!(!p.can(Module::Report, Action::View));
    }

    #[test]
    fn json_roundtrip() {
        let p = Permissions::manager();
        let json = serde_json::to_string(&p).unwrap();
        let back: Permissions = serde_json::from_str(&json).unwrap();
        assert_eq!(p, back);
        assert!(json.contains("\"gas_stations\""));
    }
}

#[cfg(test)]
mod grant_tests {
    use super::*;

    #[test]
    fn nobody_grants_more_than_they_have() {
        assert!(Permissions::full().covers(&Permissions::manager()));
        assert!(Permissions::manager().covers(&Permissions::manager()));
        assert!(Permissions::manager().covers(&Permissions::driver()));
        assert!(!Permissions::manager().covers(&Permissions::full()));
        assert!(!Permissions::driver().covers(&Permissions::manager()));
    }
}
