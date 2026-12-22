"""Sincronizador automático de odómetros desde GPSEC hacia Mantalia (sin dependencias externas).

Se conecta al panel web de GPSEC (`https://gpsec.app:91`), consulta el reporte
"Resumen de operación" (en modo plano, sin mapa), redondea al alza (`ceil`) la
distancia recorrida del día y actualiza el odómetro en Mantalia:
- Si ese día hay mantenimientos, actualiza su odómetro (y el del pago del día, si
  también hay) en una sola transacción mediante `POST /api/v1/actions`.
- Si solo hay un registro de pago, actualiza su campo `odometer` mediante
  `PATCH /api/v1/payments/{id}`.
- Si no hay pago ni mantenimiento, crea una lectura de odómetro mediante
  `POST /api/v1/readings` con `Idempotency-Key` determinística por `(vehículo, fecha)`.

Configuración (variables de entorno o `.local/gpsec.env`, ignorado por Git):
    GPSEC_URL=https://gpsec.app:91
    GPSEC_USER=tu_celular_o_usuario
    GPSEC_PASSWORD=tu_clave
    # Opcionales:
    GPSEC_TZ_COMPENSATION_HOURS=5     # Compensación horaria del filtro web de GPSEC
    GPSEC_PLATE_MAP=ALIAS=PLACA       # Equivalencias separadas por coma
    GPSEC_EXCLUDE=RAS-PWR27I          # Dispositivos a ignorar, separados por coma

Ejemplos:
    python -X utf8 scripts/gpsec_sync.py consultar --fecha 2026-12-14
    python -X utf8 scripts/gpsec_sync.py dispositivos --local
    python -X utf8 scripts/gpsec_sync.py sincronizar --local --dry-run
    python -X utf8 scripts/gpsec_sync.py sincronizar --pendientes --max-dias 3
    python -X utf8 scripts/gpsec_sync.py demonio --hora 01:05 --zona America/Bogota
"""

from __future__ import annotations

import argparse
import http.client
import json
import math
import os
import re
import signal
import ssl
import sys
import time
import urllib.parse
import uuid
from dataclasses import dataclass
from datetime import date, datetime, timedelta, timezone
from pathlib import Path
from typing import Any
from zoneinfo import ZoneInfo, ZoneInfoNotFoundError

SCRIPTS_DIR = Path(__file__).resolve().parent
if str(SCRIPTS_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPTS_DIR))

import mantalia_api  # noqa: E402

REPO_ROOT = mantalia_api.REPO_ROOT
DEFAULT_GPSEC_ENV_FILES = (
    REPO_ROOT / ".local" / "gpsec.env",
    REPO_ROOT / ".env.gpsec",
)
# Namespace fijo para generar UUIDv5 determinísticos de lecturas e Idempotency-Key.
GPSEC_UUID_NAMESPACE = uuid.UUID("7f3b5f8e-3d58-4a8e-9b25-1d8a3f90b214")
DEFAULT_GPSEC_URL = "https://gpsec.app:91"
DEFAULT_TZ_COMPENSATION_HOURS = 5
DEFAULT_MAX_DAILY_KM = 1200.0
MENU_RESUMEN_OPERACION_ID = "31"


@dataclass(frozen=True)
class GpsecConfig:
    url: str
    user: str
    password: str
    tz_compensation_hours: int = DEFAULT_TZ_COMPENSATION_HOURS
    plate_map: dict[str, str] = None  # type: ignore[assignment]
    exclude: frozenset[str] = frozenset()

    def __post_init__(self) -> None:
        if self.plate_map is None:
            object.__setattr__(self, "plate_map", {})


@dataclass(frozen=True)
class GpsecDailyRow:
    device: str
    started_at: str
    ended_at: str
    distance_km: float
    odo_start_km: float | None
    odo_end_km: float | None
    engine_time: str


@dataclass(frozen=True)
class SyncItem:
    day: str
    device: str
    plate: str
    vehicle_id: str | None
    status: str  # "synced", "dry_run", "skipped", "error"
    reason: str
    distance_km: float
    added_km: int
    previous_odometer: float | None = None
    new_odometer: float | None = None
    action: str | None = None  # "update_records" | "patch_payment" | "create_reading"
    payment_id: str | None = None
    reading_id: str | None = None
    visit_ids: tuple[str, ...] = ()


def ceil_km(distance_km: float) -> int:
    """Redondea siempre al alza los kilómetros positivos (ej. 132.30 → 133, 0.0 → 0)."""
    if distance_km <= 0:
        return 0
    return math.ceil(distance_km)


def deterministic_reading_id(vehicle_id: str, day_iso: str) -> str:
    return str(uuid.uuid5(GPSEC_UUID_NAMESPACE, f"gpsec-reading:{vehicle_id}:{day_iso}"))


def normalize_plate(text: str) -> str:
    """Normaliza placas/nombres quitando espacios, guiones y acentos básicos."""
    return re.sub(r"[\s\-_]+", "", text.strip().upper())


def parse_plate_map(raw: str) -> dict[str, str]:
    mapping: dict[str, str] = {}
    for entry in raw.split(","):
        entry = entry.strip()
        if not entry or "=" not in entry:
            continue
        src, dst = entry.split("=", 1)
        src_n = normalize_plate(src)
        dst_n = normalize_plate(dst)
        if src_n and dst_n:
            mapping[src_n] = dst_n
    return mapping


def parse_exclude(raw: str) -> frozenset[str]:
    return frozenset(normalize_plate(item) for item in raw.split(",") if item.strip())


def resolve_gpsec_config(env_file: Path | None = None) -> GpsecConfig:
    paths = (env_file,) if env_file else DEFAULT_GPSEC_ENV_FILES
    file_env = mantalia_api.load_local_env(paths)

    def get(key: str, default: str = "") -> str:
        val = os.environ.get(key)
        if val is None or not val.strip():
            val = file_env.get(key, default)
        return val.strip()

    url = get("GPSEC_URL", DEFAULT_GPSEC_URL).rstrip("/")
    user = get("GPSEC_USER")
    password = get("GPSEC_PASSWORD")
    if not user or not password:
        sys.exit(
            "Faltan GPSEC_USER o GPSEC_PASSWORD. Configúralos en variables de entorno o en .local/gpsec.env."
        )
    comp_raw = get("GPSEC_TZ_COMPENSATION_HOURS", str(DEFAULT_TZ_COMPENSATION_HOURS))
    try:
        comp_hours = int(comp_raw)
    except ValueError:
        sys.exit(f"GPSEC_TZ_COMPENSATION_HOURS inválido: {comp_raw!r}")

    return GpsecConfig(
        url=url,
        user=user,
        password=password,
        tz_compensation_hours=comp_hours,
        plate_map=parse_plate_map(get("GPSEC_PLATE_MAP")),
        exclude=parse_exclude(get("GPSEC_EXCLUDE")),
    )


