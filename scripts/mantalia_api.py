"""Cliente CLI local para la API v1 de Mantalia (sin dependencias externas).

Carga automáticamente MANTALIA_API_URL y MANTALIA_API_TOKEN desde el entorno o
desde `.local/api.env` (ignorado por Git). Ejemplos:

    python -X utf8 scripts/mantalia_api.py check
    python -X utf8 scripts/mantalia_api.py resumen
    python -X utf8 scripts/mantalia_api.py exportar .local/fleet.json
    python -X utf8 scripts/mantalia_api.py vehiculos listar --todos
    python -X utf8 scripts/mantalia_api.py pagos crear --vehiculo <uuid> --monto 35000 --metodo cash
    python -X utf8 scripts/mantalia_api.py acciones .local/lote.json --dry-run
    python -X utf8 scripts/mantalia_api.py acciones .local/lote.json
"""

from __future__ import annotations

import argparse
import json
import mimetypes
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid
from pathlib import Path
from typing import Any

REPO_ROOT = Path(__file__).resolve().parent.parent
DEFAULT_ENV_FILES = (
    REPO_ROOT / ".local" / "api.env",
    REPO_ROOT / ".env.api",
)
# El servidor de este equipo: lo crea scripts/entorno_local.py.
LOCAL_ENV_FILE = REPO_ROOT / ".local" / "local.env"


def load_local_env(paths: tuple[Path, ...] = DEFAULT_ENV_FILES) -> dict[str, str]:
    """Lee pares CLAVE=VALOR de archivos locales sin sobrescribir variables de entorno."""
    loaded: dict[str, str] = {}
    for path in paths:
        if not path.is_file():
            continue
        for raw_line in path.read_text(encoding="utf-8").splitlines():
            line = raw_line.strip()
            if not line or line.startswith("#") or "=" not in line:
                continue
            key, value = line.split("=", 1)
            key = key.strip()
            value = value.strip()
            if len(value) >= 2 and value[0] == value[-1] and value[0] in ("'", '"'):
                value = value[1:-1]
            if key and key not in loaded:
                loaded[key] = value
    return loaded


def resolve_config(base_override: str | None = None, local: bool = False) -> tuple[str, str]:
    if local:
        # Sin mirar el entorno ni api.env: con --local nunca se llega a producción.
        env = load_local_env((LOCAL_ENV_FILE,))
        if not env.get("MANTALIA_API_URL") or not env.get("MANTALIA_API_TOKEN"):
            sys.exit("Falta .local/local.env. Enciende el entorno con scripts/entorno_local.py.")
        return env["MANTALIA_API_URL"].rstrip("/"), env["MANTALIA_API_TOKEN"]
    file_env = load_local_env()
    base = (
        base_override
        or os.environ.get("MANTALIA_API_URL")
        or file_env.get("MANTALIA_API_URL")
        or "http://127.0.0.1:3000"
    ).rstrip("/")
    token = (os.environ.get("MANTALIA_API_TOKEN") or file_env.get("MANTALIA_API_TOKEN") or "").strip()
    if not token:
        sys.exit(
            "Falta MANTALIA_API_TOKEN. Configúralo en el entorno o en .local/api.env "
            "(crea la clave en Mantalia → Configuración → API)."
        )
    return base, token


def build_multipart_file(field_name: str, file_path: Path) -> tuple[bytes, str]:
    boundary = f"----MantaliaBoundary{uuid.uuid4().hex}"
    content_type = mimetypes.guess_type(file_path.name)[0] or "application/octet-stream"
    file_bytes = file_path.read_bytes()
    safe_name = file_path.name.replace('"', "")
    body = b"".join(
        [
            f"--{boundary}\r\n".encode("utf-8"),
            f'Content-Disposition: form-data; name="{field_name}"; filename="{safe_name}"\r\n'.encode("utf-8"),
            f"Content-Type: {content_type}\r\n\r\n".encode("utf-8"),
            file_bytes,
            f"\r\n--{boundary}--\r\n".encode("utf-8"),
        ]
    )
    return body, f"multipart/form-data; boundary={boundary}"


def api_request(
    base: str,
    token: str,
    method: str,
    path: str,
    *,
    query: dict[str, Any] | None = None,
    payload: Any = None,
    idempotency_key: str | None = None,
    raw_body: bytes | None = None,
    content_type: str | None = None,
    timeout: int = 60,
    max_retries: int = 4,
    binary: bool = False,
) -> tuple[int, Any]:
    route = path if path.startswith("/") else f"/{path}"
    if query:
        filtered = {k: str(v) for k, v in query.items() if v is not None and str(v) != ""}
        if filtered:
            sep = "&" if "?" in route else "?"
            route = f"{route}{sep}{urllib.parse.urlencode(filtered)}"

    headers: dict[str, str] = {
        "Authorization": f"Bearer {token}",
        "Accept": "application/json",
        "User-Agent": "mantalia-cli/1",
    }
    data: bytes | None = raw_body
    if payload is not None:
        data = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        headers["Content-Type"] = "application/json"
    elif content_type:
        headers["Content-Type"] = content_type

    if method.upper() == "POST":
        headers["Idempotency-Key"] = idempotency_key or str(uuid.uuid4())

    url = f"{base}{route}"
    for attempt in range(max_retries + 1):
        req = urllib.request.Request(url, data=data, method=method.upper(), headers=headers)
        try:
            with urllib.request.urlopen(req, timeout=timeout) as resp:
                status = resp.status
                raw = resp.read()
                if binary:
                    return status, raw
                if not raw:
                    return status, None
                try:
                    return status, json.loads(raw.decode("utf-8"))
                except ValueError:
                    return status, raw.decode("utf-8", "replace")
        except urllib.error.HTTPError as exc:
            if exc.code in (429, 503) and attempt < max_retries:
                wait = int(exc.headers.get("Retry-After") or 5)
                exc.close()
                time.sleep(min(max(wait, 1), 60))
                continue
            detail = exc.read().decode("utf-8", "replace")
            exc.close()
            try:
                parsed = json.loads(detail)
                if isinstance(parsed, dict) and "error" in parsed:
                    err = parsed["error"]
                    msg = err.get("message", detail) if isinstance(err, dict) else str(err)
                    sys.exit(f"Error HTTP {exc.code} en {method.upper()} {route}: {msg}")
            except ValueError:
                pass
            sys.exit(f"Error HTTP {exc.code} en {method.upper()} {route}: {detail}")
        except urllib.error.URLError as exc:
            sys.exit(f"No se pudo conectar con {base}: {exc.reason}")
    sys.exit(f"Se agotaron los reintentos en {method.upper()} {route}.")


