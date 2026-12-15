-- Datos del panel de operación: contratos con los conductores y documentos de
-- los vehículos. Los pagos, mantenimientos y gastos siguen siendo registros
-- (entries), así que también cuentan en el histórico y en los informes.

CREATE TABLE contracts (
    id                 uuid PRIMARY KEY,
    account_id         uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    vehicle_id         uuid NOT NULL REFERENCES vehicles ON DELETE CASCADE,
    -- Un miembro con contratos no se borra, se desactiva: la deuda es suya.
    driver_id          uuid NOT NULL REFERENCES members,
    kind               text NOT NULL CHECK (kind IN ('daily_rental', 'rent_to_own', 'lease')),
    frequency          text NOT NULL CHECK (frequency IN ('daily', 'weekly', 'biweekly', 'monthly')),
    starts_on          date NOT NULL,
    ends_on            date,
    -- Último día que se cobra; NULL mientras siga abierto.
    closed_on          date,
    total_installments integer CHECK (total_installments > 0),
    rates              jsonb NOT NULL,
    exceptions         jsonb NOT NULL DEFAULT '[]',
    created_by         uuid REFERENCES members ON DELETE SET NULL,
    created_at         timestamptz NOT NULL DEFAULT now(),
    updated_at         timestamptz NOT NULL DEFAULT now(),
    CHECK (kind <> 'daily_rental' OR frequency = 'daily'),
    CHECK (kind <> 'rent_to_own' OR total_installments IS NOT NULL)
);
CREATE INDEX contracts_account_idx ON contracts (account_id);
CREATE INDEX contracts_driver_idx ON contracts (driver_id);
CREATE UNIQUE INDEX contracts_open_key ON contracts (vehicle_id) WHERE closed_on IS NULL;

CREATE TABLE vehicle_documents (
    id         uuid PRIMARY KEY,
    account_id uuid NOT NULL REFERENCES accounts ON DELETE CASCADE,
    vehicle_id uuid NOT NULL REFERENCES vehicles ON DELETE CASCADE,
    type       text NOT NULL CHECK (type IN ('soat', 'technical_inspection', 'insurance', 'operation_card')),
    number     text NOT NULL DEFAULT '',
    issuer     text NOT NULL DEFAULT '',
    issued_on  date NOT NULL,
    expires_on date NOT NULL,
    -- Gasto con lo que costó; el valor vive solo ahí.
    entry_id   uuid REFERENCES entries ON DELETE SET NULL,
    created_by uuid REFERENCES members ON DELETE SET NULL,
    created_at timestamptz NOT NULL DEFAULT now(),
    CHECK (expires_on >= issued_on)
);
CREATE INDEX vehicle_documents_vehicle_idx ON vehicle_documents (vehicle_id);
CREATE INDEX vehicle_documents_entry_idx ON vehicle_documents (entry_id);

-- Pagos de los conductores: son ingresos que pueden cubrir un contrato.
ALTER TABLE entries ADD COLUMN contract_id uuid REFERENCES contracts ON DELETE SET NULL;
ALTER TABLE entries ADD COLUMN is_deposit boolean NOT NULL DEFAULT false;
ALTER TABLE entries ADD COLUMN reference text;
CREATE INDEX entries_contract_idx ON entries (contract_id);

-- La nota de la visita va en el registro; esta es la de un servicio en particular.
ALTER TABLE entry_items ADD COLUMN notes text;

-- Punto de partida de un mantenimiento mientras no haya un servicio registrado.
ALTER TABLE reminders ADD COLUMN baseline_odometer numeric(12, 1);
ALTER TABLE reminders ADD COLUMN baseline_date date;

ALTER TABLE members ADD COLUMN document_id text;

CREATE TRIGGER audit_contracts AFTER INSERT OR UPDATE OR DELETE ON contracts
    FOR EACH ROW EXECUTE FUNCTION audit_row();
CREATE TRIGGER audit_vehicle_documents AFTER INSERT OR UPDATE OR DELETE ON vehicle_documents
    FOR EACH ROW EXECUTE FUNCTION audit_row();

DO $$
DECLARE
    t text;
BEGIN
    FOREACH t IN ARRAY ARRAY['contracts', 'vehicle_documents'] LOOP
        EXECUTE format('ALTER TABLE %I ENABLE ROW LEVEL SECURITY', t);
        EXECUTE format('ALTER TABLE %I FORCE ROW LEVEL SECURITY', t);
        EXECUTE format(
            'CREATE POLICY account_isolation ON %I USING (account_id = app_account_id()) WITH CHECK (account_id = app_account_id())',
            t);
    END LOOP;
END
$$;