def parse_km(raw: str | None) -> float | None:
    """Extrae un número de cadenas como '182.73 Km', '17.026,9 Km' o '0 Km'."""
    if not raw:
        return None
    m = re.search(r"-?\d+(?:[.,]\d+)?", str(raw).strip())
    if not m:
        return None
    token = m.group(0).replace(",", ".")
    try:
        return float(token)
    except ValueError:
        return None


def compute_gpsec_filter_window(day: date, tz_compensation_hours: int = DEFAULT_TZ_COMPENSATION_HOURS) -> tuple[str, str, str, str]:
    """Calcula `(dateDesde, timeDesde, dateHasta, timeHasta)` para un día calendario completo.

    El panel web de GPSEC resta 5 horas al enviar `dateDesde`/`dateHasta` a su backend;
    compensando con `+tz_compensation_hours` se consulta exactamente `00:00:00` a `23:59:59`
    del día local.
    """
    start_dt = datetime(day.year, day.month, day.day, 0, 0, 0) + timedelta(hours=tz_compensation_hours)
    end_dt = datetime(day.year, day.month, day.day, 23, 59, 59) + timedelta(hours=tz_compensation_hours)
    return (
        start_dt.strftime("%Y%m%d%H%M%S"),
        start_dt.strftime("%H:%M:%S"),
        end_dt.strftime("%Y%m%d%H%M%S"),
        end_dt.strftime("%H:%M:%S"),
    )


def find_unigui_obj(text: str, name: str, owner: str | None = None, suffix: str | None = None) -> str:
    if suffix and owner:
        pat = rf'_cdo_\("{re.escape(name)}",([A-Za-z0-9_]+),"{re.escape(suffix)}",{re.escape(owner)}\)'
    elif suffix:
        pat = rf'_cdo_\("{re.escape(name)}",([A-Za-z0-9_]+),"{re.escape(suffix)}"'
    elif owner:
        pat = rf'_cdo_\("{re.escape(name)}",([A-Za-z0-9_]+),null,{re.escape(owner)}\)'
    else:
        pat = rf'_cdo_\("{re.escape(name)}",([A-Za-z0-9_]+),'
    m = re.search(pat, text)
    if not m:
        raise RuntimeError(f"No se encontró el componente UniGUI {name!r} (owner={owner}, suffix={suffix}).")
    return m.group(1)


def find_unigui_window(text: str, owner: str) -> str:
    m = re.search(rf'_cdo_\(null,([A-Za-z0-9_]+),"window",{re.escape(owner)}\)', text)
    if not m:
        raise RuntimeError(f"No se encontró la ventana UniGUI de {owner!r}.")
    return m.group(1)


def parse_select2_devices(js_text: str) -> list[tuple[str, str]]:
    """Extrae pares `(id, nombre)` de la inicialización Select2 de GPSEC."""
    pairs = re.findall(
        r'\{id\s*:\s*["\']?([^,"\'}]+)["\']?\s*,\s*text\s*:\s*["\']([^"\']+)["\']\}',
        js_text,
    )
    if not pairs:
        pairs = re.findall(r'\{"id":"([^"]+)","text":"([^"]+)"\}', js_text)
    return pairs


def parse_resumen_rows(grid_payload: dict[str, Any]) -> list[GpsecDailyRow]:
    rows: list[GpsecDailyRow] = []
    for item in grid_payload.get("rows") or []:
        if not isinstance(item, dict):
            continue
        device = str(item.get("0") or "").strip()
        if not device:
            continue
        dist = parse_km(item.get("3"))
        rows.append(
            GpsecDailyRow(
                device=device,
                started_at=str(item.get("1") or "").strip(),
                ended_at=str(item.get("2") or "").strip(),
                distance_km=dist if dist is not None else 0.0,
                odo_start_km=parse_km(item.get("6")),
                odo_end_km=parse_km(item.get("7")),
                engine_time=str(item.get("8") or "").strip(),
            )
        )
    return rows


class _KeepAliveClient:
    """Cliente HTTP/HTTPS persistente con Keep-Alive y TLS compatible con GPSEC."""

    def __init__(self, base: str, timeout: int = 90) -> None:
        parsed = urllib.parse.urlsplit(base)
        self.scheme = parsed.scheme
        self.host = parsed.hostname or ""
        self.port = parsed.port or (443 if parsed.scheme == "https" else 80)
        self.base = base.rstrip("/")
        self.timeout = timeout
        self.ctx = ssl.create_default_context()
        # El servidor Delphi/Indy de GPSEC requiere SECLEVEL=1 en OpenSSL 3+.
        try:
            self.ctx.set_ciphers("DEFAULT:@SECLEVEL=1")
        except ssl.SSLError:
            pass
        self.conn: http.client.HTTPConnection | None = None
        self.cookies: dict[str, str] = {}

    def _connect(self) -> http.client.HTTPConnection:
        if self.conn is None:
            if self.scheme == "https":
                self.conn = http.client.HTTPSConnection(
                    self.host, self.port, timeout=self.timeout, context=self.ctx
                )
            else:
                self.conn = http.client.HTTPConnection(self.host, self.port, timeout=self.timeout)
        return self.conn

    def request(
        self,
        method: str,
        path: str,
        body: bytes | None = None,
        headers: dict[str, str] | None = None,
        max_retries: int = 3,
    ) -> str:
        hdrs = {
            "User-Agent": (
                "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
                "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
            ),
            "Accept-Language": "es-ES,es;q=0.9",
            "Connection": "keep-alive",
            "Referer": f"{self.base}/",
        }
        if self.cookies:
            hdrs["Cookie"] = "; ".join(f"{k}={v}" for k, v in self.cookies.items())
        if headers:
            hdrs.update(headers)

        last_err: Exception | None = None
        for attempt in range(max_retries + 1):
            try:
                conn = self._connect()
                conn.request(method, path, body=body, headers=hdrs)
                resp = conn.getresponse()
                raw = resp.read()
                for sc in resp.headers.get_all("Set-Cookie") or []:
                    pair = sc.split(";", 1)[0]
                    if "=" in pair:
                        ck, cv = pair.split("=", 1)
                        self.cookies[ck.strip()] = cv.strip()
                if resp.status >= 400:
                    raise RuntimeError(f"GPSEC HTTP {resp.status}: {raw[:300].decode('utf-8', 'replace')}")
                return raw.decode("utf-8", errors="replace")
            except (http.client.HTTPException, OSError, TimeoutError) as exc:
                last_err = exc
                self.close()
                if attempt < max_retries:
                    time.sleep(1.5 * (attempt + 1))
        raise RuntimeError(f"Error de red consultando GPSEC ({self.base}): {last_err}")

    def close(self) -> None:
        if self.conn is not None:
            try:
                self.conn.close()
            except Exception:
                pass
            self.conn = None


