# API de Mantalia (v1)

La API v1 de Mantalia devuelve JSON y permite consultar y modificar toda la operación de una cuenta desde scripts locales, automatizaciones o agentes (Claude Code, Antigravity, etc.), respetando **Row Level Security**, el **perfil de permisos** del usuario asociado a la clave y el **historial de cambios (auditoría)**.

## 1. Configuración y credenciales

1. Entra a Mantalia con una cuenta administradora y abre **Configuración → API** (`/panel/configuracion/api`).
2. Haz clic en **+ Nueva clave API**, asigna un nombre (por ejemplo `Claude Code local`), elige el usuario cuyos permisos heredará la clave y, si quieres, un vencimiento.
3. Mantalia genera una clave con formato `mnt_<64 hex>` (32 bytes aleatorios) y guarda **únicamente su hash SHA-256**. La clave completa se muestra **una sola vez** al crearla.
4. Guárdala localmente en `.local/api.env` (archivo ignorado por Git):

```env
MANTALIA_API_URL=https://mantalia.tudominio.com
MANTALIA_API_TOKEN=mnt_xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx
```

También puedes exportarla como variables de entorno en PowerShell:

```powershell
$secret = Read-Host 'Clave API de Mantalia' -AsSecureString
$env:MANTALIA_API_TOKEN = [pscredential]::new('Mantalia', $secret).GetNetworkCredential().Password
$env:MANTALIA_API_URL = 'https://mantalia.tudominio.com'
```

Envía siempre el encabezado:

```http
Authorization: Bearer mnt_...
```

> **Seguridad:** Las claves API no pueden crear ni borrar otras claves API, ni cambiar contraseñas ni eliminar la cuenta del usuario. Puedes desactivar o revocar cualquier clave al instante desde **Configuración → API**.

## 2. Idempotencia y límites de uso

- **Idempotencia (`Idempotency-Key`):** Todos los `POST` de `/api/v1/*` admiten el encabezado opcional `Idempotency-Key: <UUID>`.
  - Primera petición aceptada: devuelve `201 Created` (o `200 OK` en `/api/v1/actions`) con `"repeated": false` y el encabezado `Location` cuando aplica.
  - Reintento con la misma clave y el mismo cuerpo: devuelve `200 OK` con `"repeated": true` y el mismo resultado, sin duplicar el registro.
  - Reutilizar la misma clave con otra ruta o cuerpo distinto: devuelve `409 Conflict`.
- **Límites por minuto por clave:** `120` lecturas (`GET`/`HEAD`) y `60` escrituras (`POST`/`PUT`/`PATCH`/`DELETE`). Al superarlos responde `429 Too Many Requests` con `Retry-After: 60`.
- **Caché:** Todas las respuestas de `/api/*` llevan `Cache-Control: no-store`.

## 3. Verificación rápida

```sh
curl --fail-with-body --silent --show-error \
  -H "Authorization: Bearer ${MANTALIA_API_TOKEN}" \
  "${MANTALIA_API_URL}/api/v1/health"
```

Con el cliente local (`scripts/mantalia_api.py`):

```powershell
python -X utf8 scripts/mantalia_api.py check
python -X utf8 scripts/mantalia_api.py resumen
```

## 4. Referencia de endpoints (`/api/v1/*`)

**Correcciones (`PATCH`):** envía solo lo que cambia. Lo que no se envía se conserva y `null` vacía un campo opcional (`{"odometer": null}`).

### Estado y operación general

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/api/v1/health` | Verifica la clave y devuelve cuenta, miembro, perfil, permisos y fecha local. |
| `GET` | `/api/v1/summary` | Resumen compacto: conteos, vehículos activos, alertas (documentos y planes vencidos/próximos) y totales del mes. |
| `GET` | `/api/v1/fleet` | Snapshot completo de la flota (vehículos, conductores, contratos, pagos, gastos, repostajes, mantenimiento, planes, documentos, lecturas, rutas, catálogos y adjuntos). |
| `POST` | `/api/v1/actions` | Lote atómico (todo o nada) con cualquiera de las acciones de `POST /api/fleet/actions` (incluye `contract/started` con `charges`/`depositTarget`, `contracts/updated`, `contract/corrected`, `contract/removed`, `charge/saved`, `charge/removed`, `payment/moved`, `document/updated`, `document/removed` y `reading/updated`), con `Idempotency-Key`. |

### Vehículos

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/api/v1/vehicles` | Lista vehículos. Filtros: `?active=true\|false\|all&q=texto`. |
| `POST` | `/api/v1/vehicles` | Crea un vehículo (requiere `brand`, `model` y `plate` o `name`; `type` por defecto `car`, `fuelKinds` por defecto `["liquid"]`, `distanceUnit` por defecto la de la cuenta; `color` opcional en formato `#rrggbb`). |
| `GET` | `/api/v1/vehicles/{id}` | Ficha del vehículo junto a sus contratos, documentos y planes. |
| `PATCH` | `/api/v1/vehicles/{id}` | Actualización parcial de cualquier campo y/o `active: true\|false`. `color: ""` quita el color. |
| `DELETE` | `/api/v1/vehicles/{id}` | Elimina el vehículo y sus registros asociados. |