def print_json(data: Any) -> None:
    print(json.dumps(data, ensure_ascii=False, indent=2))


def parse_json_arg(json_str: str | None, file_path: Path | None) -> Any:
    if json_str is not None and file_path is not None:
        sys.exit("Usa solo --json o --file, no ambos a la vez.")
    if file_path is not None:
        return json.loads(file_path.read_text(encoding="utf-8"))
    if json_str is not None:
        return json.loads(json_str)
    return None


def sent_fields(args: argparse.Namespace, fields: dict[str, str]) -> dict[str, Any]:
    """El cuerpo de un PATCH: lo de --json más las opciones usadas. Un texto vacío se envía tal cual."""
    payload = json.loads(args.raw_json) if getattr(args, "raw_json", None) else {}
    for option, key in fields.items():
        value = getattr(args, option)
        if value is not None:
            payload[key] = value
    if not payload:
        sys.exit("Indica al menos un cambio.")
    return payload


# Recursos que se manejan igual: comando → (ruta, ayuda). Se crean y corrigen con --json o --file.
JSON_RESOURCES = {
    "checklists": ("checklists", "Gestionar checklists diligenciados"),
    "formularios": ("checklist-forms", "Gestionar plantillas de checklist"),
    "usuarios": ("members", "Gestionar usuarios y su acceso"),
    "perfiles": ("profiles", "Gestionar perfiles de permisos"),
}


def validate_actions_list(actions: Any) -> list[str]:
    errors: list[str] = []
    if not isinstance(actions, list) or not actions:
        return ["El archivo debe ser una lista JSON no vacía de acciones."]
    for idx, item in enumerate(actions):
        if not isinstance(item, dict) or not isinstance(item.get("type"), str) or not item["type"].strip():
            errors.append(f"Acción #{idx + 1}: falta el campo de texto 'type'.")
    return errors