class GpsecClient:
    """Sesión UniGUI contra el panel GPSEC para listar dispositivos y consultar resúmenes."""

    def __init__(self, config: GpsecConfig, timeout: int = 90) -> None:
        self.config = config
        self._http = _KeepAliveClient(config.url, timeout=timeout)
        self._sid = ""
        self._seq = 0
        self._o_tree = ""
        self._logged_in = False
        self._used_resumen = False

    def __enter__(self) -> GpsecClient:
        return self

    def __exit__(self, *args: Any) -> None:
        self.close()

    def close(self) -> None:
        self._http.close()

    def _reset_session(self) -> None:
        self._http.close()
        self._http.cookies.clear()
        self._sid = ""
        self._seq = 0
        self._o_tree = ""
        self._logged_in = False
        self._used_resumen = False

    def _post(
        self,
        obj: str,
        evt: str,
        extra: str = "",
        fp: dict[str, str] | None = None,
        uo: str | None = "O0",
    ) -> str:
        parts = ["Ajax=1", "IsEvent=1", f"Obj={obj}", f"Evt={evt}"]
        if extra:
            parts.append(extra)
        parts.append(self._sid)
        if fp:
            fp_str = "&".join(f"{k}={urllib.parse.quote(v, safe='')}" for k, v in fp.items())
            parts.append("_fp_=" + urllib.parse.quote(fp_str, safe=""))
        parts.append(f"_seq_={self._seq:x}")
        if uo:
            parts.append(f"_uo_={uo}")
        self._seq += 1
        return self._http.request(
            "POST",
            "/HandleEvent",
            body="&".join(parts).encode("utf-8"),
            headers={
                "Content-Type": "application/x-www-form-urlencoded; charset=UTF-8",
                "X-Requested-With": "XMLHttpRequest",
            },
        )

    def _get_data(self, obj: str, extra: str = "") -> str:
        path = f"/HandleEvent?IsEvent=1&Obj={obj}&Evt=data&{self._sid}"
        if extra:
            path += f"&{extra}"
        return self._http.request("GET", path, headers={"X-Requested-With": "XMLHttpRequest"})

    def login(self) -> None:
        if self._logged_in:
            return
        html = self._http.request("GET", "/")
        sid_m = re.search(r'_S_ID="(_S_ID=[^"]+)"', html)
        if not sid_m:
            raise RuntimeError("No se encontró _S_ID en la portada de GPSEC.")
        self._sid = sid_m.group(1)
        self._seq = 0

        o_user = find_unigui_obj(html, "editCelular")
        o_pass = find_unigui_obj(html, "editClave")
        o_btn = find_unigui_obj(html, "botonLogin")
        self._o_tree = find_unigui_obj(html, "treeMenu", suffix="treeMenu")

        self._post("O0", "cinfo", "ci=v1014084003")
        self._post("O8", "afterrender", "this=O8")

        resp = self._post(
            o_btn,
            "click",
            f"this={o_btn}",
            fp={o_user: self.config.user, o_pass: self.config.password},
        )
        logged_script = resp
        for _ in range(6):
            m = re.search(r'ajaxRequest\(([A-Za-z0-9_]+),\s*"onProcedure"', resp)
            if not m:
                break
            resp = self._post(m.group(1), "onProcedure")
            logged_script += "\n" + resp

        if "O1D.show()" not in logged_script and "treeMenu" not in logged_script:
            # Detectar posibles mensajes de error de credenciales en iziToast / alert
            err_m = re.search(r'(?:message|alert)\s*[:(]\s*["\']([^"\']+)["\']', logged_script)
            detail = err_m.group(1) if err_m else "respuesta inesperada del servidor"
            raise RuntimeError(f"No se pudo iniciar sesión en GPSEC: {detail}")
        self._logged_in = True

    def _open_resumen(self) -> dict[str, Any]:
        # UniGUI reutiliza el modal FiltrosForm entre aperturas de la misma sesión;
        # reiniciar sesión garantiza IDs limpios en consultas consecutivas de varios días.
        if self._used_resumen:
            self._reset_session()
        self.login()
        self._used_resumen = True
        r_open = self._post(self._o_tree, "itemclick", f"id={MENU_RESUMEN_OPERACION_ID}")
        m = re.search(r'ajaxRequest\(([A-Za-z0-9_]+),\s*"onProcedure"', r_open)
        if m:
            r_open += "\n" + self._post(m.group(1), "onProcedure")

        win_res = find_unigui_window(r_open, "MapaResumenForm")
        win_flt = find_unigui_window(r_open, "FiltrosForm")
        ctx = {
            "win_res": win_res,
            "win_flt": win_flt,
            "grid": find_unigui_obj(r_open, "DBGrid", "MapaResumenForm"),
            "timer_res": find_unigui_obj(r_open, "timerDatos", "MapaResumenForm"),
            "timer_flt": find_unigui_obj(r_open, "timerDatos", "FiltrosForm"),
            "combo_dev": find_unigui_obj(r_open, "comboDispositivos", "FiltrosForm"),
            "date_from": find_unigui_obj(r_open, "dateDesde", "FiltrosForm", "date"),
            "time_from": find_unigui_obj(r_open, "dateDesde", "FiltrosForm", "time"),
            "date_to": find_unigui_obj(r_open, "dateHasta", "FiltrosForm", "date"),
            "time_to": find_unigui_obj(r_open, "dateHasta", "FiltrosForm", "time"),
            "check_plano": find_unigui_obj(r_open, "checkPlano", "FiltrosForm"),
            "btn_cont": find_unigui_obj(r_open, "botonContinuar", "FiltrosForm"),
            "btn_exit": find_unigui_obj(r_open, "imagenBotonSalir", "MapaResumenForm"),
        }
        r_devs = self._post(ctx["timer_flt"], "timer", uo=win_flt)
        ctx["devices"] = parse_select2_devices(r_devs)
        return ctx

    def list_devices(self) -> list[tuple[str, str]]:
        ctx = self._open_resumen()
        return list(ctx["devices"])

    def query_daily_summary(
        self,
        day: date,
        device_names: set[str] | None = None,
    ) -> list[GpsecDailyRow]:
        """Consulta el Resumen de operación (modo plano) para un día completo."""
        ctx = self._open_resumen()
        devices: list[tuple[str, str]] = ctx["devices"]
        if not devices:
            return []

        if device_names:
            wanted = {normalize_plate(n) for n in device_names}
            selected = [d for d in devices if normalize_plate(d[1]) in wanted]
        else:
            selected = devices
        if not selected:
            return []

        vals = ",".join(d[0] for d in selected)
        self._post(
            ctx["combo_dev"],
            "onChange",
            f"value={urllib.parse.quote(vals)}&text={urllib.parse.quote(selected[0][1])}",
            uo=ctx["win_flt"],
        )

        from_dt, from_t, to_dt, to_t = compute_gpsec_filter_window(day, self.config.tz_compensation_hours)
        fp = {
            ctx["date_from"]: f"\x020\x02\x02{from_dt}",
            ctx["time_from"]: f"\x020\x02\x02{from_t}",
            ctx["date_to"]: f"\x020\x02\x02{to_dt}",
            ctx["time_to"]: f"\x020\x02\x02{to_t}",
            ctx["check_plano"]: "\x020\x02\x02true",
        }
        r_cont = self._post(ctx["btn_cont"], "click", f"this={ctx['btn_cont']}", fp=fp, uo=ctx["win_flt"])
        if "alert(" in r_cont:
            err_m = re.search(r'alert\("([^"]+)"\)', r_cont)
            raise RuntimeError(f"GPSEC rechazó el filtro de {day.isoformat()}: {err_m.group(1) if err_m else r_cont[:200]}")

        self._post(ctx["timer_res"], "timer", uo=ctx["win_res"])
        raw_grid = self._get_data(ctx["grid"], "_dc=1&options=1&page=1&start=0&limit=500")
        try:
            payload = json.loads(raw_grid)
        except ValueError as exc:
            raise RuntimeError(f"GPSEC devolvió JSON inválido en el resumen: {raw_grid[:200]!r}") from exc

        # Cerrar la vista de resumen para poder hacer otra consulta limpia si hace falta
        try:
            self._post(ctx["btn_exit"], "click", f"this={ctx['btn_exit']}", uo=ctx["win_res"])
        except Exception:
            pass

        return parse_resumen_rows(payload)