### Conductores y contratos

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` | `/api/v1/drivers` | Lista conductores (`?q=texto`). |
| `POST` | `/api/v1/drivers` | Crea conductor (`name`, opcionales `documentId`, `phone`, `licenseCategory`, `licenseExpiresOn`). |
| `GET` | `/api/v1/drivers/{id}` | Detalle del conductor y sus contratos. |
| `PATCH` | `/api/v1/drivers/{id}` | Edición parcial del conductor. |
| `DELETE` | `/api/v1/drivers/{id}` | Elimina el miembro/conductor (si no tiene contratos). |
| `GET` | `/api/v1/contracts` | Lista contratos (`?vehicleId=...&driverId=...&status=open\|closed\|all`). |
| `POST` | `/api/v1/contracts` | Abre contrato (`vehicleId`, `driverId`, `kind`: `daily_rental\|rent_to_own\|lease`, `frequency`: `daily\|weekly\|biweekly\|monthly`, `startsOn`, `rates`, opcionales `endsOn`, `totalInstallments`, `exceptions`, `charges`, `depositTarget`, `deposit`). |
| `GET` | `/api/v1/contracts/{id}` | Detalle del contrato y sus pagos. |
| `PATCH` | `/api/v1/contracts/{id}` | Corrige cualquier dato menos el vehículo: `driverId` (sus pagos pasan al conductor nuevo), `kind`, `frequency`, `startsOn`, `endsOn`, `totalInstallments`, `rates`, `exceptions`, `charges` y `depositTarget`. `closeOn: "AAAA-MM-DD"` lo cierra; `closedOn` corrige la fecha de cierre o, con `null`, lo reabre. No puede cruzarse con otro contrato del vehículo. |
| `DELETE` | `/api/v1/contracts/{id}` | Elimina un contrato sin pagos. |
| `POST` | `/api/v1/contracts/{id}/charges` | Agrega o corrige un cobro adicional (`date`, `amount`, `reason`, opcional `id`) en un contrato abierto o cerrado. Acepta fechas anteriores al inicio del contrato. |
| `DELETE` | `/api/v1/contracts/{id}/charges/{charge_id}` | Elimina un cobro adicional de un contrato (abierto o cerrado). |

### Finanzas, combustible y operación

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` / `POST` | `/api/v1/payments` | Lista (`?vehicleId&contractId&from&to`) o registra un pago de contrato o ingreso general. |
| `GET` / `PATCH` / `DELETE` | `/api/v1/payments/{id}` | Consulta, corrige o elimina un pago/ingreso. `contractId` lo pasa a otro contrato del mismo vehículo (`null` lo deja sin contrato) e `isDeposit` lo marca como abono al depósito. |
| `GET` / `POST` | `/api/v1/expenses` | Lista (`?vehicleId&from&to`) o registra un gasto con 1..50 conceptos (`items: [{ name, amount }]`). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/expenses/{id}` | Consulta, corrige o elimina un gasto. |
| `GET` / `POST` | `/api/v1/refuels` | Lista (`?vehicleId&from&to`) o registra un repostaje (`lines` calcula automáticamente el campo que falte entre `unitPrice`, `total` y `quantity`). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/refuels/{id}` | Consulta, corrige o elimina un repostaje. |
| `GET` / `POST` | `/api/v1/maintenance` | Lista visitas/servicios o registra una visita al taller con uno o más servicios (`items`). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/maintenance/{entry_id}` | Consulta, corrige o elimina una visita y recalcula recordatorios. Acepta `performedOn`, `odometer`, `workshop`, `time`, `driverId`, `reason`, `paymentMethod`, `discount`, `installments` e `items`: la lista completa de servicios, donde los que llevan su `id` conservan lo que no se envíe. |
| `GET` / `POST` | `/api/v1/plans` | Lista o crea planes/recordatorios de mantenimiento o gasto. |
| `GET` / `PATCH` / `DELETE` | `/api/v1/plans/{id}` | Consulta, edita o elimina un plan. |
| `GET` / `POST` | `/api/v1/documents` | Lista (`?vehicleId&type=soat\|technical_inspection\|insurance\|operation_card`) o registra un documento vehicular (si `cost > 0`, crea también el gasto). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/documents/{id}` | Consulta, corrige (`type`, `number`, `issuer`, `issuedOn`, `expiresOn`, `cost`) o elimina un documento. `cost` corrige su gasto, lo crea si no tenía y en `0` lo borra. Al eliminar el documento se borra su gasto, salvo con `?keepExpense=true`. |
| `GET` / `POST` | `/api/v1/readings` | Lista o agrega lecturas sueltas de odómetro/horómetro. |
| `GET` / `PATCH` / `DELETE` | `/api/v1/readings/{id}` | Consulta, corrige (`readOn`, `odometer`) o elimina una lectura. |
| `GET` / `POST` | `/api/v1/trips` | Lista o registra rutas recorridas (se suman al odómetro). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/trips/{id}` | Consulta, corrige o elimina una ruta. |

### Checklists, registros, adjuntos, listas y administración

| Método | Ruta | Descripción |
| --- | --- | --- |
| `GET` / `POST` | `/api/v1/checklist-forms` | Lista o crea plantillas de checklist. |
| `GET` / `PUT` / `PATCH` / `DELETE` | `/api/v1/checklist-forms/{id}` | Consulta, reemplaza (`PUT`), corrige o borra una plantilla de checklist. |
| `GET` / `POST` | `/api/v1/checklists` | Lista (`?vehicleId&from&to`) o registra checklists diligenciados (`vehicleId`, `formId`, `answers`, etc.). |
| `GET` / `PATCH` / `DELETE` | `/api/v1/checklists/{id}` | Consulta, corrige o borra un checklist diligenciado. `answers` reemplaza todas las respuestas. |
| `GET` / `DELETE` | `/api/v1/entries/{id}` | Ver detalle o eliminar cualquier registro del histórico. |
| `POST` | `/api/v1/entries/{id}/attachments` | Sube archivos adjuntos (`multipart/form-data`, campo `files`, hasta 25 MiB por solicitud, 10 MiB por archivo). |
| `GET` / `DELETE` | `/api/v1/attachments/{id}` | Descarga o elimina un archivo adjunto. |
| `GET` / `POST` | `/api/v1/lists/{kind}` | Lista (`?q=`) o agrega elementos de catálogo. Acepta slugs en inglés (`fuels`, `gas-stations`, `places`, `expense-types`, `service-types`, `income-types`, `reasons`, `payment-methods`) y alias en español (`combustibles`, `gasolineras`, `lugares`, `gastos`, `servicios`, `ingresos`, `motivos`, `pagos`). |
| `PATCH` / `DELETE` | `/api/v1/lists/{kind}/{id}` | Edita parcialmente o elimina un elemento de catálogo. |
| `GET` | `/api/v1/history` | Histórico paginado por mes (mismos filtros que el panel). |
| `GET` | `/api/v1/reports/{tab}` | Informes (`general`, `refuels`, `expenses`, `services`, `income`, `routes`, `readings`, `checklists`, `reminders`). En `general`, `purchases=1` cuenta como costo los gastos de tipo «Compra del vehículo». |
| `GET` / `POST` | `/api/v1/members` | Lista o crea usuarios/miembros completos. |
| `GET` / `PUT` / `PATCH` / `DELETE` | `/api/v1/members/{id}` | Consulta, reemplaza (`PUT`), corrige o elimina un miembro. |
| `POST` | `/api/v1/members/{id}/invite` | Le envía el acceso al correo. |
| `GET` / `POST` | `/api/v1/profiles` | Lista o crea perfiles de permisos. |
| `GET` / `PUT` / `PATCH` / `DELETE` | `/api/v1/profiles/{id}` | Consulta, reemplaza (`PUT`), corrige o elimina un perfil personalizado. |
| `GET` / `PATCH` | `/api/v1/settings` | Consulta o actualiza parcialmente la configuración de la cuenta (solo admin). |
| `GET` | `/api/v1/files` | Uso de almacenamiento y lista de adjuntos (solo admin). |
| `GET` | `/api/v1/changes` | Últimos 300 cambios de auditoría (solo admin). En las ediciones, `fields` trae `field`, `before` y `after` de cada dato que cambió (`null` si es muy largo para mostrarlo). |

## 5. Cobros adicionales y depósito acordado en contratos

Los contratos admiten dos campos adicionales (opcionales para compatibilidad con lotes existentes):

- **`charges`**: lista de cobros adicionales fuera de la tarifa (daños, patios, multas, repuestos, etc.).
  - Cada elemento tiene `id` (texto único dentro del contrato, máx. 120 caracteres), `date` (`AAAA-MM-DD`), `amount` (`> 0`) y `reason` (obligatorio, máx. 200 caracteres).
  - Se suman a la deuda del conductor desde su fecha (`date <= hoy`) **sin alterar las cuotas esperadas de tarifa ni contar como ingreso hasta que se paguen**.
  - **Aceptan fechas anteriores al inicio del contrato** (`date < startsOn`) y se pueden crear, editar o borrar tanto en contratos **abiertos como cerrados**.
- **`depositTarget`**: valor opcional (`> 0` o `null`) del depósito acordado como garantía reembolsable.
  - Los abonos al depósito se registran como pagos normales con `"isDeposit": true` (`payment/added` o `POST /api/v1/payments`).
  - Mientras el contrato está abierto, el depósito se muestra con su avance (`abonado` / `faltante`) sin generar mora; al cerrar el contrato se descuenta de la deuda final (o queda a favor del conductor).

### Uso en `POST /api/v1/actions`

Dentro de `contract/started` (o `contracts/updated`):

```json
[
  {
    "type": "contract/started",
    "deposit": null,
    "contract": {
      "id": "018f0000-0000-7000-8000-000000000010",
      "vehicleId": "018f0000-0000-7000-8000-000000000001",
      "driverId": "018f0000-0000-7000-8000-000000000002",
      "kind": "daily_rental",
      "frequency": "daily",
      "startsOn": "2026-06-01",
      "endsOn": null,
      "closedOn": null,
      "totalInstallments": null,
      "rates": [{ "from": "2026-06-01", "amount": 22000, "byWeekday": { "0": 11000 } }],
      "exceptions": [],
      "charges": [
        { "id": "patios-2026-04-16", "date": "2026-04-16", "amount": 127000, "reason": "Patios" },
        { "id": "direccional-2026-11-04", "date": "2026-11-04", "amount": 12000, "reason": "Direccional partido" }
      ],
      "depositTarget": 50000
    }
  }
]
```

Acciones incrementales sobre un contrato existente (abierto o cerrado):

```json
[
  {
    "type": "charge/saved",
    "contractId": "018f0000-0000-7000-8000-000000000010",
    "charge": {
      "id": "patios-2026-04-16",
      "date": "2026-04-16",
      "amount": 127000,
      "reason": "Patios"
    }
  },
  {
    "type": "charge/removed",
    "contractId": "018f0000-0000-7000-8000-000000000010",
    "chargeId": "patios-2026-04-16"
  }
]
```

> `charge/saved` crea el cobro si `charge.id` no existe en el contrato o lo actualiza si ya existe.

### Uso en endpoints REST y CLI

```http
POST /api/v1/contracts/{id}/charges
Content-Type: application/json

