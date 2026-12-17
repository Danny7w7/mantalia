# Instrucciones para Mantalia

## Frontend

Antes de iniciar cualquier tarea de frontend, lee completo [SYSTEM_RULES.md](SYSTEM_RULES.md) y aplica sus reglas (paleta *Telemetry Slate & Electric Lime*, tipografía tabular `tabular-nums`, sin GPS ni mapas).

## Operaciones remotas mediante API v1

Mantalia expone una API REST completa en `/api/v1/*` autenticada con claves Bearer (`mnt_<64 hex>`), siguiendo el mismo flujo que SoplaX:

- La clave local y la URL del servidor viven en `.local/api.env` (excluido en `.gitignore`):
  ```env
  MANTALIA_API_URL=https://tu-mantalia.ejemplo.com
  MANTALIA_API_TOKEN=mnt_...
  ```
- Usa siempre el cliente CLI `scripts/mantalia_api.py` (Python 3 estándar, sin dependencias externas) para consultar o modificar datos en Mantalia sin abrir el navegador ni tocar la base de datos a mano.
- Referencia completa de endpoints en [docs/api.md](docs/api.md) y flujo operativo para agentes en [.claude/skills/mantalia-api/SKILL.md](.claude/skills/mantalia-api/SKILL.md).

## Datos reales en local

Para probar con datos reales sin tocar producción:

- `python -X utf8 scripts/entorno_local.py` enciende Mantalia en `http://localhost:3000/panel/` con la base `mantalia_local`. La primera vez carga los lotes del import que enumera `.local/lotes.txt`; con `--reiniciar` vuelve a ese punto. Si el puerto 3000 ya responde, está encendido: úsalo.
- La entrada al panel la imprime al encender y queda en `.local/local.env`. Para ver cambios del frontend, deja el servidor encendido y corre `npm run dev` en `frontend/` (`http://localhost:5173/panel/`).
- Por API: `python -X utf8 scripts/mantalia_api.py --local resumen`. **Sin `--local`, el cliente usa `.local/api.env`, que es producción**: para pruebas, siempre `--local`.
- Son datos personales reales: no los copies a pruebas, commits ni servicios externos.

## Seguridad y datos privados

- **Nunca** imprimas, pegues en respuestas ni subas a Git el contenido de `.env`, `.env.production`, `.env.api` ni nada dentro de `.local/`.
- Para cambios masivos por lote (`acciones`), ejecuta primero `--dry-run`, muestra el resumen al usuario y espera confirmación antes de aplicar.
- Antes de borrar vehículos, contratos, miembros o registros con `DELETE`, confirma explícitamente con el usuario.

## Verificación del código

- Backend Rust: `cargo test --workspace`
- Frontend: desde `frontend/`, `npx tsc --noEmit`, `npm test` y `npm run build`
- Cliente CLI de API: `python -m unittest discover -s scripts -p "test_*.py" -v`