def extract_odometer_dates_by_vehicle(fleet: dict[str, Any]) -> dict[str, list[tuple[date, float]]]:
    """Recopila todas las fechas con odómetro registrado por vehículo en Mantalia."""
    by_vehicle: dict[str, list[tuple[date, float]]] = {}

    def add(vid: Any, day_str: Any, odo: Any) -> None:
        if not vid or not day_str or odo is None:
            return
        try:
            d = date.fromisoformat(str(day_str)[:10])
            val = float(odo)
        except (TypeError, ValueError):
            return
        by_vehicle.setdefault(str(vid), []).append((d, val))

    for r in fleet.get("readings") or []:
        add(r.get("vehicleId"), r.get("readOn"), r.get("odometer"))
    for p in fleet.get("payments") or []:
        add(p.get("vehicleId"), p.get("paidOn"), p.get("odometer"))
    for e in fleet.get("expenses") or []:
        add(e.get("vehicleId"), e.get("spentOn"), e.get("odometer"))
    for rf in fleet.get("refuels") or []:
        add(rf.get("vehicleId"), rf.get("filledOn"), rf.get("odometer"))
    for ml in fleet.get("maintenanceLogs") or []:
        add(ml.get("vehicleId"), ml.get("performedOn"), ml.get("odometer"))
    for tr in fleet.get("trips") or []:
        add(tr.get("vehicleId"), tr.get("madeOn"), tr.get("odometer"))
    for ch in fleet.get("checklists") or []:
        add(ch.get("vehicleId"), ch.get("doneOn"), ch.get("odometer"))

    for entries in by_vehicle.values():
        entries.sort(key=lambda item: (item[0], item[1]))
    return by_vehicle


def match_device_to_vehicle(
    device_name: str,
    vehicles_by_plate: dict[str, dict[str, Any]],
    config: GpsecConfig,
) -> dict[str, Any] | None:
    norm = normalize_plate(device_name)
    if norm in config.exclude:
        return None
    mapped = config.plate_map.get(norm, norm)
    return vehicles_by_plate.get(mapped)


def find_payment_for_day(
    payments: list[dict[str, Any]],
    vehicle_id: str,
    day: date,
) -> dict[str, Any] | None:
    """Busca el registro de pago/ingreso del día para actualizar su odómetro.

    Ignora fletes (`freight: true`, que no son `EntryKind::Income`) y prefiere
    un pago regular sobre un abono a depósito. Si hay varios, toma el último del día.
    """
    day_iso = day.isoformat()
    candidates = [
        p
        for p in payments
        if str(p.get("vehicleId") or "") == vehicle_id
        and str(p.get("paidOn") or "")[:10] == day_iso
        and not p.get("freight")
    ]
    if not candidates:
        return None
    regular = [p for p in candidates if not p.get("isDeposit")]
    pool = regular or candidates
    pool.sort(key=lambda p: str(p.get("time") or ""))
    return pool[-1]


def find_visits_for_day(logs: list[dict[str, Any]], vehicle_id: str, day: date) -> tuple[str, ...]:
    """Ids de los registros de mantenimiento del día, sin repetir y en orden."""
    day_iso = day.isoformat()
    return tuple(
        dict.fromkeys(
            str(log["entryId"])
            for log in logs
            if str(log.get("vehicleId") or "") == vehicle_id
            and str(log.get("performedOn") or "")[:10] == day_iso
            and log.get("entryId")
        )
    )


