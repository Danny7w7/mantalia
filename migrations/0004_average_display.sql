-- Al llenar el tanque se espera ver de una vez el consumo del tramo que termina:
-- por defecto, el consumo se muestra en el repostaje que cierra el ciclo.
ALTER TABLE accounts ALTER COLUMN average_display SET DEFAULT 'cycle_end';
UPDATE accounts SET average_display = 'cycle_end';
