-- Color del vehículo: el que lo identifica en el panel. Los que ya existían quedan
-- sin color hasta que alguien lo elija.

ALTER TABLE vehicles ADD COLUMN color text CHECK (color ~ '^#[0-9a-f]{6}$');