def build_record_actions(
    visit_ids: tuple[str, ...],
    payment_id: str | None,
    logs: list[dict[str, Any]],
    payments: list[dict[str, Any]],
    odometer: float,
) -> list[dict[str, Any]]:
    """Acciones que ponen el odómetro en los registros del día sin cambiar nada más."""
    actions: list[dict[str, Any]] = []
    for visit_id in visit_ids:
        replaced = [log for log in logs if str(log.get("entryId") or "") == visit_id]
        actions.append(
            {
                "type": "visit/updated",
                "replaced": replaced,
                "logs": [{**log, "odometer": odometer} for log in replaced],
            }
        )
    if payment_id:
        payment = next(p for p in payments if str(p["id"]) == payment_id)
        actions.append({"type": "income/saved", "income": {**payment, "odometer": odometer}})
    return actions


def last_advance_day(entries: list[tuple[date, float]]) -> date | None:
    """Último día en que subió el odómetro.

    Un registro que solo repite el valor anterior (Mantalia muestra la última
    lectura en los mantenimientos sin odómetro) no cuenta como día al día.
    """
    last: date | None = None
    highest: float | None = None
    for day, odometer in sorted(entries):
        if highest is None or odometer > highest:
            last, highest = day, odometer
    return last


def plan_day_sync(
    day: date,
    gpsec_rows: list[GpsecDailyRow],
    vehicles: list[dict[str, Any]],
    payments: list[dict[str, Any]],
    odo_dates_by_vehicle: dict[str, list[tuple[date, float]]],
    running_odometers: dict[str, float],
    config: GpsecConfig,
    *,
    only_plates: set[str] | None = None,
    include_zero: bool = False,
    max_daily_km: float = DEFAULT_MAX_DAILY_KM,
    force: bool = False,
    maintenance_logs: list[dict[str, Any]] | None = None,
) -> list[SyncItem]:
    """Calcula qué registros actualizar con odómetro y cuáles omitir para un día dado."""
    vehicles_by_plate = {
        normalize_plate(str(v.get("plate") or "")): v
        for v in vehicles
        if str(v.get("plate") or "").strip()
    }
    day_iso = day.isoformat()
    items: list[SyncItem] = []

    for row in gpsec_rows:
        norm_dev = normalize_plate(row.device)
        if norm_dev in config.exclude:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate="-",
                    vehicle_id=None,
                    status="skipped",
                    reason="excluido en GPSEC_EXCLUDE",
                    distance_km=row.distance_km,
                    added_km=0,
                )
            )
            continue

        vehicle = match_device_to_vehicle(row.device, vehicles_by_plate, config)
        if vehicle is None:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate="-",
                    vehicle_id=None,
                    status="skipped",
                    reason="sin vehículo activo coincidente en Mantalia",
                    distance_km=row.distance_km,
                    added_km=0,
                )
            )
            continue

        plate = str(vehicle.get("plate") or "")
        if only_plates and normalize_plate(plate) not in only_plates:
            continue

        vid = str(vehicle["id"])
        prev_odo = running_odometers.get(vid, float(vehicle.get("odometer") or 0.0))
        existing_entries = odo_dates_by_vehicle.get(vid, [])
        on_day = [odo for d, odo in existing_entries if d == day]
        before_day = [odo for d, odo in existing_entries if d < day]
        after_day = [d for d, _ in existing_entries if d > day]

        # Un valor mayor que el de los días anteriores es una lectura real y se respeta.
        # Si solo repite el anterior, falta sumarle el recorrido del día.
        if on_day and (not before_day or max(on_day) > max(before_day)):
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="skipped",
                    reason=f"ya existe odómetro en Mantalia para {day_iso}",
                    distance_km=row.distance_km,
                    added_km=0,
                    previous_odometer=prev_odo,
                )
            )
            continue

        if after_day:
            latest_after = max(after_day).isoformat()
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="skipped",
                    reason=f"ya existe odómetro posterior en Mantalia ({latest_after})",
                    distance_km=row.distance_km,
                    added_km=0,
                    previous_odometer=prev_odo,
                )
            )
            continue

        added_km = ceil_km(row.distance_km)

        if added_km <= 0 and not include_zero:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="skipped",
                    reason=f"sin recorrido ({row.distance_km:.2f} km)",
                    distance_km=row.distance_km,
                    added_km=0,
                    previous_odometer=prev_odo,
                )
            )
            continue

        if row.distance_km > max_daily_km and not force:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="skipped",
                    reason=f"salto sospechoso ({row.distance_km:.2f} km > {max_daily_km:.0f} km; usa --forzar)",
                    distance_km=row.distance_km,
                    added_km=added_km,
                    previous_odometer=prev_odo,
                )
            )
            continue

        new_odo = round(prev_odo + added_km, 2)
        if float(new_odo).is_integer():
            new_odo = float(int(new_odo))

        payment = find_payment_for_day(payments, vid, day)
        visit_ids = find_visits_for_day(maintenance_logs or [], vid, day)
        if visit_ids:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="dry_run",
                    reason="actualizará odómetro del mantenimiento" + (" y del pago del día" if payment else " del día"),
                    distance_km=row.distance_km,
                    added_km=added_km,
                    previous_odometer=prev_odo,
                    new_odometer=new_odo,
                    action="update_records",
                    payment_id=str(payment["id"]) if payment else None,
                    visit_ids=visit_ids,
                )
            )
        elif payment is not None:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="dry_run",
                    reason="actualizará odómetro del pago del día",
                    distance_km=row.distance_km,
                    added_km=added_km,
                    previous_odometer=prev_odo,
                    new_odometer=new_odo,
                    action="patch_payment",
                    payment_id=str(payment["id"]),
                )
            )
        else:
            items.append(
                SyncItem(
                    day=day_iso,
                    device=row.device,
                    plate=plate,
                    vehicle_id=vid,
                    status="dry_run",
                    reason="creará lectura de odómetro (sin pago ni mantenimiento ese día)",
                    distance_km=row.distance_km,
                    added_km=added_km,
                    previous_odometer=prev_odo,
                    new_odometer=new_odo,
                    action="create_reading",
                    reading_id=deterministic_reading_id(vid, day_iso),
                )
            )
    return items


