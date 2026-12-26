import io
import json
import tempfile
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

import mantalia_api


class FakeResponse:
    def __init__(self, status: int, body: bytes):
        self.status = status
        self._body = body

    def read(self) -> bytes:
        return self._body

    def __enter__(self):
        return self

    def __exit__(self, *args):
        return False


class MantaliaApiCliTests(unittest.TestCase):
    def test_load_local_env_parses_comments_and_quotes(self):
        with tempfile.TemporaryDirectory() as tmp:
            env_file = Path(tmp) / "api.env"
            env_file.write_text(
                '# Comentario\nMANTALIA_API_URL="https://mantalia.example.com/"\n'
                "MANTALIA_API_TOKEN='mnt_" + "a" * 64 + "'\n",
                encoding="utf-8",
            )
            parsed = mantalia_api.load_local_env((env_file,))
            self.assertEqual(parsed["MANTALIA_API_URL"], "https://mantalia.example.com/")
            self.assertEqual(parsed["MANTALIA_API_TOKEN"], "mnt_" + "a" * 64)

    def test_local_ignores_production_credentials(self):
        with tempfile.TemporaryDirectory() as tmp:
            env_file = Path(tmp) / "local.env"
            production = {"MANTALIA_API_URL": "https://mantalia.example.com", "MANTALIA_API_TOKEN": "mnt_prod"}
            with (
                mock.patch.object(mantalia_api, "LOCAL_ENV_FILE", env_file),
                mock.patch.dict("os.environ", production),
            ):
                with self.assertRaises(SystemExit):
                    mantalia_api.resolve_config(local=True)
                env_file.write_text(
                    "MANTALIA_API_URL=http://localhost:3000\nMANTALIA_API_TOKEN=mnt_local\n", encoding="utf-8"
                )
                self.assertEqual(
                    mantalia_api.resolve_config(local=True), ("http://localhost:3000", "mnt_local")
                )

    def test_api_request_sends_bearer_and_idempotency_key_on_post(self):
        captured = {}

        def fake_urlopen(req, timeout=60):
            captured["url"] = req.full_url
            captured["method"] = req.get_method()
            captured["headers"] = {k.lower(): v for k, v in req.header_items()}
            captured["body"] = json.loads(req.data.decode("utf-8"))
            return FakeResponse(201, b'{"id":"123","repeated":false}')

        with mock.patch("urllib.request.urlopen", side_effect=fake_urlopen):
            status, body = mantalia_api.api_request(
                "https://mantalia.example.com",
                "mnt_" + "b" * 64,
                "POST",
                "/api/v1/readings",
                payload={"vehicleId": "abc", "odometer": 1500},
                idempotency_key="018f0000-0000-7000-8000-000000000001",
            )

        self.assertEqual(status, 201)
        self.assertEqual(body["id"], "123")
        self.assertEqual(captured["url"], "https://mantalia.example.com/api/v1/readings")
        self.assertEqual(captured["headers"]["authorization"], "Bearer mnt_" + "b" * 64)
        self.assertEqual(captured["headers"]["idempotency-key"], "018f0000-0000-7000-8000-000000000001")
        self.assertEqual(captured["body"]["odometer"], 1500)

    def test_api_request_retries_on_429(self):
        attempts = {"n": 0}

        def fake_urlopen(req, timeout=60):
            attempts["n"] += 1
            if attempts["n"] == 1:
                raise urllib.error.HTTPError(
                    req.full_url,
                    429,
                    "Too Many Requests",
                    {"Retry-After": "1"},
                    io.BytesIO(b'{"error":{"code":"rate_limited","message":"Espera"}}'),
                )
            return FakeResponse(200, b'{"ok":true}')

        with mock.patch("urllib.request.urlopen", side_effect=fake_urlopen), mock.patch("time.sleep") as slept:
            status, body = mantalia_api.api_request(
                "https://mantalia.example.com",
                "mnt_" + "c" * 64,
                "GET",
                "/api/v1/health",
            )

        self.assertEqual(status, 200)
        self.assertTrue(body["ok"])
        self.assertEqual(attempts["n"], 2)
        slept.assert_called_once_with(1)

    def test_validate_actions_list_and_dry_run(self):
        self.assertTrue(mantalia_api.validate_actions_list([]))
        self.assertTrue(mantalia_api.validate_actions_list([{"no_type": 1}]))
        self.assertEqual(mantalia_api.validate_actions_list([{"type": "reading/added"}]), [])

        with tempfile.TemporaryDirectory() as tmp:
            batch = Path(tmp) / "batch.json"
            batch.write_text('[{"type":"reading/added","reading":{}}]', encoding="utf-8")
            buf = io.StringIO()
            with mock.patch("sys.stdout", buf):
                mantalia_api.main(["acciones", str(batch), "--dry-run"])
            self.assertIn("[dry-run] 1 acciones listas", buf.getvalue())
            self.assertIn("reading/added", buf.getvalue())

    def test_build_multipart_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            sample = Path(tmp) / "factura.pdf"
            sample.write_bytes(b"%PDF-1.4 sample")
            body, content_type = mantalia_api.build_multipart_file("files", sample)
            self.assertTrue(content_type.startswith("multipart/form-data; boundary="))
            self.assertIn(b'name="files"; filename="factura.pdf"', body)
            self.assertIn(b"%PDF-1.4 sample", body)

    def test_format_summary_text(self):
        text = mantalia_api.format_summary_text(
            {
                "account": "Flota Demo",
                "today": "2026-12-16",
                "currency": "COP",
                "counts": {"activeVehicles": 1, "inactiveVehicles": 0, "drivers": 1, "openContracts": 1},
                "month": {"year": 2026, "month": 12, "paymentsTotal": 350000, "expensesTotal": 50000, "refuelsTotal": 0, "maintenanceTotal": 45000},
                "vehicles": [
                    {
                        "id": "v1",
                        "plate": "ABC123",
                        "brand": "Honda",
                        "model": "CB125F",
                        "status": "active",
                        "odometer": 12500,
                        "distanceUnit": "km",
                        "driverName": "Carlos",
                    }
                ],
                "alerts": {"documents": [], "maintenance": []},
            }
        )
        self.assertIn("Flota Demo", text)
        self.assertIn("ABC123", text)
        self.assertIn("Sin alertas", text)

    def test_contract_extra_charge_cli_commands(self):
        calls = []

        def fake_req(base, token, method, path, payload=None, query=None, idempotency_key=None):
            calls.append((method, path, payload))
            if method == "POST":
                return 201, {"id": "ch-1", "contractId": "c-1", "charge": payload}
            return 204, None

        with (
            mock.patch.object(mantalia_api, "resolve_config", return_value=("https://mantalia.example.com", "mnt_" + "a" * 64)),
            mock.patch.object(mantalia_api, "api_request", side_effect=fake_req),
            mock.patch("sys.stdout", io.StringIO()),
        ):
            mantalia_api.main([
                "contratos", "cobro-agregar", "c-1",
                "--fecha", "2026-04-16", "--monto", "127000", "--motivo", "Patios", "--cobro-id", "ch-1",
            ])
            mantalia_api.main(["contratos", "cobro-borrar", "c-1", "ch-1"])

        self.assertEqual(calls[0][0], "POST")
        self.assertEqual(calls[0][1], "/api/v1/contracts/c-1/charges")
        self.assertEqual(calls[0][2], {"id": "ch-1", "date": "2026-04-16", "amount": 127000.0, "reason": "Patios"})
        self.assertEqual(calls[1], ("DELETE", "/api/v1/contracts/c-1/charges/ch-1", None))

    def run_cli(self, *argv):
        """Lo que el comando pide al servidor, sin red."""
        calls = []

        def fake_req(base, token, method, path, payload=None, query=None, idempotency_key=None):
            calls.append((method, path, payload if payload is not None else query))
            return 200, {}

        with (
            mock.patch.object(mantalia_api, "resolve_config", return_value=("https://mantalia.example.com", "mnt_x")),
            mock.patch.object(mantalia_api, "api_request", side_effect=fake_req),
            mock.patch("sys.stdout", io.StringIO()),
        ):
            mantalia_api.main(list(argv))
        return calls[0]

    def test_corrections_send_only_what_changed(self):
        self.assertEqual(
            self.run_cli("documentos", "editar", "d-1", "--costo", "261200"),
            ("PATCH", "/api/v1/documents/d-1", {"cost": 261200.0}),
        )
        # 0 y vacío también son cambios.
        self.assertEqual(
            self.run_cli("documentos", "editar", "d-1", "--costo", "0", "--entidad", ""),
            ("PATCH", "/api/v1/documents/d-1", {"issuer": "", "cost": 0.0}),
        )
        self.assertEqual(
            self.run_cli("mantenimiento", "editar", "e-1", "--taller", "Centro", "--json", '{"driverId": null}'),
            ("PATCH", "/api/v1/maintenance/e-1", {"driverId": None, "workshop": "Centro"}),
        )
        with self.assertRaises(SystemExit):
            self.run_cli("lecturas", "editar", "r-1")

    def test_contracts_and_payments_can_be_reorganized(self):
        self.assertEqual(
            self.run_cli("contratos", "reabrir", "c-1"), ("PATCH", "/api/v1/contracts/c-1", {"closedOn": None})
        )
        self.assertEqual(self.run_cli("contratos", "borrar", "c-1"), ("DELETE", "/api/v1/contracts/c-1", None))
        self.assertEqual(
            self.run_cli("pagos", "mover", "p-1", "--sin-contrato"),
            ("PATCH", "/api/v1/payments/p-1", {"contractId": None, "isDeposit": False}),
        )

    def test_json_resources_share_the_same_commands(self):
        self.assertEqual(
            self.run_cli("usuarios", "editar", "m-1", "--json", '{"phone": "300"}'),
            ("PATCH", "/api/v1/members/m-1", {"phone": "300"}),
        )
        self.assertEqual(self.run_cli("usuarios", "invitar", "m-1"), ("POST", "/api/v1/members/m-1/invite", None))
        self.assertEqual(self.run_cli("formularios", "listar"), ("GET", "/api/v1/checklist-forms", None))


if __name__ == "__main__":
    unittest.main()
