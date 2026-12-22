import tempfile
import unittest
from datetime import date, datetime, timezone
from pathlib import Path
from unittest import mock

import gpsec_sync


class GpsecSyncUnitTests(unittest.TestCase):
    def test_parse_km_variants(self):
        self.assertAlmostEqual(gpsec_sync.parse_km("182.73 Km"), 182.73)
        self.assertAlmostEqual(gpsec_sync.parse_km("0 Km"), 0.0)
        self.assertAlmostEqual(gpsec_sync.parse_km("41451,72 Km"), 41451.72)
        self.assertIsNone(gpsec_sync.parse_km(" Km/h"))
        self.assertIsNone(gpsec_sync.parse_km(""))

    def test_ceil_km_always_rounds_up(self):
        self.assertEqual(gpsec_sync.ceil_km(182.73), 183)
        self.assertEqual(gpsec_sync.ceil_km(132.30), 133)
        self.assertEqual(gpsec_sync.ceil_km(71.01), 72)
        self.assertEqual(gpsec_sync.ceil_km(100.0), 100)
        self.assertEqual(gpsec_sync.ceil_km(0.0), 0)
        self.assertEqual(gpsec_sync.ceil_km(-5.0), 0)

    def test_compute_filter_window_applies_5h_compensation(self):
        from_dt, from_t, to_dt, to_t = gpsec_sync.compute_gpsec_filter_window(date(2026, 12, 14), 5)
        self.assertEqual(from_dt, "20261214050000")
        self.assertEqual(from_t, "05:00:00")
        self.assertEqual(to_dt, "20261215045959")
        self.assertEqual(to_t, "04:59:59")

    def test_parse_select2_devices_and_resumen_rows(self):
        js = (
            '$(".O48E").select2({data: [{id:"0", text: "RAS-PWR27I"},'
            '{id:"1", text: "PWR27I"},{id:"2", text: "UCQ74D"}]});'
        )
        self.assertEqual(
            gpsec_sync.parse_select2_devices(js),
            [("0", "RAS-PWR27I"), ("1", "PWR27I"), ("2", "UCQ74D")],
        )

        grid = {
            "rows": [
                {
                    "0": "UCQ74D",
                    "1": "2026-12-14T00:03:09Z",
                    "2": "2026-12-14T23:26:11Z",
                    "3": "182.73 Km",
                    "6": "17026.9 Km",
                    "7": "17209.63 Km",
                    "8": "8 Horas 12 Minutos",
                }
            ]
        }
        rows = gpsec_sync.parse_resumen_rows(grid)
        self.assertEqual(len(rows), 1)
        self.assertEqual(rows[0].device, "UCQ74D")
        self.assertAlmostEqual(rows[0].distance_km, 182.73)
        self.assertAlmostEqual(rows[0].odo_start_km, 17026.9)
        self.assertAlmostEqual(rows[0].odo_end_km, 17209.63)

    def test_resolve_gpsec_config_reads_file_and_maps(self):
        with tempfile.TemporaryDirectory() as tmp:
            env_file = Path(tmp) / "gpsec.env"
            env_file.write_text(
                "GPSEC_URL=https://gpsec.app:91/\n"
                "GPSEC_USER=3001112233\n"
                "GPSEC_PASSWORD=secret\n"
                "GPSEC_PLATE_MAP=MOTO-1=ABC123\n"
                "GPSEC_EXCLUDE=RAS-PWR27I, TEST-1\n",
                encoding="utf-8",
            )
            with mock.patch.dict("os.environ", {}, clear=True):
                cfg = gpsec_sync.resolve_gpsec_config(env_file)
            self.assertEqual(cfg.url, "https://gpsec.app:91")
            self.assertEqual(cfg.user, "3001112233")
            self.assertEqual(cfg.plate_map, {"MOTO1": "ABC123"})
            self.assertEqual(cfg.exclude, frozenset({"RASPWR27I", "TEST1"}))

    def test_find_payment_for_day_prefers_regular_and_ignores_freight(self):
        payments = [
            {"id": "p-freight", "vehicleId": "v1", "paidOn": "2026-12-14", "freight": True, "time": "18:00"},
            {"id": "p-dep", "vehicleId": "v1", "paidOn": "2026-12-14", "isDeposit": True, "time": "19:00"},
            {"id": "p-reg-1", "vehicleId": "v1", "paidOn": "2026-12-14", "isDeposit": False, "time": "09:00"},
            {"id": "p-reg-2", "vehicleId": "v1", "paidOn": "2026-12-14", "isDeposit": False, "time": "15:00"},
        ]
        chosen = gpsec_sync.find_payment_for_day(payments, "v1", date(2026, 12, 14))
        self.assertIsNotNone(chosen)
        self.assertEqual(chosen["id"], "p-reg-2")
        self.assertIsNone(gpsec_sync.find_payment_for_day(payments, "v1", date(2026, 12, 15)))

    def test_plan_day_sync_patches_payment_or_creates_reading_and_rounds_up(self):
        cfg = gpsec_sync.GpsecConfig(
            url="https://gpsec.app:91",
            user="u",
            password="p",
            exclude=frozenset({"RASPWR27I"}),
        )
        vehicles = [
            {"id": "v-ucq", "plate": "UCQ74D", "odometer": 15000.0},
            {"id": "v-nopay", "plate": "NOPAY1", "odometer": 8000.0},
            {"id": "v-pwr", "plate": "PWR27I", "odometer": 6000.0},
            {"id": "v-vdq", "plate": "VDQ66D", "odometer": 32000.0},
            {"id": "v-ngh", "plate": "NGH79F", "odometer": 41000.0},
            {"id": "v-jmp", "plate": "JMP99X", "odometer": 1000.0},
        ]
        payments = [
            {"id": "pay-ucq", "vehicleId": "v-ucq", "paidOn": "2026-12-14", "odometer": None},
            {"id": "pay-pwr", "vehicleId": "v-pwr", "paidOn": "2026-12-14", "odometer": 6000.0},
            {"id": "pay-vdq", "vehicleId": "v-vdq", "paidOn": "2026-12-14", "odometer": None},
            {"id": "pay-ngh", "vehicleId": "v-ngh", "paidOn": "2026-12-14", "odometer": None},
            {"id": "pay-jmp", "vehicleId": "v-jmp", "paidOn": "2026-12-14", "odometer": None},
            # v-nopay NO tiene registro de pago el 2026-12-14 -> debe crear lectura
        ]
        odo_dates = {
            "v-ucq": [(date(2026, 12, 13), 15000.0)],
            "v-nopay": [(date(2026, 12, 13), 8000.0)],
            "v-pwr": [(date(2026, 12, 14), 6000.0)],  # ya tiene odómetro el 14
            "v-vdq": [(date(2026, 12, 15), 32000.0)],  # ya tiene odómetro posterior
            "v-ngh": [(date(2026, 12, 13), 41000.0)],
            "v-jmp": [(date(2026, 12, 13), 1000.0)],
        }
        running = {v["id"]: v["odometer"] for v in vehicles}
        rows = [
            gpsec_sync.GpsecDailyRow("RAS-PWR27I", "", "", 95.0, None, None, ""),
            gpsec_sync.GpsecDailyRow("UCQ74D", "", "", 132.10, None, None, ""),  # ceil -> 133!
            gpsec_sync.GpsecDailyRow("NOPAY1", "", "", 85.40, None, None, ""),  # ceil -> 86!
            gpsec_sync.GpsecDailyRow("PWR27I", "", "", 106.65, None, None, ""),
            gpsec_sync.GpsecDailyRow("VDQ66D", "", "", 197.38, None, None, ""),
            gpsec_sync.GpsecDailyRow("NGH79F", "", "", 0.0, None, None, ""),
            gpsec_sync.GpsecDailyRow("JMP99X", "", "", 1800.0, None, None, ""),
        ]

        plan = gpsec_sync.plan_day_sync(
            date(2026, 12, 14),
            rows,
            vehicles,
            payments,
            odo_dates,
            running,
            cfg,
        )
        by_dev = {item.device: item for item in plan}
        self.assertEqual(by_dev["RAS-PWR27I"].status, "skipped")
        self.assertIn("GPSEC_EXCLUDE", by_dev["RAS-PWR27I"].reason)

        self.assertEqual(by_dev["UCQ74D"].status, "dry_run")
        self.assertEqual(by_dev["UCQ74D"].action, "patch_payment")
        self.assertEqual(by_dev["UCQ74D"].added_km, 133)
        self.assertEqual(by_dev["UCQ74D"].new_odometer, 15133.0)
        self.assertEqual(by_dev["UCQ74D"].payment_id, "pay-ucq")
        self.assertIsNone(by_dev["UCQ74D"].reading_id)

        self.assertEqual(by_dev["NOPAY1"].status, "dry_run")
        self.assertEqual(by_dev["NOPAY1"].action, "create_reading")
        self.assertEqual(by_dev["NOPAY1"].added_km, 86)
        self.assertEqual(by_dev["NOPAY1"].new_odometer, 8086.0)
        self.assertIsNone(by_dev["NOPAY1"].payment_id)
        self.assertEqual(
            by_dev["NOPAY1"].reading_id,
            gpsec_sync.deterministic_reading_id("v-nopay", "2026-12-14"),
        )

        self.assertEqual(by_dev["PWR27I"].status, "skipped")
        self.assertIn("2026-12-14", by_dev["PWR27I"].reason)

        self.assertEqual(by_dev["VDQ66D"].status, "skipped")
        self.assertIn("posterior", by_dev["VDQ66D"].reason)

        self.assertEqual(by_dev["NGH79F"].status, "skipped")
        self.assertIn("sin recorrido", by_dev["NGH79F"].reason)

        self.assertEqual(by_dev["JMP99X"].status, "skipped")
        self.assertIn("sospechoso", by_dev["JMP99X"].reason)

    def test_resolve_target_days_pending_catches_up_within_window(self):
        today = date(2026, 12, 17)
        vehicles = [{"id": "v1"}, {"id": "v2"}]
        odo_dates = {
            "v1": [(date(2026, 12, 14), 1000.0)],
            "v2": [(date(2026, 12, 16), 2000.0)],
        }
        days = gpsec_sync.resolve_target_days(
            today,
            pending=True,
            max_days=3,
            vehicles=vehicles,
            odo_dates_by_vehicle=odo_dates,
        )
        self.assertEqual(days, [date(2026, 12, 15), date(2026, 12, 16)])

    def test_run_sync_patches_payment_on_paid_day_and_creates_reading_on_unpaid_day(self):
        cfg = gpsec_sync.GpsecConfig(url="https://gpsec.app:91", user="u", password="p")
        calls = []

        def fake_api(base, token, method, path, *, query=None, payload=None, idempotency_key=None, **kw):
            if method == "GET" and path == "/api/v1/health":
                return 200, {"today": "2026-12-17"}
            if method == "GET" and path == "/api/v1/fleet":
                return 200, {
                    "vehicles": [{"id": "v-ucq", "plate": "UCQ74D", "odometer": 15000.0}],
                    "readings": [{"id": "r0", "vehicleId": "v-ucq", "readOn": "2026-12-13", "odometer": 15000.0}],
                    # Día 14 tiene pago (sin odómetro); día 15 NO tiene pago -> crea lectura
                    "payments": [
                        {"id": "pay-14", "vehicleId": "v-ucq", "paidOn": "2026-12-14", "odometer": None},
                    ],
                    "expenses": [],
                    "refuels": [],
                    "maintenanceLogs": [],
                    "trips": [],
                }
            if method == "PATCH" and path.startswith("/api/v1/payments/"):
                calls.append(("PATCH", path, payload, idempotency_key))
                return 200, {"id": path.rsplit("/", 1)[-1], "payment": payload}
            if method == "POST" and path == "/api/v1/readings":
                calls.append(("POST", path, payload, idempotency_key))
                return 201, {"id": payload["id"], "repeated": False}
            raise AssertionError(f"Unexpected call {method} {path}")

        class FakeGpsec:
            def __init__(self, _cfg):
                pass

            def __enter__(self):
                return self

            def __exit__(self, *a):
                return False

            def query_daily_summary(self, day):
                # 182.73 -> ceil 183; 95.10 -> ceil 96
                km = 182.73 if day == date(2026, 12, 14) else 95.10
                return [gpsec_sync.GpsecDailyRow("UCQ74D", "", "", km, None, None, "")]

        with (
            mock.patch.object(gpsec_sync.mantalia_api, "api_request", side_effect=fake_api),
            mock.patch.object(gpsec_sync, "GpsecClient", FakeGpsec),
        ):
            report = gpsec_sync.run_sync(
                cfg,
                "http://localhost:3000",
                "mnt_test",
                date_from="2026-12-14",
                date_to="2026-12-15",
                dry_run=False,
            )

        self.assertEqual(report["synced"], 2)
        self.assertEqual(report["errors"], 0)
        expected_reading_id = gpsec_sync.deterministic_reading_id("v-ucq", "2026-12-15")
        self.assertEqual(
            calls,
            [
                ("PATCH", "/api/v1/payments/pay-14", {"odometer": 15183.0}, None),
                (
                    "POST",
                    "/api/v1/readings",
                    {
                        "id": expected_reading_id,
                        "vehicleId": "v-ucq",
                        "readOn": "2026-12-15",
                        "odometer": 15279.0,
                    },
                    expected_reading_id,
                ),
            ],
        )

    def _plan(self, entries, *, logs=(), payments=(), km=149.38):
        day = date(2026, 12, 19)
        return gpsec_sync.plan_day_sync(
            day,
            [gpsec_sync.GpsecDailyRow("ABC123", "", "", km, None, None, "")],
            [{"id": "v1", "plate": "ABC123", "odometer": max(o for _, o in entries)}],
            list(payments),
            {"v1": entries},
            {},
            gpsec_sync.GpsecConfig(url="", user="u", password="p"),
            maintenance_logs=list(logs),
        )[0]

    def test_maintenance_repeating_previous_odometer_is_updated_with_payment(self):
        logs = [
            {"id": "s1", "entryId": "e1", "vehicleId": "v1", "performedOn": "2026-12-19", "odometer": 1000.0, "cost": 5, "notes": "n"},
            {"id": "s2", "entryId": "e1", "vehicleId": "v1", "performedOn": "2026-12-19", "odometer": 1000.0, "cost": 7, "notes": None},
        ]
        payments = [{"id": "p1", "vehicleId": "v1", "paidOn": "2026-12-19", "odometer": None, "amount": 9}]
        entries = [(date(2026, 12, 18), 1000.0), (date(2026, 12, 19), 1000.0)]
        item = self._plan(entries, logs=logs, payments=payments)
        self.assertEqual((item.status, item.action), ("dry_run", "update_records"))
        self.assertEqual(item.new_odometer, 1150.0)
        self.assertEqual(item.visit_ids, ("e1",))
        self.assertIsNone(item.reading_id)

        actions = gpsec_sync.build_record_actions(item.visit_ids, item.payment_id, logs, payments, item.new_odometer)
        self.assertEqual([a["type"] for a in actions], ["visit/updated", "income/saved"])
        self.assertEqual(actions[0]["replaced"], logs)
        self.assertEqual(actions[0]["logs"], [{**log, "odometer": 1150.0} for log in logs])
        self.assertEqual(actions[1]["income"], {**payments[0], "odometer": 1150.0})
        self.assertEqual(self._plan(entries, logs=logs).payment_id, None)

    def test_real_odometer_on_maintenance_is_respected(self):
        logs = [{"id": "s1", "entryId": "e1", "vehicleId": "v1", "performedOn": "2026-12-19", "odometer": 1080.0}]
        item = self._plan([(date(2026, 12, 18), 1000.0), (date(2026, 12, 19), 1080.0)], logs=logs)
        self.assertEqual(item.status, "skipped")
        self.assertIn("ya existe odómetro", item.reason)

    def test_pending_includes_day_whose_odometer_only_repeats(self):
        days = gpsec_sync.resolve_target_days(
            date(2026, 12, 22),
            pending=True,
            vehicles=[{"id": "v1"}],
            odo_dates_by_vehicle={"v1": [(date(2026, 12, 20), 1000.0), (date(2026, 12, 21), 1000.0)]},
        )
        self.assertEqual(days, [date(2026, 12, 21)])

    def test_run_sync_updates_maintenance_without_creating_reading(self):
        log = {"id": "s1", "entryId": "e1", "vehicleId": "v1", "performedOn": "2026-12-19", "odometer": 1000.0, "cost": 5}
        fleet = {
            "vehicles": [{"id": "v1", "plate": "ABC123", "odometer": 1000.0}],
            "readings": [{"id": "r0", "vehicleId": "v1", "readOn": "2026-12-18", "odometer": 1000.0}],
            "maintenanceLogs": [log],
        }
        calls = []

        def fake_api(base, token, method, path, *, payload=None, **kw):
            if method == "GET":
                return 200, fleet if path.endswith("/fleet") else {"today": "2026-12-20"}
            calls.append((method, path, payload))
            return 200, {"ok": True}

        client = mock.MagicMock()
        client.return_value.__enter__.return_value.query_daily_summary.return_value = [
            gpsec_sync.GpsecDailyRow("ABC123", "", "", 149.38, None, None, "")
        ]
        cfg = gpsec_sync.GpsecConfig(url="", user="u", password="p")
        with (
            mock.patch.object(gpsec_sync.mantalia_api, "api_request", side_effect=fake_api),
            mock.patch.object(gpsec_sync, "GpsecClient", client),
        ):
            report = gpsec_sync.run_sync(cfg, "http://x", "t", pending=True)
        self.assertEqual((report["synced"], report["errors"]), (1, 0))
        self.assertEqual(
            calls,
            [
                (
                    "POST",
                    "/api/v1/actions",
                    [{"type": "visit/updated", "replaced": [log], "logs": [{**log, "odometer": 1150.0}]}],
                )
            ],
        )

    def test_seconds_until_next_run_rolls_over_midnight(self):
        # 2026-12-17 02:00 UTC-5 -> next 01:05 is tomorrow (23h 05m = 83100s)
        now = datetime(2026, 12, 17, 7, 0, 0, tzinfo=timezone.utc)
        wait_s, target = gpsec_sync.seconds_until_next_run(1, 5, "America/Bogota", now=now)
        self.assertEqual(target.day, 18)
        self.assertEqual(int(wait_s), 23 * 3600 + 5 * 60)


if __name__ == "__main__":
    unittest.main()