def resolve_target_days(
    today: date,
    *,
    single_date: str | None = None,
    date_from: str | None = None,
    date_to: str | None = None,
    pending: bool = False,
    max_days: int = 3,
    vehicles: list[dict[str, Any]] | None = None,
    payments: list[dict[str, Any]] | None = None,
    odo_dates_by_vehicle: dict[str, list[tuple[date, float]]] | None = None,
) -> list[date]:
    yesterday = today - timedelta(days=1)

    if single_date:
        d = date.fromisoformat(single_date)
        if d > today:
            sys.exit(f"La fecha {single_date} es futura (hoy en Mantalia es {today.isoformat()}).")
        return [d]

    if date_from or date_to:
        start = date.fromisoformat(date_from) if date_from else yesterday
        end = date.fromisoformat(date_to) if date_to else yesterday
        if start > end:
            sys.exit(f"--desde ({start}) no puede ser posterior a --hasta ({end}).")
        if end > today:
            sys.exit(f"--hasta ({end}) no puede ser futura (hoy en Mantalia es {today.isoformat()}).")
        days: list[date] = []
        cur = start
        while cur <= end:
            days.append(cur)
            cur += timedelta(days=1)
        return days

    if pending:
        window_start = yesterday - timedelta(days=max(max_days, 1) - 1)
        earliest_needed: date | None = None
        if vehicles and odo_dates_by_vehicle is not None:
            for v in vehicles:
                vid = str(v.get("id") or "")
                entries = odo_dates_by_vehicle.get(vid, [])
                last_day = last_advance_day(entries)
                candidate = (last_day + timedelta(days=1)) if last_day else yesterday
                if candidate < window_start:
                    candidate = window_start
                if candidate <= yesterday:
                    if earliest_needed is None or candidate < earliest_needed:
                        earliest_needed = candidate
        if earliest_needed is None:
            return []
        days = []
        cur = earliest_needed
        while cur <= yesterday:
            days.append(cur)
            cur += timedelta(days=1)
        return days

    return [yesterday]


def run_sync(
    gpsec_cfg: GpsecConfig,
    mantalia_base: str,
    mantalia_token: str,
    *,
    single_date: str | None = None,
    date_from: str | None = None,
    date_to: str | None = None,
    pending: bool = False,
    max_days: int = 3,
    only_plates: list[str] | None = None,
    dry_run: bool = False,
    include_zero: bool = False,
    max_daily_km: float = DEFAULT_MAX_DAILY_KM,
    force: bool = False,
) -> dict[str, Any]:
    _, health = mantalia_api.api_request(mantalia_base, mantalia_token, "GET", "/api/v1/health")
    today = date.fromisoformat(str(health["today"])[:10])
    _, fleet = mantalia_api.api_request(mantalia_base, mantalia_token, "GET", "/api/v1/fleet")

    vehicles: list[dict[str, Any]] = list(fleet.get("vehicles") or [])
    payments: list[dict[str, Any]] = list(fleet.get("payments") or [])
    maintenance_logs: list[dict[str, Any]] = list(fleet.get("maintenanceLogs") or [])
    odo_dates = extract_odometer_dates_by_vehicle(fleet)
    running_odos: dict[str, float] = {
        str(v["id"]): float(v.get("odometer") or 0.0) for v in vehicles
    }
    plates_filter = {normalize_plate(p) for p in only_plates} if only_plates else None

    target_vehicles = (
        [v for v in vehicles if normalize_plate(str(v.get("plate") or "")) in plates_filter]
        if plates_filter
        else vehicles
    )
    days = resolve_target_days(
        today,
        single_date=single_date,
        date_from=date_from,
        date_to=date_to,
        pending=pending,
        max_days=max_days,
        vehicles=target_vehicles,
        payments=payments,
        odo_dates_by_vehicle=odo_dates,
    )

    all_results: list[SyncItem] = []
    if not days:
        return {
            "today": today.isoformat(),
            "days": [],
            "dryRun": dry_run,
            "synced": 0,
            "skipped": 0,
            "errors": 0,
            "items": [],
        }

    with GpsecClient(gpsec_cfg) as gpsec:
        for day in days:
            rows = gpsec.query_daily_summary(day)
            planned = plan_day_sync(
                day,
                rows,
                vehicles,
                payments,
                odo_dates,
                running_odos,
                gpsec_cfg,
                only_plates=plates_filter,
                include_zero=include_zero,
                max_daily_km=max_daily_km,
                force=force,
                maintenance_logs=maintenance_logs,
            )
            for item in planned:
                if item.status != "dry_run" or not item.vehicle_id or item.new_odometer is None or not item.action:
                    all_results.append(item)
                    continue

                if dry_run:
                    # Simular avance de odómetro para días siguientes del mismo dry-run.
                    running_odos[item.vehicle_id] = item.new_odometer
                    odo_dates.setdefault(item.vehicle_id, []).append((day, item.new_odometer))
                    all_results.append(item)
                    continue

                try:
                    if item.action == "update_records":
                        mantalia_api.api_request(
                            mantalia_base,
                            mantalia_token,
                            "POST",
                            "/api/v1/actions",
                            payload=build_record_actions(
                                item.visit_ids, item.payment_id, maintenance_logs, payments, item.new_odometer
                            ),
                        )
                        reason = "mantenimiento" + (" y pago actualizados" if item.payment_id else " actualizado") + " con odómetro"
                    elif item.action == "patch_payment" and item.payment_id:
                        mantalia_api.api_request(
                            mantalia_base,
                            mantalia_token,
                            "PATCH",
                            f"/api/v1/payments/{item.payment_id}",
                            payload={"odometer": item.new_odometer},
                        )
                        reason = "pago actualizado con odómetro"
                    elif item.action == "create_reading" and item.reading_id:
                        _, resp = mantalia_api.api_request(
                            mantalia_base,
                            mantalia_token,
                            "POST",
                            "/api/v1/readings",
                            payload={
                                "id": item.reading_id,
                                "vehicleId": item.vehicle_id,
                                "readOn": item.day,
                                "odometer": item.new_odometer,
                            },
                            idempotency_key=item.reading_id,
                        )
                        repeated = bool(resp.get("repeated")) if isinstance(resp, dict) else False
                        reason = "lectura ya registrada (idempotente)" if repeated else "lectura creada (sin pago ni mantenimiento ese día)"
                    else:
                        continue

                    running_odos[item.vehicle_id] = item.new_odometer
                    odo_dates.setdefault(item.vehicle_id, []).append((day, item.new_odometer))
                    all_results.append(
                        SyncItem(
                            day=item.day,
                            device=item.device,
                            plate=item.plate,
                            vehicle_id=item.vehicle_id,
                            status="synced",
                            reason=reason,
                            distance_km=item.distance_km,
                            added_km=item.added_km,
                            previous_odometer=item.previous_odometer,
                            new_odometer=item.new_odometer,
                            action=item.action,
                            payment_id=item.payment_id,
                            reading_id=item.reading_id,
                            visit_ids=item.visit_ids,
                        )
                    )
                except SystemExit as exc:
                    all_results.append(
                        SyncItem(
                            day=item.day,
                            device=item.device,
                            plate=item.plate,
                            vehicle_id=item.vehicle_id,
                            status="error",
                            reason=str(exc),
                            distance_km=item.distance_km,
                            added_km=item.added_km,
                            previous_odometer=item.previous_odometer,
                            new_odometer=item.new_odometer,
                            action=item.action,
                            payment_id=item.payment_id,
                            reading_id=item.reading_id,
                            visit_ids=item.visit_ids,
                        )
                    )

    synced = sum(1 for i in all_results if i.status in ("synced", "dry_run"))
    skipped = sum(1 for i in all_results if i.status == "skipped")
    errors = sum(1 for i in all_results if i.status == "error")
    return {
        "today": today.isoformat(),
        "days": [d.isoformat() for d in days],
        "dryRun": dry_run,
        "synced": synced,
        "skipped": skipped,
        "errors": errors,
        "items": [i.__dict__ for i in all_results],
    }