def format_summary_text(data: dict[str, Any]) -> str:
    counts = data.get("counts", {})
    month = data.get("month", {})
    currency = data.get("currency", "")
    lines = [
        f"Cuenta: {data.get('account')} · Hoy: {data.get('today')} · Moneda: {currency}",
        (
            f"Flota: {counts.get('activeVehicles', 0)} activos, "
            f"{counts.get('inactiveVehicles', 0)} inactivos, "
            f"{counts.get('drivers', 0)} conductores, "
            f"{counts.get('openContracts', 0)} contratos abiertos"
        ),
        (
            f"Mes {month.get('year')}-{int(month.get('month', 0)):02d}: "
            f"pagos {month.get('paymentsTotal', 0):,.0f} {currency} · "
            f"gastos {month.get('expensesTotal', 0):,.0f} · "
            f"repostajes {month.get('refuelsTotal', 0):,.0f} · "
            f"mantenimiento {month.get('maintenanceTotal', 0):,.0f}"
        ),
        "",
        "Vehículos activos:",
    ]
    for v in data.get("vehicles", []):
        driver = v.get("driverName") or "Sin conductor"
        lines.append(
            f"  - {v['plate']} ({v['brand']} {v['model']}) | {v['status']} | "
            f"{v['odometer']:g} {v['distanceUnit']} | {driver} | id={v['id']}"
        )
    alerts = data.get("alerts", {})
    doc_alerts = alerts.get("documents", [])
    plan_alerts = alerts.get("maintenance", [])
    if doc_alerts:
        lines.append("\nAlertas de documentos:")
        for d in doc_alerts:
            lines.append(
                f"  - [{d['status']}] {d['plate']} · {d['type']} vence {d['expiresOn']} ({d['daysLeft']} días)"
            )
    if plan_alerts:
        lines.append("\nAlertas de mantenimiento:")
        for p in plan_alerts:
            svc = p.get("service", {})
            label = svc.get("name") or svc.get("service") or "Servicio"
            lines.append(
                f"  - [{p['status']}] {p['plate']} · {label} (fecha={p.get('dueOn')}, km={p.get('dueKm')})"
            )
    if not doc_alerts and not plan_alerts:
        lines.append("\nSin alertas de documentos ni mantenimientos.")
    return "\n".join(lines)


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description="Cliente CLI para la API v1 de Mantalia")
    target = p.add_mutually_exclusive_group()
    target.add_argument("--local", action="store_true", help="Usa el servidor de este equipo (.local/local.env)")
    target.add_argument("--base", help="URL base del servidor (por defecto MANTALIA_API_URL o .local/api.env)")
    p.add_argument("--idempotency-key", help="UUID explícito para encabezado Idempotency-Key en POST")
    sub = p.add_subparsers(dest="cmd", required=True)

    sub.add_parser("check", help="Verifica autenticación, cuenta y permisos")

    res = sub.add_parser("resumen", help="Resumen operativo de la flota y alertas")
    res.add_argument("--json", action="store_true", help="Devuelve JSON en lugar de texto legible")

    exp = sub.add_parser("exportar", help="Exporta /api/v1/fleet completo a un JSON local")
    exp.add_argument("archivo", nargs="?", type=Path, default=REPO_ROOT / ".local" / "fleet.json")

    # Vehículos
    veh = sub.add_parser("vehiculos", help="Gestionar vehículos")
    vsub = veh.add_subparsers(dest="action", required=True)
    vl = vsub.add_parser("listar")
    vl.add_argument("--todos", action="store_true", help="Incluye inactivos")
    vl.add_argument("--inactivos", action="store_true", help="Solo inactivos")
    vl.add_argument("--q", help="Filtrar por placa, marca o modelo")
    vv = vsub.add_parser("ver")
    vv.add_argument("id")
    vc = vsub.add_parser("crear")
    vc.add_argument("--placa", dest="plate")
    vc.add_argument("--nombre", dest="name")
    vc.add_argument("--marca", dest="brand", required=True)
    vc.add_argument("--modelo", dest="model", required=True)
    vc.add_argument("--tipo", dest="vehicle_type", default="car")
    vc.add_argument("--anio", dest="year", type=int)
    vc.add_argument("--color", help="Color en formato #rrggbb")
    vc.add_argument("--odometro", dest="odometer", type=float, default=0.0)
    vc.add_argument("--unidad", dest="distance_unit", choices=("km", "mi", "h"))
    vc.add_argument("--combustible", dest="fuel_kind", default="liquid")
    vc.add_argument("--combustible2", dest="second_fuel_kind")
    vc.add_argument("--propiedad", dest="ownership", default="own")
    vc.add_argument("--notas", dest="notes")
    ve = vsub.add_parser("editar")
    ve.add_argument("id")
    ve.add_argument("--placa", dest="plate")
    ve.add_argument("--nombre", dest="name")
    ve.add_argument("--marca", dest="brand")
    ve.add_argument("--modelo", dest="model")
    ve.add_argument("--anio", dest="year", type=int)
    ve.add_argument("--color", help="Color en formato #rrggbb; vacío lo quita")
    ve.add_argument("--notas", dest="notes")
    ve.add_argument("--json", dest="raw_json")
    va = vsub.add_parser("activar")
    va.add_argument("id")
    vd = vsub.add_parser("desactivar")
    vd.add_argument("id")
    vdel = vsub.add_parser("borrar")
    vdel.add_argument("id")

    # Conductores
    drv = sub.add_parser("conductores", help="Gestionar conductores")
    dsub = drv.add_subparsers(dest="action", required=True)
    dl = dsub.add_parser("listar")
    dl.add_argument("--q")
    dv = dsub.add_parser("ver")
    dv.add_argument("id")
    dc = dsub.add_parser("crear")
    dc.add_argument("--nombre", required=True)
    dc.add_argument("--documento", default="")
    dc.add_argument("--telefono", default="")
    dc.add_argument("--categoria", default="")
    dc.add_argument("--vence-licencia")
    de = dsub.add_parser("editar")
    de.add_argument("id")
    de.add_argument("--nombre")
    de.add_argument("--documento")
    de.add_argument("--telefono")
    de.add_argument("--categoria")
    de.add_argument("--vence-licencia")
    ddel = dsub.add_parser("borrar")
    ddel.add_argument("id")

    # Contratos
    con = sub.add_parser("contratos", help="Gestionar contratos")
    csub = con.add_subparsers(dest="action", required=True)
    cl = csub.add_parser("listar")
    cl.add_argument("--vehiculo")
    cl.add_argument("--conductor")
    cl.add_argument("--estado", choices=("open", "closed", "all"), default="all")
    cv = csub.add_parser("ver")
    cv.add_argument("id")
    cc = csub.add_parser("crear")
    cc.add_argument("--json", dest="raw_json")
    cc.add_argument("--file", type=Path)
    ce = csub.add_parser("editar")
    ce.add_argument("id")
    ce.add_argument("--json", dest="raw_json")
    ce.add_argument("--file", type=Path)
    ccl = csub.add_parser("cerrar")
    ccl.add_argument("id")
    ccl.add_argument("--fecha", required=True, help="AAAA-MM-DD")
    cre = csub.add_parser("reabrir", help="Vuelve a abrir un contrato cerrado")
    cre.add_argument("id")
    cdel = csub.add_parser("borrar", help="Elimina un contrato que no tiene pagos")
    cdel.add_argument("id")
    ccha = csub.add_parser("cobro-agregar", help="Agrega o corrige un cobro adicional en un contrato (abierto o cerrado)")
    ccha.add_argument("id", help="UUID del contrato")
    ccha.add_argument("--fecha", required=True, help="AAAA-MM-DD (puede ser anterior al inicio del contrato)")
    ccha.add_argument("--monto", type=float, required=True)
    ccha.add_argument("--motivo", required=True)
    ccha.add_argument("--cobro-id", help="Identificador opcional (para actualizar o usar id fijo)")
    cchd = csub.add_parser("cobro-borrar", help="Elimina un cobro adicional de un contrato")
    cchd.add_argument("id", help="UUID del contrato")
    cchd.add_argument("cobro_id", help="Identificador del cobro adicional")

    # Pagos
    pay = sub.add_parser("pagos", help="Gestionar pagos e ingresos")
    psub = pay.add_subparsers(dest="action", required=True)
    pl = psub.add_parser("listar")
    pl.add_argument("--vehiculo")
    pl.add_argument("--contrato")
    pl.add_argument("--desde")
    pl.add_argument("--hasta")
    pc = psub.add_parser("crear")
    pc.add_argument("--vehiculo", required=True)
    pc.add_argument("--contrato")
    pc.add_argument("--conductor")
    pc.add_argument("--monto", type=float, required=True)
    pc.add_argument("--fecha")
    pc.add_argument("--metodo", choices=("cash", "transfer"))
    pc.add_argument("--tipo-ingreso", default="")
    pc.add_argument("--metodo-pago", default="")
    pc.add_argument("--referencia")
    pc.add_argument("--odometro", type=float)
    pc.add_argument("--deposito", action="store_true")
    pc.add_argument("--nota")
    pe = psub.add_parser("editar")
    pe.add_argument("id")
    pe.add_argument("--json", dest="raw_json", required=True)
    psub.add_parser("ver").add_argument("id")
    pmv = psub.add_parser("mover", help="Pasa un pago a otro contrato del mismo vehículo, o lo deja sin contrato")
    pmv.add_argument("id")
    pmv_to = pmv.add_mutually_exclusive_group(required=True)
    pmv_to.add_argument("--contrato")
    pmv_to.add_argument("--sin-contrato", action="store_true")
    pmv.add_argument("--deposito", action="store_true", help="Cuenta como abono al depósito")
    pdel = psub.add_parser("borrar")
    pdel.add_argument("id")

    # Gastos
    exp_cmd = sub.add_parser("gastos", help="Gestionar gastos")
    esub = exp_cmd.add_subparsers(dest="action", required=True)
    el = esub.add_parser("listar")
    el.add_argument("--vehiculo")
    el.add_argument("--desde")
    el.add_argument("--hasta")
    ec = esub.add_parser("crear")
    ec.add_argument("--vehiculo", required=True)
    ec.add_argument("--concepto", required=True)
    ec.add_argument("--monto", type=float, required=True)
    ec.add_argument("--fecha")
    ec.add_argument("--odometro", type=float)
    ec.add_argument("--lugar", default="")
    ec.add_argument("--metodo-pago", default="")
    ec.add_argument("--descuento", type=float, default=0.0)
    ec.add_argument("--nota")
    ee = esub.add_parser("editar")
    ee.add_argument("id")
    ee.add_argument("--json", dest="raw_json", required=True)
    esub.add_parser("ver").add_argument("id")
    edel = esub.add_parser("borrar")
    edel.add_argument("id")

    # Repostajes
    ref = sub.add_parser("repostajes", help="Gestionar repostajes")
    rsub = ref.add_subparsers(dest="action", required=True)
    rl = rsub.add_parser("listar")
    rl.add_argument("--vehiculo")
    rl.add_argument("--desde")
    rl.add_argument("--hasta")
    rc = rsub.add_parser("crear")
    rc.add_argument("--json", dest="raw_json")
    rc.add_argument("--file", type=Path)
    rsub.add_parser("ver").add_argument("id")
    red = rsub.add_parser("editar")
    red.add_argument("id")
    red.add_argument("--json", dest="raw_json", required=True)
    rdel = rsub.add_parser("borrar")
    rdel.add_argument("id")

    # Mantenimiento
    mnt = sub.add_parser("mantenimiento", help="Gestionar visitas y servicios de mantenimiento")
    msub = mnt.add_subparsers(dest="action", required=True)
    ml = msub.add_parser("listar")
    ml.add_argument("--vehiculo")
    ml.add_argument("--desde")
    ml.add_argument("--hasta")
    mc = msub.add_parser("crear")
    mc.add_argument("--vehiculo", required=True)
    mc.add_argument("--odometro", type=float, required=True)
    mc.add_argument("--servicio", default="other", help="oil_change, brakes, tires, drivetrain, battery, general_inspection u other")
    mc.add_argument("--nombre-servicio", help="Nombre personalizado cuando servicio=other")
    mc.add_argument("--costo", type=float, required=True)
    mc.add_argument("--taller", default="")
    mc.add_argument("--fecha")
    mc.add_argument("--nota")
    msub.add_parser("ver").add_argument("entry_id")
    med = msub.add_parser("editar", help="Corrige una visita; para cambiar sus servicios, usa --json con items")
    med.add_argument("entry_id")
    med.add_argument("--fecha")
    med.add_argument("--odometro", type=float)
    med.add_argument("--taller")
    med.add_argument("--descuento", type=float)
    med.add_argument("--json", dest="raw_json")
    mdel = msub.add_parser("borrar")
    mdel.add_argument("entry_id")

    # Planes
    pln = sub.add_parser("planes", help="Gestionar planes y recordatorios")
    plsub = pln.add_subparsers(dest="action", required=True)
    pll = plsub.add_parser("listar")
    pll.add_argument("--vehiculo")
    plc = plsub.add_parser("crear")
    plc.add_argument("--json", dest="raw_json")
    plc.add_argument("--file", type=Path)
    ple = plsub.add_parser("editar")
    ple.add_argument("id")
    ple.add_argument("--json", dest="raw_json", required=True)
    plsub.add_parser("ver").add_argument("id")
    pldel = plsub.add_parser("borrar")
    pldel.add_argument("id")

    # Documentos
    doc = sub.add_parser("documentos", help="Gestionar documentos vehiculares")
    docsub = doc.add_subparsers(dest="action", required=True)
    docl = docsub.add_parser("listar")
    docl.add_argument("--vehiculo")
    docl.add_argument("--tipo")
    docc = docsub.add_parser("crear")
    docc.add_argument("--vehiculo", required=True)
    docc.add_argument("--tipo", required=True, choices=("soat", "technical_inspection", "insurance", "operation_card"))
    docc.add_argument("--vence", required=True, help="AAAA-MM-DD")
    docc.add_argument("--expedido", help="AAAA-MM-DD (por defecto hoy)")
    docc.add_argument("--numero", default="")
    docc.add_argument("--entidad", default="")
    docc.add_argument("--costo", type=float, default=0.0)
    docsub.add_parser("ver").add_argument("id")
    doce = docsub.add_parser("editar", help="Corrige un documento; el costo corrige también su gasto")
    doce.add_argument("id")
    doce.add_argument("--tipo", choices=("soat", "technical_inspection", "insurance", "operation_card"))
    doce.add_argument("--vence", help="AAAA-MM-DD")
    doce.add_argument("--expedido", help="AAAA-MM-DD")
    doce.add_argument("--numero")
    doce.add_argument("--entidad")
    doce.add_argument("--costo", type=float, help="0 borra el gasto")
    docdel = docsub.add_parser("borrar", help="Elimina el documento y su gasto")
    docdel.add_argument("id")
    docdel.add_argument("--conservar-gasto", action="store_true")

    # Lecturas
    rd = sub.add_parser("lecturas", help="Gestionar lecturas de odómetro")
    rdsub = rd.add_subparsers(dest="action", required=True)
    rdl = rdsub.add_parser("listar")
    rdl.add_argument("--vehiculo")
    rdc = rdsub.add_parser("crear")
    rdc.add_argument("--vehiculo", required=True)
    rdc.add_argument("--odometro", type=float, required=True)
    rdc.add_argument("--fecha")
    rdsub.add_parser("ver").add_argument("id")
    rde = rdsub.add_parser("editar")
    rde.add_argument("id")
    rde.add_argument("--odometro", type=float)
    rde.add_argument("--fecha")
    rddel = rdsub.add_parser("borrar")
    rddel.add_argument("id")

    # Rutas
    tr = sub.add_parser("rutas", help="Gestionar rutas recorridas")
    trsub = tr.add_subparsers(dest="action", required=True)
    trl = trsub.add_parser("listar")
    trl.add_argument("--vehiculo")
    trc = trsub.add_parser("crear")
    trc.add_argument("--vehiculo", required=True)
    trc.add_argument("--distancia", type=float, required=True)
    trc.add_argument("--fecha")
    trc.add_argument("--nota")
    trsub.add_parser("ver").add_argument("id")
    tre = trsub.add_parser("editar")
    tre.add_argument("id")
    tre.add_argument("--distancia", type=float)
    tre.add_argument("--fecha")
    tre.add_argument("--nota")
    trdel = trsub.add_parser("borrar")
    trdel.add_argument("id")

    # Listas
    lst = sub.add_parser("listas", help="Gestionar listas/catálogos")
    lsub = lst.add_subparsers(dest="action", required=True)
    ll = lsub.add_parser("listar")
    ll.add_argument("tipo", help="combustibles, gasolineras, lugares, gastos, servicios, ingresos, motivos, pagos")
    ll.add_argument("--q")
    lc = lsub.add_parser("crear")
    lc.add_argument("tipo")
    lc.add_argument("--nombre", required=True)
    lc.add_argument("--direccion", default="")
    lc.add_argument("--tipo-combustible")
    le = lsub.add_parser("editar")
    le.add_argument("tipo")
    le.add_argument("id")
    le.add_argument("--json", dest="raw_json", required=True)
    ldel = lsub.add_parser("borrar")
    ldel.add_argument("tipo")
    ldel.add_argument("id")

    # Checklists, formularios, usuarios y perfiles
    for name, (_, text) in JSON_RESOURCES.items():
        res_sub = sub.add_parser(name, help=text).add_subparsers(dest="action", required=True)
        res_list = res_sub.add_parser("listar")
        if name == "checklists":
            res_list.add_argument("--vehiculo")
            res_list.add_argument("--desde")
            res_list.add_argument("--hasta")
        for action in ("crear", "editar"):
            res_save = res_sub.add_parser(action)
            if action == "editar":
                res_save.add_argument("id")
            res_save.add_argument("--json", dest="raw_json")
            res_save.add_argument("--file", type=Path)
        res_sub.add_parser("ver").add_argument("id")
        res_sub.add_parser("borrar").add_argument("id")
        if name == "usuarios":
            res_sub.add_parser("invitar", help="Le envía el acceso al correo").add_argument("id")

    # Consultas de informes, histórico, cambios y configuración
    hist = sub.add_parser("historico", help="Consultar histórico")
    hist.add_argument("--vehiculo")
    hist.add_argument("--tipo")
    hist.add_argument("--q")

    inf = sub.add_parser("informe", help="Consultar un informe")
    inf.add_argument("tab", help="general, refuels, expenses, services, income, routes, readings, checklists, reminders")
    inf.add_argument("--desde")
    inf.add_argument("--hasta")
    inf.add_argument("--vehiculo")

    sub.add_parser("cambios", help="Consultar historial de cambios (auditoría)")

    cfg = sub.add_parser("configuracion", help="Ver o actualizar configuración de la cuenta")
    cfgsub = cfg.add_subparsers(dest="action", required=True)
    cfgsub.add_parser("ver")
    cfge = cfgsub.add_parser("editar")
    cfge.add_argument("--json", dest="raw_json", required=True)

    # Adjuntos
    att = sub.add_parser("adjunto", help="Subir, descargar o eliminar adjuntos de registros")
    asub = att.add_subparsers(dest="action", required=True)
    au = asub.add_parser("subir")
    au.add_argument("entry_id")
    au.add_argument("archivo", type=Path)
    adl = asub.add_parser("descargar")
    adl.add_argument("id")
    adl.add_argument("archivo", type=Path, help="Dónde guardarlo")
    ad = asub.add_parser("borrar")
    ad.add_argument("id")

    sub.add_parser("archivos", help="Uso de almacenamiento y lista de adjuntos")

    # Lote atómico de acciones
    act = sub.add_parser("acciones", help="Validar y aplicar un archivo JSON de acciones atómicas")
    act.add_argument("archivo", type=Path)
    act.add_argument("--dry-run", action="store_true", help="Valida y muestra el plan sin enviarlo")

    # Petición directa /api/v1/*
    raw = sub.add_parser("raw", help="Ejecutar cualquier petición HTTP contra la API")
    raw.add_argument("method", choices=("GET", "POST", "PUT", "PATCH", "DELETE"))
    raw.add_argument("path", help="Ej. /api/v1/vehicles")
    raw.add_argument("--json", dest="raw_json")
    raw.add_argument("--file", type=Path)

    return p


