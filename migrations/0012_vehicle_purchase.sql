-- «Compra del vehículo»: el tipo de gasto que los informes reconocen para no sumar a
-- los costos un vehículo que sigue siendo de la cuenta. Si ya lo habían creado a mano,
-- se aprovecha. Como no es un cambio de nadie, no va al historial.
ALTER TABLE catalog_items NO FORCE ROW LEVEL SECURITY;
ALTER TABLE catalog_items DISABLE TRIGGER audit_catalog_items;

UPDATE catalog_items SET system_key = 'vehicle_purchase'
WHERE kind = 'expense_type' AND lower(name) = 'compra del vehículo';

INSERT INTO catalog_items (id, account_id, kind, name, system_key)
SELECT gen_random_uuid(), a.id, 'expense_type', 'Compra del vehículo', 'vehicle_purchase'
FROM accounts a
WHERE NOT EXISTS (
    SELECT 1 FROM catalog_items c WHERE c.account_id = a.id AND c.system_key = 'vehicle_purchase'
);

ALTER TABLE catalog_items ENABLE TRIGGER audit_catalog_items;
ALTER TABLE catalog_items FORCE ROW LEVEL SECURITY;
