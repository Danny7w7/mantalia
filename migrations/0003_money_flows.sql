-- Flujos de dinero para los informes. Un registro pagado en cuotas aporta cada
-- cuota en su fecha; si no tiene cuotas, aporta su valor en la fecha local del
-- registro. Las rutas solo cuentan si son fletes terminados (el valor de una
-- ruta normal es un reembolso y no es ingreso).

CREATE VIEW money_flows WITH (security_invoker = true) AS
SELECT e.account_id,
       e.vehicle_id,
       e.id AS entry_id,
       e.kind,
       e.member_id,
       e.reason_id,
       e.place_id,
       CASE WHEN e.kind = 'income' OR e.kind = 'route' THEN 'income' ELSE 'cost' END AS direction,
       COALESCE(i.due_date, (e.occurred_at AT TIME ZONE a.timezone)::date) AS flow_date,
       COALESCE(i.amount, e.amount) AS amount
FROM entries e
JOIN accounts a ON a.id = e.account_id
LEFT JOIN entry_installments i ON i.entry_id = e.id
WHERE e.kind IN ('refuel', 'expense', 'service', 'income')
   OR (e.kind = 'route' AND e.is_freight AND e.end_odometer IS NOT NULL);