def _fmt_odo(val: float | None) -> str:
    if val is None:
        return "-"
    if float(val).is_integer():
        return f"{int(val):,}".replace(",", ".")
    return f"{val:,.1f}".replace(",", ".")


def print_sync_report(report: dict[str, Any]) -> None:
    mode = "SIMULACIÓN (--dry-run)" if report["dryRun"] else "APLICADO"
    days_label = ", ".join(report["days"]) if report["days"] else "ninguno pendiente"
    print(f"GPSEC → Mantalia [{mode}] · Hoy: {report['today']} · Días: {days_label}")
    if not report["items"]:
        print("  Sin novedades: todas las motos ya están al día.")
        return
    for item in report["items"]:
        status = item["status"].upper()
        plate = item["plate"] if item["plate"] != "-" else item["device"]
        if item["new_odometer"] is not None:
            print(
                f"  [{status:7}] {item['day']} · {plate:10} "
                f"+{item['added_km']} km ({item['distance_km']:.2f} km) · "
                f"{_fmt_odo(item['previous_odometer'])} → {_fmt_odo(item['new_odometer'])} km · {item['reason']}"
            )
        else:
            print(
                f"  [{status:7}] {item['day']} · {plate:10} "
                f"({item['distance_km']:.2f} km) · {item['reason']}"
            )
    print(
        f"Resumen: {report['synced']} {'por actualizar' if report['dryRun'] else 'actualizados'}, "
        f"{report['skipped']} omitidos, {report['errors']} errores."
    )


def seconds_until_next_run(hour: int, minute: int, tz_name: str, now: datetime | None = None) -> tuple[float, datetime]:
    try:
        tz = ZoneInfo(tz_name)
    except ZoneInfoNotFoundError:
        # Fallback UTC-5 (Colombia) si el contenedor no trae tzdata
        tz = timezone(timedelta(hours=-5)) if tz_name == "America/Bogota" else timezone.utc
    current = now.astimezone(tz) if now else datetime.now(tz)
    target = current.replace(hour=hour, minute=minute, second=0, microsecond=0)
    if target <= current:
        target += timedelta(days=1)
    return max((target - current).total_seconds(), 1.0), target


def run_daemon(
    gpsec_cfg: GpsecConfig,
    mantalia_base: str,
    mantalia_token: str,
    *,
    run_time: str,
    tz_name: str,
    max_days: int,
    run_immediately: bool,
    only_plates: list[str] | None,
    include_zero: bool,
    max_daily_km: float,
) -> None:
    try:
        hh_str, mm_str = run_time.split(":", 1)
        hour, minute = int(hh_str), int(mm_str)
        if not (0 <= hour <= 23 and 0 <= minute <= 59):
            raise ValueError
    except ValueError:
        sys.exit(f"Hora inválida {run_time!r}. Usa formato HH:MM (ej. 01:05).")

    stop = False

    def _handle_stop(signum: int, _frame: Any) -> None:
        nonlocal stop
        stop = True
        print(f"[demonio] Señal {signum} recibida, cerrando...", flush=True)

    signal.signal(signal.SIGTERM, _handle_stop)
    signal.signal(signal.SIGINT, _handle_stop)

    def execute_once() -> None:
        try:
            report = run_sync(
                gpsec_cfg,
                mantalia_base,
                mantalia_token,
                pending=True,
                max_days=max_days,
                only_plates=only_plates,
                dry_run=False,
                include_zero=include_zero,
                max_daily_km=max_daily_km,
            )
            print_sync_report(report)
            sys.stdout.flush()
        except Exception as exc:
            print(f"[demonio] Error en sincronización: {exc}", file=sys.stderr, flush=True)

    if run_immediately:
        print("[demonio] Ejecutando sincronización inicial...", flush=True)
        execute_once()

    while not stop:
        wait_s, next_dt = seconds_until_next_run(hour, minute, tz_name)
        print(f"[demonio] Próxima sincronización: {next_dt.isoformat()} (en {int(wait_s)} s)", flush=True)
        deadline = time.monotonic() + wait_s
        while not stop and time.monotonic() < deadline:
            time.sleep(min(30.0, max(deadline - time.monotonic(), 0.1)))
        if stop:
            break
        execute_once()


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(
        prog="gpsec_sync.py",
        description="Sincroniza odómetros diarios desde GPSEC hacia Mantalia (API v1).",
    )
    p.add_argument("--gpsec-env", type=Path, help="Ruta a archivo .env de GPSEC (por defecto .local/gpsec.env)")
    p.add_argument("--url", help="URL de Mantalia (sobrescribe MANTALIA_API_URL)")
    p.add_argument("--local", action="store_true", help="Usa el servidor local de .local/local.env en vez de producción")
    sub = p.add_subparsers(dest="cmd", required=True)

    dev = sub.add_parser("dispositivos", help="Lista dispositivos en GPSEC y su emparejamiento con Mantalia")
    dev.add_argument("--json", action="store_true", help="Salida en JSON")

    con = sub.add_parser("consultar", help="Consulta el recorrido diario en GPSEC sin tocar Mantalia")
    con.add_argument("--fecha", help="Fecha AAAA-MM-DD (por defecto ayer)")
    con.add_argument("--placa", action="append", help="Filtrar por dispositivo/placa (repetible)")
    con.add_argument("--json", action="store_true", help="Salida en JSON")

    syn = sub.add_parser("sincronizar", help="Actualiza el pago del día o crea lectura de odómetro usando GPSEC")
    syn.add_argument("--fecha", help="Fecha única AAAA-MM-DD (por defecto ayer)")
    syn.add_argument("--desde", help="Fecha inicial AAAA-MM-DD para sincronizar un rango")
    syn.add_argument("--hasta", help="Fecha final AAAA-MM-DD para sincronizar un rango")
    syn.add_argument("--pendientes", action="store_true", help="Pone al día los días faltantes hasta ayer")
    syn.add_argument("--max-dias", type=int, default=3, help="Tope de días hacia atrás para --pendientes (por defecto 3)")
    syn.add_argument("--placa", action="append", help="Limitar a una o más placas (repetible)")
    syn.add_argument("--dry-run", action="store_true", help="Muestra qué cambios se harían sin escribir en Mantalia")
    syn.add_argument("--incluir-cero", action="store_true", help="Actualizar incluso si recorrió 0 km")
    syn.add_argument("--max-km-dia", type=float, default=DEFAULT_MAX_DAILY_KM, help="Límite anti-salto por día (default 1200)")
    syn.add_argument("--forzar", action="store_true", help="Ignorar la protección de salto diario máximo")
    syn.add_argument("--json", action="store_true", help="Salida en JSON")

    dmn = sub.add_parser("demonio", help="Corre en bucle diario (ideal para contenedor Docker en el VPS)")
    dmn.add_argument("--hora", default="01:05", help="Hora diaria HH:MM en la zona horaria indicada (default 01:05)")
    dmn.add_argument("--zona", default="America/Bogota", help="Zona horaria IANA (default America/Bogota)")
    dmn.add_argument("--max-dias", type=int, default=3, help="Días máximos a recuperar si hubo caída (default 3)")
    dmn.add_argument("--al-iniciar", action="store_true", help="Ejecuta una pasada apenas arranca el proceso")
    dmn.add_argument("--placa", action="append", help="Limitar a una o más placas (repetible)")
    dmn.add_argument("--incluir-cero", action="store_true", help="Actualizar el pago incluso si recorrió 0 km")
    dmn.add_argument("--max-km-dia", type=float, default=DEFAULT_MAX_DAILY_KM, help="Límite anti-salto por día")

    return p