{ "id": "patios-2026-04-16", "date": "2026-04-16", "amount": 127000, "reason": "Patios" }
```

```http
DELETE /api/v1/contracts/{id}/charges/{charge_id}
```

```powershell
python -X utf8 scripts/mantalia_api.py contratos cobro-agregar <contract_id> --fecha 2026-04-16 --monto 127000 --motivo "Patios" --cobro-id patios-2026-04-16
python -X utf8 scripts/mantalia_api.py contratos cobro-borrar <contract_id> patios-2026-04-16
```

## 6. Formato de errores

Todas las respuestas de error de `/api/v1/*` siguen el formato:

```json
{
  "error": {
    "code": "bad_request",
    "message": "La fecha no puede ser futura."
  }
}
```

| Estado | `code` | Significado |
| --- | --- | --- |
| `400` | `bad_request` | JSON, UUID, fecha, odómetro o campo inválido. |
| `401` | `unauthorized` | Clave API ausente, inválida, desactivada o vencida (`WWW-Authenticate: Bearer`). |
| `403` | `forbidden` | El perfil de la clave no tiene permiso para esa operación. |
| `404` | `not_found` | El registro no existe o no pertenece a los vehículos accesibles de la clave. |
| `409` | `conflict` | Clave `Idempotency-Key` reutilizada en otra operación o cuenta sin crear. |
| `429` | `rate_limited` | Límite por minuto alcanzado. Respeta `Retry-After`. |
| `500` | `internal_error` | Error inesperado del servidor. |
