-- Menos tipos de vehículo: bus pasa a camión; furgoneta/camioneta y pickup pasan
-- a carro; generador, embarcación y avión ya no existen y quedan como «otro».
--
-- La seguridad por filas es forzada también para el dueño de la tabla y aquí no
-- hay cuenta activa: sin levantarla un momento, el UPDATE no vería ninguna fila.
-- La auditoría se omite porque no es un cambio hecho por un usuario.
ALTER TABLE vehicles NO FORCE ROW LEVEL SECURITY;
ALTER TABLE vehicles DISABLE TRIGGER audit_vehicles;

UPDATE vehicles
SET vehicle_type = CASE
        WHEN vehicle_type = 'bus' THEN 'truck'
        WHEN vehicle_type IN ('van', 'pickup') THEN 'car'
        ELSE 'other'
    END
WHERE vehicle_type IN ('bus', 'van', 'pickup', 'generator', 'boat', 'airplane');

ALTER TABLE vehicles ENABLE TRIGGER audit_vehicles;
ALTER TABLE vehicles FORCE ROW LEVEL SECURITY;