def main(argv: list[str] | None = None) -> None:
    parser = build_parser()
    args = parser.parse_args(argv)
    gpsec_cfg = resolve_gpsec_config(args.gpsec_env)

    if args.cmd == "consultar":
        target_day = date.fromisoformat(args.fecha) if args.fecha else (date.today() - timedelta(days=1))
        filter_names = set(args.placa) if args.placa else None
        with GpsecClient(gpsec_cfg) as gpsec:
            rows = gpsec.query_daily_summary(target_day, device_names=filter_names)
        if args.json:
            mantalia_api.print_json({"date": target_day.isoformat(), "rows": [r.__dict__ for r in rows]})
            return
        print(f"GPSEC · Resumen de operación · {target_day.isoformat()} ({len(rows)} dispositivos)")
        for r in rows:
            odo_info = ""
            if r.odo_start_km is not None and r.odo_end_km is not None:
                odo_info = f" · odo GPSEC {r.odo_start_km:.1f} → {r.odo_end_km:.1f} km"
            print(
                f"  {r.device:12} {r.distance_km:7.2f} km (↑ {ceil_km(r.distance_km):3d} km) · "
                f"{r.started_at} → {r.ended_at}{odo_info}"
            )
        return

    base, token = mantalia_api.resolve_config(args.url, local=args.local)

    if args.cmd == "dispositivos":
        _, vdata = mantalia_api.api_request(base, token, "GET", "/api/v1/vehicles", query={"active": "true"})
        vehicles = list(vdata.get("vehicles") or [])
        by_plate = {normalize_plate(str(v.get("plate") or "")): v for v in vehicles if v.get("plate")}
        with GpsecClient(gpsec_cfg) as gpsec:
            devices = gpsec.list_devices()
        rows_out = []
        for dev_id, dev_name in devices:
            veh = match_device_to_vehicle(dev_name, by_plate, gpsec_cfg)
            rows_out.append(
                {
                    "gpsecId": dev_id,
                    "gpsecDevice": dev_name,
                    "excluded": normalize_plate(dev_name) in gpsec_cfg.exclude,
                    "mantaliaVehicleId": veh["id"] if veh else None,
                    "mantaliaPlate": veh["plate"] if veh else None,
                    "mantaliaOdometer": veh["odometer"] if veh else None,
                }
            )
        if args.json:
            mantalia_api.print_json({"devices": rows_out})
            return
        print(f"Dispositivos GPSEC ({len(rows_out)}) vs Mantalia ({len(vehicles)} activos):")
        for r in rows_out:
            if r["excluded"]:
                status = "EXCLUIDO"
            elif r["mantaliaVehicleId"]:
                status = f"→ {r['mantaliaPlate']} (actual: {_fmt_odo(r['mantaliaOdometer'])} km)"
            else:
                status = "sin coincidencia en Mantalia"
            print(f"  [{r['gpsecId']}] {r['gpsecDevice']:14} {status}")
        return

    if args.cmd == "sincronizar":
        report = run_sync(
            gpsec_cfg,
            base,
            token,
            single_date=args.fecha,
            date_from=args.desde,
            date_to=args.hasta,
            pending=args.pendientes,
            max_days=args.max_dias,
            only_plates=args.placa,
            dry_run=args.dry_run,
            include_zero=args.incluir_cero,
            max_daily_km=args.max_km_dia,
            force=args.forzar,
        )
        if args.json:
            mantalia_api.print_json(report)
        else:
            print_sync_report(report)
        if report["errors"] > 0:
            sys.exit(1)
        return

    if args.cmd == "demonio":
        run_daemon(
            gpsec_cfg,
            base,
            token,
            run_time=args.hora,
            tz_name=args.zona,
            max_days=args.max_dias,
            run_immediately=args.al_iniciar,
            only_plates=args.placa,
            include_zero=args.incluir_cero,
            max_daily_km=args.max_km_dia,
        )


if __name__ == "__main__":
    main()
