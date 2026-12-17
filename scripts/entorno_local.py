"""Mantalia en este equipo con datos reales, sin tocar producción.

    python -X utf8 scripts/entorno_local.py              # la prepara si hace falta y la enciende
    python -X utf8 scripts/entorno_local.py --reiniciar  # vuelve a los datos del import

Usa la base `mantalia_local` del Postgres de desarrollo (el de `.env.example`) y carga
los lotes de acciones que enumera `.local/lotes.txt`, uno por línea y en orden. Deja
la entrada al panel y una clave API propia en `.local/local.env`, que es lo que lee
`scripts/mantalia_api.py --local`.
"""

from __future__ import annotations

import argparse
import http.cookiejar
import json
import os
import shutil
import subprocess
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from pathlib import Path

import mantalia_api

ROOT = mantalia_api.REPO_ROOT
PRIVATE = ROOT / ".local"
ENV_FILE = mantalia_api.LOCAL_ENV_FILE
DATABASE = "mantalia_local"
PORT = 3000
BASE = f"http://localhost:{PORT}"
EMAIL = "local@mantalia.test"
PASSWORD = "mantalia-local"


def postgres_url() -> str:
    """El servidor de desarrollo. Nunca el de `.env`, que puede ser el de producción."""
    url = mantalia_api.load_local_env((ROOT / ".env.example",))["DATABASE_URL"]
    if urllib.parse.urlsplit(url).hostname not in ("localhost", "127.0.0.1"):
        sys.exit("El DATABASE_URL de .env.example no es de este equipo.")
    return url


def psql(url: str, sql: str) -> str:
    found = shutil.which("psql") or next(
        (str(p) for p in sorted(Path("C:/Program Files/PostgreSQL").glob("*/bin/psql.exe"), reverse=True)), None
    )
    if not found:
        sys.exit("No encuentro psql: instala PostgreSQL o agrégalo al PATH.")
    result = subprocess.run(
        [found, "-w", "-At", "-v", "ON_ERROR_STOP=1", "-d", url, "-c", sql],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        env={**os.environ, "PGCONNECT_TIMEOUT": "5"},
    )
    if result.returncode:
        sys.exit(f"Postgres: {result.stderr.strip()}")
    return result.stdout.strip()


def batches() -> list[Path]:
    index = PRIVATE / "lotes.txt"
    if not index.is_file():
        sys.exit("Falta .local/lotes.txt con los lotes que se cargan, uno por línea.")
    lines = (line.strip() for line in index.read_text(encoding="utf-8").splitlines())
    paths = [PRIVATE / line for line in lines if line and not line.startswith("#")]
    missing = [path.name for path in paths if not path.is_file()]
    if missing:
        sys.exit(f"Faltan lotes en .local/: {', '.join(missing)}")
    return paths


def is_up() -> bool:
    try:
        urllib.request.urlopen(f"{BASE}/login", timeout=2).close()
        return True
    except urllib.error.HTTPError:
        return True
    except OSError:
        return False


def start(url: str) -> subprocess.Popen[bytes]:
    subprocess.run(["cargo", "build", "-p", "mantalia-server"], cwd=ROOT, check=True)
    binary = ROOT / "target" / "debug" / ("mantalia.exe" if os.name == "nt" else "mantalia")
    uploads = PRIVATE / "uploads"
    uploads.mkdir(parents=True, exist_ok=True)
    # Lo que se define aquí prevalece sobre `.env`.
    env = {
        **os.environ,
        "DATABASE_URL": url,
        "BASE_URL": BASE,
        "BIND_ADDR": f"127.0.0.1:{PORT}",
        "UPLOAD_DIR": str(uploads),
        # Mailpit: los correos de prueba no salen a nadie.
        "SMTP_URL": "smtp://localhost:1025",
    }
    server = subprocess.Popen([str(binary)], cwd=ROOT, env=env)
    for _ in range(60):
        if server.poll() is not None:
            sys.exit("El servidor se cerró al arrancar.")
        if is_up():
            return server
        time.sleep(0.5)
    server.terminate()
    sys.exit("El servidor no respondió.")


def seed(paths: list[Path]) -> None:
    """Crea el usuario, la cuenta y la clave, y carga los lotes."""
    browser = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(http.cookiejar.CookieJar()))

    def form(path: str, **values: str) -> None:
        browser.open(f"{BASE}{path}", urllib.parse.urlencode(values).encode()).close()

    form("/register", name="Local", email=EMAIL, password=PASSWORD, password2=PASSWORD)
    form("/accounts/new", name="Datos reales (local)", country="CO")
    request = urllib.request.Request(
        f"{BASE}/api/api-keys",
        json.dumps({"name": "Agentes en local"}).encode(),
        {"Content-Type": "application/json"},
    )
    with browser.open(request) as response:
        token = json.load(response)["token"]
    for path in paths:
        actions = json.loads(path.read_text(encoding="utf-8"))
        mantalia_api.api_request(BASE, token, "POST", "/api/v1/actions", payload=actions, timeout=300)
        print(f"  {path.name}: {len(actions)} acciones")
    # Al final: si algo falla antes, la próxima vez se vuelve a cargar.
    ENV_FILE.write_text(
        "# Solo este equipo. Lo crea scripts/entorno_local.py.\n"
        f"MANTALIA_API_URL={BASE}\nMANTALIA_API_TOKEN={token}\n"
        f"PANEL_EMAIL={EMAIL}\nPANEL_PASSWORD={PASSWORD}\n",
        encoding="utf-8",
    )


def main() -> None:
    parser = argparse.ArgumentParser(description="Mantalia local con datos reales")
    parser.add_argument("--reiniciar", action="store_true", help="Borra la base local y la carga otra vez")
    args = parser.parse_args()

    if is_up():
        sys.exit(f"Ya hay un servidor en {BASE}. Ciérralo si quieres reiniciar los datos.")
    paths = batches()
    postgres = postgres_url()
    url = f"{postgres.rsplit('/', 1)[0]}/{DATABASE}"
    exists = psql(postgres, f"SELECT 1 FROM pg_database WHERE datname = '{DATABASE}'") == "1"
    fresh = args.reiniciar or not exists or not ENV_FILE.is_file()
    if fresh:
        ENV_FILE.unlink(missing_ok=True)
        psql(postgres, f"DROP DATABASE IF EXISTS {DATABASE}")
        psql(postgres, f"CREATE DATABASE {DATABASE}")

    server = start(url)
    try:
        if fresh:
            print("Cargando los datos…")
            seed(paths)
        print(f"\nPanel: {BASE}/panel/  ·  {EMAIL}  ·  {PASSWORD}")
        print("API:   python -X utf8 scripts/mantalia_api.py --local resumen")
        print("Ctrl+C para apagar.", flush=True)
        server.wait()
    except KeyboardInterrupt:
        pass
    finally:
        server.terminate()


if __name__ == "__main__":
    main()
