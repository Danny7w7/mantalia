---
name: mantalia-api
description: Consultar y modificar datos reales de Mantalia (vehículos, conductores, contratos, pagos, gastos, repostajes, mantenimiento, planes, documentos, lecturas, rutas, checklists, usuarios, perfiles, listas y configuración) mediante la API v1 y el cliente local `scripts/mantalia_api.py` usando `.local/api.env`. Úsala cuando el usuario pida registrar, consultar, editar, exportar o auditar datos en Mantalia desde la terminal.
---

# Operación de Mantalia vía API v1

Tu trabajo es consultar y modificar la flota de Mantalia a través de su API v1 usando el cliente oficial `scripts/mantalia_api.py` y la clave configurada en `.local/api.env` (o las variables de entorno `MANTALIA_API_URL` y `MANTALIA_API_TOKEN`).

## Reglas obligatorias

0. **Para probar, usa siempre `--local`** (`python -X utf8 scripts/mantalia_api.py --local …`): apunta a la copia de datos reales de este equipo, que enciende `scripts/entorno_local.py`. Sin `--local` estás en producción.
1. **Nunca imprimas ni leas en pantalla `.local/api.env` ni `MANTALIA_API_TOKEN`.** El script `scripts/mantalia_api.py` lo carga automáticamente.
2. **Verifica primero la conexión y los IDs reales** antes de crear o modificar nada:
   ```powershell
   python -X utf8 scripts/mantalia_api.py check
   python -X utf8 scripts/mantalia_api.py resumen
   ```
3. **Resuelve placas y nombres a sus UUIDs reales** consultando `resumen`, `vehiculos listar`, `conductores listar` o `listas listar <tipo>`. Nunca inventes UUIDs de entidades existentes.
4. **Para cambios masivos o múltiples operaciones encadenadas**, arma un JSON en `.local/` (que Git ignora), ejecuta primero con `--dry-run` y confirma con el usuario antes de aplicarlo:
   ```powershell
   python -X utf8 scripts/mantalia_api.py acciones .local/cambios.json --dry-run
   python -X utf8 scripts/mantalia_api.py acciones .local/cambios.json
   ```
5. **No borres registros (`borrar` / `DELETE`), ni cierres o reabras contratos, ni envíes invitaciones (`usuarios invitar`)** sin confirmación explícita del usuario.
6. **Usa `Idempotency-Key`** (el script lo envía automáticamente en cada `POST`) para que cualquier reintento de red sea seguro y nunca duplique pagos, gastos o vehículos.
7. **Si falla con `401`**, indica al usuario que cree o revise su clave en **Mantalia → Configuración → API** y la guarde en `.local/api.env`. Si falla con `403`, indica qué permiso le falta al perfil del usuario asociado a la clave.

## Comandos más usados

```powershell
# Estado general, flota y alertas (documentos y mantenimientos vencidos/próximos)
python -X utf8 scripts/mantalia_api.py resumen

# Exportar snapshot completo a .local/fleet.json (ignorado por Git)
python -X utf8 scripts/mantalia_api.py exportar .local/fleet.json

# Vehículos
python -X utf8 scripts/mantalia_api.py vehiculos listar --todos
python -X utf8 scripts/mantalia_api.py vehiculos crear --placa ABC123 --marca Honda --modelo CB125F --tipo motorcycle --anio 2025 --odometro 1200
python -X utf8 scripts/mantalia_api.py vehiculos editar <vehicle_id> --color "#dc2626" --notas "Moto de alquiler"
python -X utf8 scripts/mantalia_api.py vehiculos desactivar <vehicle_id>

# Conductores y contratos
python -X utf8 scripts/mantalia_api.py conductores crear --nombre "Carlos Pérez" --documento 10203040 --telefono 3001234567
python -X utf8 scripts/mantalia_api.py contratos listar --estado open
python -X utf8 scripts/mantalia_api.py contratos cerrar <contract_id> --fecha 2026-12-16
python -X utf8 scripts/mantalia_api.py contratos cobro-agregar <contract_id> --fecha 2026-04-16 --monto 127000 --motivo "Patios"
python -X utf8 scripts/mantalia_api.py contratos cobro-borrar <contract_id> <charge_id>

# Pagos, gastos, mantenimiento, documentos y lecturas
python -X utf8 scripts/mantalia_api.py pagos crear --vehiculo <id> --contrato <id> --monto 35000 --metodo cash --fecha 2026-12-16
python -X utf8 scripts/mantalia_api.py gastos crear --vehiculo <id> --concepto "Peaje" --monto 12000 --fecha 2026-12-16
python -X utf8 scripts/mantalia_api.py mantenimiento crear --vehiculo <id> --odometro 15200 --servicio oil_change --costo 45000 --taller "Taller Centro"
python -X utf8 scripts/mantalia_api.py documentos crear --vehiculo <id> --tipo soat --vence 2027-12-16 --numero 998877 --entidad SURA --costo 280000
python -X utf8 scripts/mantalia_api.py lecturas crear --vehiculo <id> --odometro 15800

# Corregir: se envía solo lo que cambia. Casi todos los comandos tienen `ver`, `editar` y `borrar`
python -X utf8 scripts/mantalia_api.py documentos editar <id> --costo 261200   # corrige o crea su gasto; no agregues otro aparte
python -X utf8 scripts/mantalia_api.py documentos borrar <id>                  # y su gasto, salvo con --conservar-gasto
python -X utf8 scripts/mantalia_api.py lecturas editar <id> --odometro 15810
python -X utf8 scripts/mantalia_api.py mantenimiento editar <entry_id> --taller "Taller Norte" --fecha 2026-12-15
python -X utf8 scripts/mantalia_api.py gastos editar <id> --json '{"odometer": null}'   # null vacía el campo
python -X utf8 scripts/mantalia_api.py contratos editar <id> --json '{"driverId": "<id>", "startsOn": "2026-12-12"}'
python -X utf8 scripts/mantalia_api.py contratos reabrir <id>
python -X utf8 scripts/mantalia_api.py contratos borrar <id>                   # solo si no tiene pagos
python -X utf8 scripts/mantalia_api.py pagos mover <id> --contrato <contract_id>

# Checklists, plantillas, usuarios y perfiles: listar, ver, crear, editar y borrar (con --json o --file)
python -X utf8 scripts/mantalia_api.py checklists listar --vehiculo <id>
python -X utf8 scripts/mantalia_api.py usuarios editar <id> --json '{"phone": "3001234567"}'
python -X utf8 scripts/mantalia_api.py usuarios invitar <id>

# Adjuntos (facturas, fotos, PDF)
python -X utf8 scripts/mantalia_api.py adjunto subir <entry_id> .local/factura.pdf
python -X utf8 scripts/mantalia_api.py adjunto descargar <id> .local/factura.pdf
python -X utf8 scripts/mantalia_api.py archivos

# Consultas de informes, histórico y auditoría
python -X utf8 scripts/mantalia_api.py informe general
python -X utf8 scripts/mantalia_api.py cambios

# Escape hatch para cualquier endpoint /api/v1/*
python -X utf8 scripts/mantalia_api.py raw GET /api/v1/lists/combustibles
```

## Reporte al usuario

Después de cada operación de escritura, responde corto en español indicando:
- Qué se creó o modificó (placa/nombre, monto/fecha y UUID devuelto por Mantalia).
- Si se generó algún recordatorio actualizado o alerta relevante.
- Si hubo un error de validación (ej. odómetro inconsistente con lecturas previas), muéstralo tal cual para que el usuario decida el valor correcto.