def main(argv: list[str] | None = None) -> None:
    parser = build_parser()
    args = parser.parse_args(argv)
    idem = args.idempotency_key

    # dry-run de acciones no requiere red ni token
    if args.cmd == "acciones" and args.dry_run:
        actions = json.loads(args.archivo.read_text(encoding="utf-8"))
        errors = validate_actions_list(actions)
        if errors:
            sys.exit("Archivo inválido:\n" + "\n".join(errors))
        print(f"[dry-run] {len(actions)} acciones listas para POST /api/v1/actions:")
        for idx, item in enumerate(actions, 1):
            print(f"  {idx}. {item['type']}")
        return

    base, token = resolve_config(args.base, args.local)

    def req(method: str, path: str, *, query: dict[str, Any] | None = None, payload: Any = None) -> Any:
        _, body = api_request(base, token, method, path, query=query, payload=payload, idempotency_key=idem)
        return body

    if args.cmd == "check":
        print_json(req("GET", "/api/v1/health"))
        return

    if args.cmd == "resumen":
        data = req("GET", "/api/v1/summary")
        if args.json:
            print_json(data)
        else:
            print(format_summary_text(data))
        return

    if args.cmd == "exportar":
        data = req("GET", "/api/v1/fleet")
        args.archivo.parent.mkdir(parents=True, exist_ok=True)
        args.archivo.write_text(json.dumps(data, ensure_ascii=False, indent=2), encoding="utf-8")
        print(
            f"Exportado a {args.archivo} "
            f"({len(data.get('vehicles', []))} vehículos activos, {len(data.get('drivers', []))} conductores)."
        )
        return

    if args.cmd == "vehiculos":
        if args.action == "listar":
            active = "all" if args.todos else ("false" if args.inactivos else "true")
            print_json(req("GET", "/api/v1/vehicles", query={"active": active, "q": args.q}))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/vehicles/{args.id}"))
        elif args.action == "crear":
            fuels = [args.fuel_kind] + ([args.second_fuel_kind] if args.second_fuel_kind else [])
            payload = {
                "plate": args.plate,
                "name": args.name,
                "type": args.vehicle_type,
                "brand": args.brand,
                "model": args.model,
                "year": args.year,
                "color": args.color,
                "odometer": args.odometer,
                "distanceUnit": args.distance_unit,
                "fuelKinds": fuels,
                "ownership": args.ownership,
                "notes": args.notes,
            }
            payload = {k: v for k, v in payload.items() if v is not None}
            print_json(req("POST", "/api/v1/vehicles", payload=payload))
        elif args.action == "editar":
            payload = json.loads(args.raw_json) if args.raw_json else {}
            for key, attr in (
                ("plate", "plate"),
                ("name", "name"),
                ("brand", "brand"),
                ("model", "model"),
                ("year", "year"),
                ("color", "color"),
                ("notes", "notes"),
            ):
                val = getattr(args, attr)
                if val is not None:
                    payload[key] = val
            print_json(req("PATCH", f"/api/v1/vehicles/{args.id}", payload=payload))
        elif args.action == "activar":
            print_json(req("PATCH", f"/api/v1/vehicles/{args.id}", payload={"active": True}))
        elif args.action == "desactivar":
            print_json(req("PATCH", f"/api/v1/vehicles/{args.id}", payload={"active": False}))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/vehicles/{args.id}")
            print(f"Vehículo {args.id} eliminado.")
        return

    if args.cmd == "conductores":
        if args.action == "listar":
            print_json(req("GET", "/api/v1/drivers", query={"q": args.q}))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/drivers/{args.id}"))
        elif args.action == "crear":
            payload = {
                "name": args.nombre,
                "documentId": args.documento,
                "phone": args.telefono,
                "licenseCategory": args.categoria,
                "licenseExpiresOn": args.vence_licencia,
            }
            print_json(req("POST", "/api/v1/drivers", payload=payload))
        elif args.action == "editar":
            payload = {}
            if args.nombre is not None:
                payload["name"] = args.nombre
            if args.documento is not None:
                payload["documentId"] = args.documento
            if args.telefono is not None:
                payload["phone"] = args.telefono
            if args.categoria is not None:
                payload["licenseCategory"] = args.categoria
            if args.vence_licencia is not None:
                payload["licenseExpiresOn"] = args.vence_licencia or None
            print_json(req("PATCH", f"/api/v1/drivers/{args.id}", payload=payload))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/drivers/{args.id}")
            print(f"Conductor {args.id} eliminado.")
        return

    if args.cmd == "contratos":
        if args.action == "listar":
            print_json(
                req(
                    "GET",
                    "/api/v1/contracts",
                    query={"vehicleId": args.vehiculo, "driverId": args.conductor, "status": args.estado},
                )
            )
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/contracts/{args.id}"))
        elif args.action == "crear":
            body = parse_json_arg(args.raw_json, args.file)
            if body is None:
                sys.exit("Indica --json o --file con los datos del contrato.")
            print_json(req("POST", "/api/v1/contracts", payload=body))
        elif args.action == "editar":
            body = parse_json_arg(args.raw_json, args.file)
            if body is None:
                sys.exit("Indica --json o --file con los cambios del contrato.")
            print_json(req("PATCH", f"/api/v1/contracts/{args.id}", payload=body))
        elif args.action == "cerrar":
            print_json(req("PATCH", f"/api/v1/contracts/{args.id}", payload={"closeOn": args.fecha}))
        elif args.action == "reabrir":
            print_json(req("PATCH", f"/api/v1/contracts/{args.id}", payload={"closedOn": None}))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/contracts/{args.id}")
            print(f"Contrato {args.id} eliminado.")
        elif args.action == "cobro-agregar":
            payload: dict[str, Any] = {
                "date": args.fecha,
                "amount": args.monto,
                "reason": args.motivo,
            }
            if args.cobro_id:
                payload["id"] = args.cobro_id
            print_json(req("POST", f"/api/v1/contracts/{args.id}/charges", payload=payload))
        elif args.action == "cobro-borrar":
            req("DELETE", f"/api/v1/contracts/{args.id}/charges/{args.cobro_id}")
            print(f"Cobro adicional {args.cobro_id} eliminado del contrato {args.id}.")
        return

    if args.cmd == "pagos":
        if args.action == "listar":
            print_json(
                req(
                    "GET",
                    "/api/v1/payments",
                    query={
                        "vehicleId": args.vehiculo,
                        "contractId": args.contrato,
                        "from": args.desde,
                        "to": args.hasta,
                    },
                )
            )
        elif args.action == "crear":
            payload: dict[str, Any] = {
                "vehicleId": args.vehiculo,
                "amount": args.monto,
                "isDeposit": args.deposito,
            }
            if args.contrato:
                payload["contractId"] = args.contrato
            if args.conductor:
                payload["driverId"] = args.conductor
            if args.fecha:
                payload["paidOn"] = args.fecha
            if args.metodo:
                payload["method"] = args.metodo
            if args.tipo_ingreso:
                payload["incomeType"] = args.tipo_ingreso
            if args.metodo_pago:
                payload["paymentMethod"] = args.metodo_pago
            if args.referencia:
                payload["reference"] = args.referencia
            if args.odometro is not None:
                payload["odometer"] = args.odometro
            if args.nota:
                payload["note"] = args.nota
            print_json(req("POST", "/api/v1/payments", payload=payload))
        elif args.action == "editar":
            print_json(req("PATCH", f"/api/v1/payments/{args.id}", payload=json.loads(args.raw_json)))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/payments/{args.id}"))
        elif args.action == "mover":
            payload = {"contractId": args.contrato, "isDeposit": args.deposito}
            print_json(req("PATCH", f"/api/v1/payments/{args.id}", payload=payload))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/payments/{args.id}")
            print(f"Pago {args.id} eliminado.")
        return

    if args.cmd == "gastos":
        if args.action == "listar":
            print_json(
                req(
                    "GET",
                    "/api/v1/expenses",
                    query={"vehicleId": args.vehiculo, "from": args.desde, "to": args.hasta},
                )
            )
        elif args.action == "crear":
            payload = {
                "vehicleId": args.vehiculo,
                "items": [{"name": args.concepto, "amount": args.monto}],
                "place": args.lugar,
                "paymentMethod": args.metodo_pago,
                "discount": args.descuento,
            }
            if args.fecha:
                payload["spentOn"] = args.fecha
            if args.odometro is not None:
                payload["odometer"] = args.odometro
            if args.nota:
                payload["note"] = args.nota
            print_json(req("POST", "/api/v1/expenses", payload=payload))
        elif args.action == "editar":
            print_json(req("PATCH", f"/api/v1/expenses/{args.id}", payload=json.loads(args.raw_json)))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/expenses/{args.id}"))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/expenses/{args.id}")
            print(f"Gasto {args.id} eliminado.")
        return

    if args.cmd == "repostajes":
        if args.action == "listar":
            print_json(
                req(
                    "GET",
                    "/api/v1/refuels",
                    query={"vehicleId": args.vehiculo, "from": args.desde, "to": args.hasta},
                )
            )
        elif args.action == "crear":
            body = parse_json_arg(args.raw_json, args.file)
            if body is None:
                sys.exit("Indica --json o --file con los datos del repostaje.")
            print_json(req("POST", "/api/v1/refuels", payload=body))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/refuels/{args.id}"))
        elif args.action == "editar":
            print_json(req("PATCH", f"/api/v1/refuels/{args.id}", payload=json.loads(args.raw_json)))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/refuels/{args.id}")
            print(f"Repostaje {args.id} eliminado.")
        return

    if args.cmd == "mantenimiento":
        if args.action == "listar":
            print_json(
                req(
                    "GET",
                    "/api/v1/maintenance",
                    query={"vehicleId": args.vehiculo, "from": args.desde, "to": args.hasta},
                )
            )
        elif args.action == "crear":
            item: dict[str, Any] = {"service": args.servicio, "cost": args.costo}
            if args.nombre_servicio:
                item["name"] = args.nombre_servicio
            if args.nota:
                item["notes"] = args.nota
            payload = {
                "vehicleId": args.vehiculo,
                "odometer": args.odometro,
                "workshop": args.taller,
                "items": [item],
            }
            if args.fecha:
                payload["performedOn"] = args.fecha
            print_json(req("POST", "/api/v1/maintenance", payload=payload))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/maintenance/{args.entry_id}"))
        elif args.action == "editar":
            fields = {"fecha": "performedOn", "odometro": "odometer", "taller": "workshop", "descuento": "discount"}
            print_json(req("PATCH", f"/api/v1/maintenance/{args.entry_id}", payload=sent_fields(args, fields)))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/maintenance/{args.entry_id}")
            print(f"Visita {args.entry_id} eliminada.")
        return

    if args.cmd == "planes":
        if args.action == "listar":
            print_json(req("GET", "/api/v1/plans", query={"vehicleId": args.vehiculo}))
        elif args.action == "crear":
            body = parse_json_arg(args.raw_json, args.file)
            if body is None:
                sys.exit("Indica --json o --file con los datos del plan.")
            print_json(req("POST", "/api/v1/plans", payload=body))
        elif args.action == "editar":
            print_json(req("PATCH", f"/api/v1/plans/{args.id}", payload=json.loads(args.raw_json)))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/plans/{args.id}"))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/plans/{args.id}")
            print(f"Plan {args.id} eliminado.")
        return

    if args.cmd == "documentos":
        if args.action == "listar":
            print_json(req("GET", "/api/v1/documents", query={"vehicleId": args.vehiculo, "type": args.tipo}))
        elif args.action == "crear":
            payload = {
                "vehicleId": args.vehiculo,
                "type": args.tipo,
                "expiresOn": args.vence,
                "number": args.numero,
                "issuer": args.entidad,
                "cost": args.costo,
            }
            if args.expedido:
                payload["issuedOn"] = args.expedido
            print_json(req("POST", "/api/v1/documents", payload=payload))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/documents/{args.id}"))
        elif args.action == "editar":
            fields = {
                "tipo": "type",
                "vence": "expiresOn",
                "expedido": "issuedOn",
                "numero": "number",
                "entidad": "issuer",
                "costo": "cost",
            }
            print_json(req("PATCH", f"/api/v1/documents/{args.id}", payload=sent_fields(args, fields)))
        elif args.action == "borrar":
            keep = "true" if args.conservar_gasto else None
            req("DELETE", f"/api/v1/documents/{args.id}", query={"keepExpense": keep})
            print(f"Documento {args.id} eliminado.")
        return

    if args.cmd == "lecturas":
        if args.action == "listar":
            print_json(req("GET", "/api/v1/readings", query={"vehicleId": args.vehiculo}))
        elif args.action == "crear":
            payload: dict[str, Any] = {"vehicleId": args.vehiculo, "odometer": args.odometro}
            if args.fecha:
                payload["readOn"] = args.fecha
            print_json(req("POST", "/api/v1/readings", payload=payload))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/readings/{args.id}"))
        elif args.action == "editar":
            fields = {"odometro": "odometer", "fecha": "readOn"}
            print_json(req("PATCH", f"/api/v1/readings/{args.id}", payload=sent_fields(args, fields)))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/readings/{args.id}")
            print(f"Lectura {args.id} eliminada.")
        return

    if args.cmd == "rutas":
        if args.action == "listar":
            print_json(req("GET", "/api/v1/trips", query={"vehicleId": args.vehiculo}))
        elif args.action == "crear":
            payload: dict[str, Any] = {"vehicleId": args.vehiculo, "distance": args.distancia}
            if args.fecha:
                payload["madeOn"] = args.fecha
            if args.nota:
                payload["note"] = args.nota
            print_json(req("POST", "/api/v1/trips", payload=payload))
        elif args.action == "ver":
            print_json(req("GET", f"/api/v1/trips/{args.id}"))
        elif args.action == "editar":
            fields = {"distancia": "distance", "fecha": "madeOn", "nota": "note"}
            print_json(req("PATCH", f"/api/v1/trips/{args.id}", payload=sent_fields(args, fields)))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/trips/{args.id}")
            print(f"Ruta {args.id} eliminada.")
        return

    if args.cmd == "listas":
        if args.action == "listar":
            print_json(req("GET", f"/api/v1/lists/{args.tipo}", query={"q": args.q}))
        elif args.action == "crear":
            payload: dict[str, Any] = {"name": args.nombre, "address": args.direccion}
            if args.tipo_combustible:
                payload["fuelKind"] = args.tipo_combustible
            print_json(req("POST", f"/api/v1/lists/{args.tipo}", payload=payload))
        elif args.action == "editar":
            print_json(req("PATCH", f"/api/v1/lists/{args.tipo}/{args.id}", payload=json.loads(args.raw_json)))
        elif args.action == "borrar":
            req("DELETE", f"/api/v1/lists/{args.tipo}/{args.id}")
            print(f"Elemento {args.id} eliminado.")
        return

    if args.cmd in JSON_RESOURCES:
        path = f"/api/v1/{JSON_RESOURCES[args.cmd][0]}"
        if args.action == "listar":
            query = None
            if args.cmd == "checklists":
                query = {"vehicleId": args.vehiculo, "from": args.desde, "to": args.hasta}
            print_json(req("GET", path, query=query))
        elif args.action == "ver":
            print_json(req("GET", f"{path}/{args.id}"))
        elif args.action == "borrar":
            req("DELETE", f"{path}/{args.id}")
            print(f"{args.id} eliminado.")
        elif args.action == "invitar":
            print_json(req("POST", f"{path}/{args.id}/invite"))
        else:
            body = parse_json_arg(args.raw_json, args.file)
            if body is None:
                sys.exit("Indica --json o --file con los datos.")
            crear = args.action == "crear"
            res = req("POST" if crear else "PATCH", path if crear else f"{path}/{args.id}", payload=body)
            print_json(res if res is not None else {"ok": True})
        return

    if args.cmd == "archivos":
        print_json(req("GET", "/api/v1/files"))
        return

    if args.cmd == "historico":
        print_json(req("GET", "/api/v1/history", query={"vehicle": args.vehiculo, "kind": args.tipo, "q": args.q}))
        return

    if args.cmd == "informe":
        print_json(
            req(
                "GET",
                f"/api/v1/reports/{args.tab}",
                query={"from": args.desde, "to": args.hasta, "vehicle": args.vehiculo},
            )
        )
        return

    if args.cmd == "cambios":
        print_json(req("GET", "/api/v1/changes"))
        return

    if args.cmd == "configuracion":
        if args.action == "ver":
            print_json(req("GET", "/api/v1/settings"))
        else:
            print_json(req("PATCH", "/api/v1/settings", payload=json.loads(args.raw_json)))
        return

    if args.cmd == "adjunto":
        if args.action == "subir":
            if not args.archivo.is_file():
                sys.exit(f"No existe el archivo: {args.archivo}")
            body, ct = build_multipart_file("files", args.archivo)
            api_request(
                base,
                token,
                "POST",
                f"/api/v1/entries/{args.entry_id}/attachments",
                raw_body=body,
                content_type=ct,
                idempotency_key=idem,
            )
            print(f"Archivo {args.archivo.name} subido al registro {args.entry_id}.")
        elif args.action == "descargar":
            if args.archivo.exists():
                sys.exit(f"Ya existe: {args.archivo}")
            _, content = api_request(base, token, "GET", f"/api/v1/attachments/{args.id}", binary=True)
            args.archivo.write_bytes(content)
            print(f"Guardado en {args.archivo} ({len(content)} bytes).")
        else:
            req("DELETE", f"/api/v1/attachments/{args.id}")
            print(f"Adjunto {args.id} eliminado.")
        return

    if args.cmd == "acciones":
        actions = json.loads(args.archivo.read_text(encoding="utf-8"))
        errors = validate_actions_list(actions)
        if errors:
            sys.exit("Archivo inválido:\n" + "\n".join(errors))
        print_json(req("POST", "/api/v1/actions", payload=actions))
        return

    if args.cmd == "raw":
        body = parse_json_arg(args.raw_json, args.file)
        res = req(args.method, args.path, payload=body)
        if res is not None:
            print_json(res)
        else:
            print("OK (204 No Content)")


if __name__ == "__main__":
    main()
