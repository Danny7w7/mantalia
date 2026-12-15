-- Mantalia: esquema inicial.
-- Todas las tablas de datos de una cuenta llevan account_id y quedan protegidas
-- con Row Level Security: la aplicación indica la cuenta activa en cada
-- transacción con set_config('app.account_id', ...).

CREATE FUNCTION app_account_id() RETURNS uuid LANGUAGE sql STABLE AS $$
  SELECT NULLIF(current_setting('app.account_id', true), '')::uuid
$$;

CREATE FUNCTION app_user_id() RETURNS uuid LANGUAGE sql STABLE AS $$
  SELECT NULLIF(current_setting('app.user_id', true), '')::uuid
$$;

-- ---------------------------------------------------------------------------
-- Identidad global
-- ---------------------------------------------------------------------------

CREATE TABLE countries (
    code             char(2) PRIMARY KEY,
    name             text NOT NULL,
    currency_code    char(3) NOT NULL,
    timezone         text NOT NULL,
    distance_unit    text NOT NULL,
    volume_unit      text NOT NULL,
    consumption_unit text NOT NULL,
    date_format      text NOT NULL
);

CREATE TABLE users (
    id            uuid PRIMARY KEY,
    email         text NOT NULL,
    password_hash text,
    name          text NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_key ON users (lower(email));

CREATE TABLE accounts (
    id                        uuid PRIMARY KEY,
    name                      text NOT NULL,
    country_code              char(2) NOT NULL REFERENCES countries,
    currency_code             char(3) NOT NULL,
    timezone                  text NOT NULL,
    volume_unit               text NOT NULL DEFAULT 'l'
        CHECK (volume_unit IN ('l', 'gal_us', 'gal_imp')),
    gas_unit                  text NOT NULL DEFAULT 'kg'
        CHECK (gas_unit IN ('kg', 'm3', 'gge')),
    consumption_unit          text NOT NULL DEFAULT 'km_l',
    average_display           text NOT NULL DEFAULT 'cycle_start'
        CHECK (average_display IN ('cycle_start', 'cycle_end')),
    reminder_advance_distance integer NOT NULL DEFAULT 150 CHECK (reminder_advance_distance >= 0),
    reminder_advance_days     integer NOT NULL DEFAULT 3 CHECK (reminder_advance_days >= 0),
    date_format               text NOT NULL DEFAULT 'dd/mm/yyyy'
        CHECK (date_format IN ('dd/mm/yyyy', 'mm/dd/yyyy', 'yyyy-mm-dd')),
    number_format             text NOT NULL DEFAULT 'dot_comma'
        CHECK (number_format IN ('dot_comma', 'comma_dot', 'space_comma')),
    currency_display          text NOT NULL DEFAULT 'code_after'
        CHECK (currency_display IN ('code_after', 'symbol_before', 'code_before')),
    show_money_decimals       boolean NOT NULL DEFAULT false,
    three_decimal_volume      boolean NOT NULL DEFAULT false,
    storage_quota_bytes       bigint NOT NULL DEFAULT 262144000,
    onboarding_dismissed      boolean NOT NULL DEFAULT false,
    created_at                timestamptz NOT NULL DEFAULT now(),
    updated_at                timestamptz NOT NULL DEFAULT now()
);

CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    account_id uuid REFERENCES accounts ON DELETE SET NULL,
    -- Vehículo elegido arriba en la pantalla; NULL = todos los vehículos.
    vehicle_id uuid,
    created_at timestamptz NOT NULL DEFAULT now(),
    expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions (user_id);

-- Tokens de un solo uso: restablecer contraseña e invitaciones.
CREATE TABLE user_tokens (
    token_hash bytea PRIMARY KEY,
    user_id    uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    purpose    text NOT NULL CHECK (purpose IN ('reset_password', 'invitation')),
    expires_at timestamptz NOT NULL,
    used_at    timestamptz,
    created_at timestamptz NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Perfiles, miembros y permisos
-- ---------------------------------------------------------------------------

CREATE TABLE profiles (
    id            uuid PRIMARY KEY,
    account_id    uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    system_key    text CHECK (system_key IN ('admin', 'manager', 'driver')),
    name          text NOT NULL,
    vehicle_scope text NOT NULL CHECK (vehicle_scope IN ('all', 'assigned')),
    data_scope    text NOT NULL CHECK (data_scope IN ('all', 'own')),
    permissions   jsonb NOT NULL,
    created_at    timestamptz NOT NULL DEFAULT now(),
    updated_at    timestamptz NOT NULL DEFAULT now(),
    UNIQUE (account_id, system_key)
);

CREATE TABLE members (
    id                 uuid PRIMARY KEY,
    account_id         uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    user_id            uuid REFERENCES users ON DELETE SET NULL,
    profile_id         uuid NOT NULL REFERENCES profiles,
    is_owner           boolean NOT NULL DEFAULT false,
    name               text NOT NULL,
    email              text,
    phone              text,
    license_number     text,
    license_category   text,
    license_expires_on date,
    active             boolean NOT NULL DEFAULT true,
    created_at         timestamptz NOT NULL DEFAULT now(),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    UNIQUE (account_id, user_id)
);
CREATE UNIQUE INDEX members_account_email_key ON members (account_id, lower(email)) WHERE email IS NOT NULL;

-- ---------------------------------------------------------------------------
-- Listas editables (combustibles, gasolineras, lugares, tipos, motivos, pagos)
-- ---------------------------------------------------------------------------

CREATE TABLE catalog_items (
    id               uuid PRIMARY KEY,
    account_id       uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    kind             text NOT NULL CHECK (kind IN (
                         'fuel', 'gas_station', 'place', 'expense_type', 'service_type',
                         'income_type', 'reason', 'payment_method')),
    name             text NOT NULL,
    address          text,
    fuel_kind        text CHECK (fuel_kind IN ('liquid', 'lpg', 'cng', 'electric')),
    separate_average boolean NOT NULL DEFAULT false,
    system_key       text,
    active           boolean NOT NULL DEFAULT true,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (kind <> 'fuel' OR fuel_kind IS NOT NULL)
);
CREATE UNIQUE INDEX catalog_items_name_key ON catalog_items (account_id, kind, lower(name));

-- ---------------------------------------------------------------------------
-- Vehículos
-- ---------------------------------------------------------------------------

CREATE TABLE vehicles (
    id                   uuid PRIMARY KEY,
    account_id           uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    vehicle_type         text NOT NULL,
    brand                text NOT NULL,
    model                text NOT NULL,
    year                 integer CHECK (year BETWEEN 1885 AND 2100),
    name                 text,
    plate                text,
    chassis              text,
    vin                  text,
    distance_unit        text NOT NULL DEFAULT 'km' CHECK (distance_unit IN ('km', 'mi', 'h')),
    fuel_kind            text NOT NULL DEFAULT 'liquid' CHECK (fuel_kind IN ('liquid', 'lpg', 'cng', 'electric')),
    tank_capacity        numeric(12, 3),
    second_fuel_kind     text CHECK (second_fuel_kind IN ('liquid', 'lpg', 'cng', 'electric')),
    second_tank_capacity numeric(12, 3),
    ownership            text NOT NULL DEFAULT 'own'
        CHECK (ownership IN ('own', 'partner', 'third_party', 'rented', 'leased', 'financed')),
    owner_name           text,
    purchase_price       numeric(18, 4),
    sale_price           numeric(18, 4),
    speed_limit          integer,
    custom_fields        jsonb NOT NULL DEFAULT '[]',
    notes                text,
    active               boolean NOT NULL DEFAULT true,
    created_at           timestamptz NOT NULL DEFAULT now(),
    updated_at           timestamptz NOT NULL DEFAULT now(),
    CHECK (second_fuel_kind IS NULL OR second_fuel_kind <> fuel_kind)
);
CREATE INDEX vehicles_account_idx ON vehicles (account_id);

CREATE TABLE member_vehicles (
    member_id  uuid NOT NULL REFERENCES members ON DELETE CASCADE,
    vehicle_id uuid NOT NULL REFERENCES vehicles ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    PRIMARY KEY (member_id, vehicle_id)
);

-- ---------------------------------------------------------------------------
-- Formularios de checklist
-- ---------------------------------------------------------------------------

CREATE TABLE checklist_forms (
    id          uuid PRIMARY KEY,
    account_id  uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    title       text NOT NULL,
    description text,
    questions   jsonb NOT NULL,
    active      boolean NOT NULL DEFAULT true,
    created_at  timestamptz NOT NULL DEFAULT now(),
    updated_at  timestamptz NOT NULL DEFAULT now()
);

-- ---------------------------------------------------------------------------
-- Registros: repostaje, gasto, servicio, ingreso, lectura, ruta y checklist.
-- Una sola tabla con los datos comunes y columnas propias de cada tipo.
-- ---------------------------------------------------------------------------

CREATE TABLE entries (
    id                  uuid PRIMARY KEY,
    account_id          uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    vehicle_id          uuid NOT NULL REFERENCES vehicles ON DELETE CASCADE,
    kind                text NOT NULL CHECK (kind IN (
                            'refuel', 'expense', 'service', 'income', 'reading', 'route', 'checklist')),
    occurred_at         timestamptz NOT NULL,
    odometer            numeric(12, 1),
    title               text,
    amount              numeric(18, 4) NOT NULL DEFAULT 0,
    discount            numeric(18, 4) NOT NULL DEFAULT 0 CHECK (discount >= 0),
    member_id           uuid REFERENCES members ON DELETE SET NULL,
    place_id            uuid REFERENCES catalog_items,
    reason_id           uuid REFERENCES catalog_items,
    payment_method_id   uuid REFERENCES catalog_items,
    income_type_id      uuid REFERENCES catalog_items,
    notes               text,
    missed_previous     boolean NOT NULL DEFAULT false,
    installments_count  integer CHECK (installments_count BETWEEN 1 AND 99),
    installment_first   date,
    installment_period  text CHECK (installment_period IN ('monthly', 'biweekly', 'weekly')),
    -- Rutas
    ended_at            timestamptz,
    end_odometer        numeric(12, 1),
    origin_id           uuid REFERENCES catalog_items,
    destination_id      uuid REFERENCES catalog_items,
    rate_per_distance   numeric(18, 4),
    is_freight          boolean NOT NULL DEFAULT false,
    cargo_type          text,
    contractor          text,
    cargo_quantity      numeric(14, 3),
    cargo_unit          text,
    cargo_weight_kg     numeric(14, 3),
    cargo_volume_m3     numeric(14, 3),
    -- Checklist
    form_id             uuid REFERENCES checklist_forms ON DELETE SET NULL,
    form_snapshot       jsonb,
    answers             jsonb,
    created_by          uuid REFERENCES members ON DELETE SET NULL,
    created_at          timestamptz NOT NULL DEFAULT now(),
    updated_at          timestamptz NOT NULL DEFAULT now(),
    CHECK (kind <> 'route' OR end_odometer IS NULL OR end_odometer >= odometer)
);
CREATE INDEX entries_vehicle_time_idx ON entries (vehicle_id, occurred_at);
CREATE INDEX entries_account_time_idx ON entries (account_id, occurred_at);

-- Tipos de gasto o de servicio de un registro, cada uno con su valor.
CREATE TABLE entry_items (
    id         uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    entry_id   uuid NOT NULL REFERENCES entries ON DELETE CASCADE,
    type_id    uuid NOT NULL REFERENCES catalog_items,
    amount     numeric(18, 4) NOT NULL CHECK (amount >= 0),
    position   integer NOT NULL DEFAULT 0
);
CREATE INDEX entry_items_entry_idx ON entry_items (entry_id);

-- Combustibles de un repostaje (uno por depósito).
CREATE TABLE refuel_lines (
    id                 uuid PRIMARY KEY,
    account_id         uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    entry_id           uuid NOT NULL REFERENCES entries ON DELETE CASCADE,
    fuel_id            uuid NOT NULL REFERENCES catalog_items,
    tank               smallint NOT NULL DEFAULT 1 CHECK (tank IN (1, 2)),
    unit_price         numeric(18, 4) NOT NULL CHECK (unit_price >= 0),
    total              numeric(18, 4) NOT NULL CHECK (total >= 0),
    quantity           numeric(14, 4) NOT NULL CHECK (quantity > 0),
    quantity_unit      text NOT NULL CHECK (quantity_unit IN ('l', 'gal_us', 'gal_imp', 'kg', 'm3', 'gge', 'kwh')),
    full_tank          boolean NOT NULL DEFAULT true,
    battery_start_pct  numeric(5, 2),
    battery_end_pct    numeric(5, 2),
    duration_minutes   integer,
    UNIQUE (entry_id, tank)
);

-- Paradas intermedias de una ruta.
CREATE TABLE route_stops (
    id         uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    entry_id   uuid NOT NULL REFERENCES entries ON DELETE CASCADE,
    place_id   uuid REFERENCES catalog_items,
    odometer   numeric(12, 1),
    arrived_at timestamptz,
    position   integer NOT NULL DEFAULT 0
);

-- Cuotas: cuando un registro se paga en cuotas, cada una cuenta en su fecha.
CREATE TABLE entry_installments (
    entry_id   uuid NOT NULL REFERENCES entries ON DELETE CASCADE,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    number     integer NOT NULL,
    due_date   date NOT NULL,
    amount     numeric(18, 4) NOT NULL,
    PRIMARY KEY (entry_id, number)
);

CREATE TABLE attachments (
    id           uuid PRIMARY KEY,
    account_id   uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    entry_id     uuid NOT NULL REFERENCES entries ON DELETE CASCADE,
    file_name    text NOT NULL,
    content_type text NOT NULL,
    size_bytes   bigint NOT NULL,
    storage_key  text NOT NULL,
    created_by   uuid REFERENCES members ON DELETE SET NULL,
    created_at   timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX attachments_entry_idx ON attachments (entry_id);

-- ---------------------------------------------------------------------------
-- Recordatorios
-- ---------------------------------------------------------------------------

CREATE TABLE reminders (
    id               uuid PRIMARY KEY,
    account_id       uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    vehicle_id       uuid NOT NULL REFERENCES vehicles ON DELETE CASCADE,
    target_kind      text NOT NULL CHECK (target_kind IN ('expense', 'service')),
    type_id          uuid NOT NULL REFERENCES catalog_items,
    repeat           boolean NOT NULL DEFAULT false,
    due_odometer     numeric(12, 1),
    due_date         date,
    repeat_distance  numeric(12, 1),
    repeat_every     integer,
    repeat_unit      text CHECK (repeat_unit IN ('day', 'week', 'month', 'year')),
    notes            text,
    completed_at     timestamptz,
    last_notified_at timestamptz,
    created_by       uuid REFERENCES members ON DELETE SET NULL,
    created_at       timestamptz NOT NULL DEFAULT now(),
    updated_at       timestamptz NOT NULL DEFAULT now(),
    CHECK (due_odometer IS NOT NULL OR due_date IS NOT NULL)
);
CREATE INDEX reminders_vehicle_idx ON reminders (vehicle_id);

-- ---------------------------------------------------------------------------
-- Auditoría: quién creó, cambió o borró cada dato.
-- ---------------------------------------------------------------------------

CREATE TABLE audit_log (
    id         bigserial PRIMARY KEY,
    account_id uuid,
    user_id    uuid,
    table_name text NOT NULL,
    row_id     uuid,
    action     text NOT NULL,
    old_data   jsonb,
    new_data   jsonb,
    created_at timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX audit_log_account_idx ON audit_log (account_id, created_at);

CREATE FUNCTION audit_row() RETURNS trigger LANGUAGE plpgsql AS $$
BEGIN
    IF TG_OP = 'DELETE' THEN
        INSERT INTO audit_log (account_id, user_id, table_name, row_id, action, old_data)
        VALUES (OLD.account_id, app_user_id(), TG_TABLE_NAME, OLD.id, TG_OP, to_jsonb(OLD));
    ELSIF TG_OP = 'UPDATE' THEN
        INSERT INTO audit_log (account_id, user_id, table_name, row_id, action, old_data, new_data)
        VALUES (NEW.account_id, app_user_id(), TG_TABLE_NAME, NEW.id, TG_OP, to_jsonb(OLD), to_jsonb(NEW));
    ELSE
        INSERT INTO audit_log (account_id, user_id, table_name, row_id, action, new_data)
        VALUES (NEW.account_id, app_user_id(), TG_TABLE_NAME, NEW.id, TG_OP, to_jsonb(NEW));
    END IF;
    RETURN NULL;
END
$$;

CREATE TRIGGER audit_vehicles AFTER INSERT OR UPDATE OR DELETE ON vehicles
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_entries AFTER INSERT OR UPDATE OR DELETE ON entries
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_reminders AFTER INSERT OR UPDATE OR DELETE ON reminders
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_members AFTER INSERT OR UPDATE OR DELETE ON members
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_profiles AFTER INSERT OR UPDATE OR DELETE ON profiles
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_catalog_items AFTER INSERT OR UPDATE OR DELETE ON catalog_items
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_checklist_forms AFTER INSERT OR UPDATE OR DELETE ON checklist_forms
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_attachments AFTER INSERT OR UPDATE OR DELETE ON attachments
    FOR EACH ROW EXECUTE FUNCTION audit_row();

-- ---------------------------------------------------------------------------
-- Row Level Security: una cuenta nunca ve las filas de otra.
-- ---------------------------------------------------------------------------

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY[
        'profiles', 'catalog_items', 'vehicles', 'member_vehicles', 'checklist_forms',
        'entries', 'entry_items', 'refuel_lines', 'route_stops', 'entry_installments',
        'attachments', 'reminders'
    ] LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY account_isolation ON %I USING (account_id = app_account_id()) WITH CHECK (account_id = app_account_id())',
            t);
    END LOOP;
END
$$;

-- Los miembros también se ven desde la sesión del propio usuario (para listar sus cuentas).
ALTER TABLE members ENABLE ROW LEVEL SECURITY;
ALTER TABLE members FORCE ROW LEVEL SECURITY;
CREATE POLICY account_isolation ON members
    USING (account_id = app_account_id() OR user_id = app_user_id())
    WITH CHECK (account_id = app_account_id());
