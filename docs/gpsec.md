# Sincronización automática de odómetros desde GPSEC

`scripts/gpsec_sync.py` se conecta directamente al panel web de GPSEC (`https://gpsec.app:91`) usando solo la biblioteca estándar de Python 3 (**sin navegador, sin Selenium/Playwright y sin dependencias externas**), consulta el reporte **Resumen de operación** en modo plano y actualiza el odómetro de cada vehículo activo en Mantalia: si ese día hay un mantenimiento o un pago actualiza el odómetro de esos registros, y si no hay ninguno crea una lectura de odómetro (`POST /api/v1/readings`).

## Cómo funciona

1. Consulta en GPSEC la distancia recorrida de cada dispositivo para el día completo (`00:00:00` a `23:59:59`, aplicando automáticamente la compensación de `+5h` que requiere el filtro web de GPSEC para devolver exactamente el día local de Colombia).
2. Empareja cada dispositivo con los vehículos activos de Mantalia por **placa exacta normalizada** (sin guiones ni espacios). Dispositivos secundarios como `RAS-PWR27I` se omiten automáticamente o pueden listarse en `GPSEC_EXCLUDE`.
3. Para cada vehículo y día:
   - Si ese día ya hay un odómetro **mayor que el de los días anteriores**, es una lectura real y lo omite. Si solo repite el anterior (es lo que Mantalia muestra en un mantenimiento sin odómetro), le suma el recorrido.
   - Si hay un odómetro en una **fecha posterior**, lo omite para no chocar con él.
   - Si el recorrido del día es `0 km`, lo omite (salvo que uses `--incluir-cero`).
   - Si el salto diario supera `1200 km`, lo omite como protección anti-error (salvo `--forzar`).
   - Redondea **siempre al alza (`math.ceil`)** la distancia del día (ej. `132.30 km` → `133 km`, `182.73 km` → `183 km`) y la suma al odómetro actual del vehículo:
     - **Si hay mantenimientos ese día**, actualiza su odómetro y el del pago del día, si también hay, con `POST /api/v1/actions` en una sola transacción.
     - **Si solo existe un registro de pago/ingreso ese día** (prefiere pago regular sobre depósito e ignora fletes), actualiza su campo `odometer` con `PATCH /api/v1/payments/{id}`.
     - **Si no hay pago ni mantenimiento ese día**, crea una lectura de odómetro con `POST /api/v1/readings` y `Idempotency-Key` determinística por `(vehículo, fecha)`.

Así puedes registrar pagos/ingresos en Mantalia a cualquier hora sin ingresar odómetro manualmente: cada madrugada el sincronizador deja los odómetros y recordatorios al día.

---

## 1. Credenciales (nunca se suben a Git)

Crea `.local/gpsec.env` (la carpeta `.local/` está en `.gitignore`):

```env
GPSEC_URL=https://gpsec.app:91
GPSEC_USER=tu_celular_o_usuario
GPSEC_PASSWORD=tu_clave
# Opcionales:
# GPSEC_EXCLUDE=RAS-PWR27I
# GPSEC_PLATE_MAP=ALIAS_GPSEC=PLACA_MANTALIA
# GPSEC_TZ_COMPENSATION_HOURS=5
```

Y asegúrate de tener `.local/api.env` con tu clave de Mantalia (**Configuración → API**):

```env
MANTALIA_API_URL=https://mantalia.tudominio.com
MANTALIA_API_TOKEN=mnt_...
```

---

## 2. Comandos de uso

```powershell
# Ver qué dispositivos detecta GPSEC y cómo emparejan con Mantalia (solo lectura)
python -X utf8 scripts/gpsec_sync.py dispositivos

# Consultar el kilometraje de una fecha puntual en GPSEC sin tocar Mantalia
python -X utf8 scripts/gpsec_sync.py consultar --fecha 2026-12-14

# Simular la sincronización de ayer (o de los últimos días pendientes) sin escribir
python -X utf8 scripts/gpsec_sync.py sincronizar --pendientes --max-dias 3 --dry-run

# Aplicar la sincronización real
python -X utf8 scripts/gpsec_sync.py sincronizar --pendientes --max-dias 3

# Probar contra el entorno local (mantalia_local)
python -X utf8 scripts/gpsec_sync.py sincronizar --local --pendientes --dry-run
```

---

## 3. Ejecución automática en el VPS (24/7)

Tienes dos opciones igualmente válidas en tu VPS:

### Opción A — Cron del sistema (recomendada, 0 MB de RAM permanente)

1. Crea `.local/api.env` y `.local/gpsec.env` en `~/mantalia/.local/` dentro del VPS (`chmod 600 ~/mantalia/.local/*.env`).
2. Prueba una simulación:
   ```bash
   cd ~/mantalia
   python3 -X utf8 scripts/gpsec_sync.py sincronizar --pendientes --max-dias 3 --dry-run
   ```
3. Agrega el trabajo diario en `crontab -e` (a las `06:05 UTC` = `01:05 a. m.` hora Colombia):
   ```cron
   5 6 * * * cd /home/ubuntu/mantalia && /usr/bin/python3 -X utf8 scripts/gpsec_sync.py sincronizar --pendientes --max-dias 3 >> /home/ubuntu/mantalia/.local/gpsec_sync.log 2>&1
   ```
   *(Ajusta `/home/ubuntu/mantalia` por la ruta real de tu repo en el VPS).*

### Opción B — Contenedor Docker en `docker-compose.yml`

Si prefieres administrarlo junto a Mantalia con Docker Compose:

1. Crea `.local/api.env` (solo necesita `MANTALIA_API_TOKEN`, el contenedor habla directo a `http://mantalia:3000`) y `.local/gpsec.env` en el directorio del VPS.
2. Agrega `COMPOSE_PROFILES=gpsec` al `.env` del VPS para que cada despliegue automático lo mantenga encendido.
3. Levántalo:
   ```bash
   docker compose --profile gpsec up -d
   docker logs -f mantalia-gpsec-sync
   ```
