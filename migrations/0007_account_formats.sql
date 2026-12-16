-- El panel ahora respeta el formato del dinero y la anticipación de los avisos de la
-- cuenta. Antes mostraba siempre el símbolo y avisaba con 15 días: quien nunca cambió
-- esos ajustes lo sigue viendo igual.
ALTER TABLE accounts ALTER COLUMN currency_display SET DEFAULT 'symbol_before';
ALTER TABLE accounts ALTER COLUMN reminder_advance_days SET DEFAULT 15;

UPDATE accounts SET currency_display = 'symbol_before' WHERE currency_display = 'code_after';
UPDATE accounts SET reminder_advance_days = 15 WHERE reminder_advance_days = 3;
