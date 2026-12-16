# Mantalia · Frontend

Panel de operación de la flota: recaudo, mantenimiento preventivo y vencimiento
de documentos. Las reglas de diseño están en [SYSTEM_RULES.md](../SYSTEM_RULES.md).

```
npm install
npm run dev        # http://localhost:5173/panel/ (necesita el servidor)
npm run dev:local  # sin servidor: datos de prueba, no guarda nada
npm test           # reglas de cobro, mantenimiento, documentos y guardado
npm run build      # revisa tipos y compila en dist/
npm run format
```

Los datos son los de la cuenta con la que se entra. En desarrollo hacen falta los
dos: `cargo run` en la raíz del repositorio (puerto 3000) y `npm run dev` aquí. Vite
pasa al servidor todo lo que no empiece por `/panel`, así que la entrada y la sesión
funcionan igual. Si el servidor está en otra dirección, defínela en `MANTALIA_SERVER`.

Con `npm run build`, el mismo servidor publica el panel en
`http://localhost:3000/panel/`, sin Vite.

### Cómo se guarda

- `GET /api/account` trae los formatos, la zona horaria, los días de aviso y los permisos.
  Se pide antes de cargar la app, porque los formatos dependen de eso.
- `GET /api/fleet` trae todos los datos, con la forma de `FleetData`.
- `POST /api/fleet/actions` recibe las mismas acciones del `fleet-reducer`. La
  pantalla muestra el cambio de una vez y lo guarda en segundo plano, en orden. Si el
  servidor lo rechaza, sale un aviso y se vuelve a lo que sí quedó guardado.

- Los archivos van aparte: `POST /api/entries/{id}/attachments` y
  `DELETE /api/attachments/{id}`, en la misma cola, después de guardar su registro.
- Si una acción cambia algo que calcula el servidor (consumo, última lectura), los datos se
  vuelven a pedir al guardarla: ver `needsReload`.

Una acción nueva en `fleet-reducer.ts` necesita su par en
`crates/server/src/handlers/api.rs`.

### Ver datos propios de Drivvo

Guarda la exportación CSV como `local/drivvo.csv` y recarga: reemplaza los datos
de prueba mientras exista el archivo. Solo funciona con `npm run dev:local`, y la carpeta
`local/` está fuera de Git porque trae datos reales.

Drivvo no exporta la cuota ni el vencimiento de los documentos. Los vencimientos se
estiman a 12 meses de la fecha de pago. Para calcular la mora, describe los
conductores y sus tarifas en `local/contratos.json`:

```json
[
  {
    "plate": "ABC-12D",
    "driver": "Ana",
    "kind": "daily_rental",
    "frequency": "daily",
    "startsOn": "2026-01-05",
    "closedOn": null,
    "rates": [{ "from": "2026-01-05", "amount": 25000, "byWeekday": { "0": 10000 } }],
    "exceptions": [
      { "from": "2026-01-12", "to": "2026-01-12", "amount": 10000, "reason": "Festivo" }
    ]
  }
]
```

En `byWeekday`, 0 es domingo y 6 es sábado. Cada pago va al último contrato que
empezó en su fecha o antes; si la nota dice «depósito», cuenta como depósito.

## Dónde está cada cosa

| Carpeta | Qué contiene |
|---|---|
| `src/types/fleet.ts` | Modelo de datos |
| `src/lib/` | Reglas y cálculos, sin React: cuotas, mora, vencimientos, indicadores |
| `src/lib/account.ts` | Formatos, zona horaria, anticipación de avisos y permisos de la cuenta |
| `src/lib/catalog.ts` | Modalidades, servicios, documentos y tarifas estándar |
| `src/store/` | Estado: `fleet-reducer` aplica cada registro; `ui-store`, ficha y modales |
| `src/lib/rates.ts` | Cuánto vale la cuota de cada fecha: tarifas, días de la semana y excepciones |
| `src/lib/drivvo.ts` | Convierte la exportación de Drivvo a los datos de la flota |
| `src/data/api.ts` | Conexión con el servidor: cuenta, carga y guardado |
| `src/data/sync.ts` | Cola que guarda los cambios en orden |
| `src/components/ui/` | Primitivas de shadcn/ui con la paleta del proyecto |
| `src/components/fleet/` | Componentes propios reutilizables |
| `src/pages/` | Una vista por opción del menú |

## Reglas de cobro

- Un vehículo tiene máximo un contrato abierto. Al cerrarlo queda disponible y la
  deuda, si hay, sigue en la cartera a nombre de ese conductor.
- El valor de un día sale, en este orden, de: la excepción de esa fecha, el valor de
  ese día de la semana y el valor normal de la tarifa vigente.
- Una tarifa nueva rige desde su fecha; las cuotas anteriores conservan su valor.
- El depósito no paga cuotas mientras el contrato esté abierto: se descuenta de la
  deuda al cerrarlo.
- Los pagos cubren siempre la cuota más antigua.
- La cuota de hoy sin pagar es un cobro pendiente; pasa a mora al día siguiente.
- La fecha de un servicio por kilometraje se estima con el recorrido diario
  promedio del vehículo.
