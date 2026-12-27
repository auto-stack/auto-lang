#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO KVM/Cargo invocations) for PLAN-1523 (M8.5-B):
  - Valid `m85.station-b-kvm-receipt/1` receipt passes with 0 violations;
  - Negative controls (all fail-closed):
      * Bad schema (`M85_STATION_B_BAD_SCHEMA`);
      * Missing KVM acceleration (`kvm_enabled=False` or missing `-accel kvm`) (`M85_STATION_B_KVM_NOT_ENABLED`);
      * Duplicate `boot_id` across 3 boots (`M85_STATION_B_DUPLICATE_BOOT_ID`);
      * Broken `cold_marker` lifecycle (`M85_STATION_B_MARKER_LIFECYCLE`);
      * Mutated read-only base disk or payload disk SHA-256 (`M85_STATION_B_BASE_IMAGE_MUTATED`);
      * Wrong guest arch `x86_64` or `pid1_elf_machine=62` (`M85_STATION_B_WRONG_GUEST_ARCH`);
      * `rustc` present in guest (`M85_STATION_B_RUSTC_PRESENT`);
      * Missing app or nonzero `aav_live_allocs` (`M85_STATION_B_APP_EXEC_FAILED`);
      * Corrupt upgrade accepted (`M85_STATION_B_LIFECYCLE_FAILED`);
      * Missing OS-112 row or missing honest `cosmic_wayland_gui_boundary` (`M85_STATION_B_OS112_REAUDIT_INVALID`);
      * `default_product_impl != "RACE"` (`M85_ISO_DEFAULT_NOT_RACE`);
      * Nonzero `symlinks_found` (`M85_STATION_B_SYMLINK_FOUND`);
      * Tampered handwritten syntax (record & 1-byte temp-disk) (`M85_ISO_HANDWRITTEN_TAMPERED`);
  - Live 5/5 on-disk handwritten syntax SHA-256 check;
  - Optional live verification of `$HOME/autostack/plan-artifacts/plan-1523/m85-b/station-b-kvm-receipt.json`;
  - Guide doc (`docs/guides/m85-station-b-kvm-verification.md`) cross-check & tamper refusal.
"""

from __future__ import annotations

from collections import OrderedDict
import copy
import json
from pathlib import Path
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_b_kvm_guest_verify as sb  # noqa: E402
import m85_dual_track_gate as gate  # noqa: E402
import m8_sdk_package as m8sdk  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _codes(viols: list[dict[str, str]]) -> set[str]:
    return {v["code"] for v in viols}


def _make_valid_handwritten() -> dict:
    return OrderedDict([
        ("files_count", 5),
        ("expected_count", 5),
        ("all_present", True),
        ("all_unchanged", True),
        ("missing", []),
        ("mismatches", []),
        ("files", [
            OrderedDict([
                ("path", rel),
                ("present", True),
                ("unchanged", True),
                ("expected_sha256", sha),
                ("actual_sha256", sha),
                ("bytes", 1024),
            ])
            for rel, sha in gate.EXPECTED_HANDWRITTEN_SHA256.items()
        ]),
    ])


def _make_valid_apps_exec() -> dict:
    apps = OrderedDict()
    for app_id, exp in sb.EXPECTED_APP_VALUES.items():
        apps[app_id] = OrderedDict([
            ("expected_value", exp),
            ("aac", OrderedDict([("exit_code", exp), ("passed", True)])),
            ("aa2r", OrderedDict([("exit_code", 0), ("stdout", f"value:{exp}"), ("passed", True)])),
            ("aav", OrderedDict([
                ("exit_code", 0),
                ("status", "OK"),
                ("result", f"i32:{exp}"),
                ("steps", 100),
                ("live_allocs", 0),
                ("passed", True),
            ])),
            ("all_three_passed", True),
        ])
    return OrderedDict([
        ("apps_count", 6),
        ("total_runs", 18),
        ("passed_runs", 18),
        ("max_aav_live_allocs", 0),
        ("apps", apps),
    ])


def _make_valid_receipt() -> dict:
    cold_nonce = "aabbccdd11223344"
    apps_exec = _make_valid_apps_exec()
    os112_rows = []
    for idx, cell in enumerate(sb.OS112_AV_EXCLUDED_CELLS, 1):
        exp = sb.EXPECTED_APP_VALUES[cell["station_b_app"]]
        os112_rows.append(OrderedDict([
            ("row_index", idx),
            ("os112_app_id", cell["os112_app_id"]),
            ("os112_mode", cell["os112_mode"]),
            ("os112_status", "excluded"),
            ("os112_reason", cell["os112_reason"]),
            ("station_b_app", cell["station_b_app"]),
            ("aace_aav_in_guest_result", f"i32:{exp}"),
            ("aace_aav_live_allocs", 0),
            ("aace_aac_in_guest_exit", exp),
            ("aace_aa2r_in_guest_stdout", f"value:{exp}"),
            ("aace_guest_execution_verdict", sb.OS112_AACE_EXEC_VERDICT),
            ("cosmic_wayland_gui_verdict", sb.COSMIC_WAYLAND_BOUNDARY_STATUS),
        ]))

    return OrderedDict([
        ("schema", sb.STATION_B_KVM_RECEIPT_SCHEMA),
        ("generated_at_utc", "2026-12-28T05:00:00Z"),
        ("plan_id", sb.PLAN_ID),
        ("spec_delta", sb.SPEC_DELTA),
        ("station", sb.STATION),
        ("next_station", sb.NEXT_STATION),
        ("passed", True),
        ("target_triple", gate.TARGET_TRIPLE),
        ("target_abi", "AAPCS64"),
        ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
        ("default_product_impl", "RACE"),
        ("host_machine", "aarch64"),
        ("host_kernel", "6.11.0-1014-nvidia"),
        ("guest_image_provenance", sb.GUEST_IMAGE_PROVENANCE),
        ("qmp_kvm_probe", OrderedDict([
            ("vm_name", "m85b-qmp-test"),
            ("bwrap_isolated", True),
            ("qemu_version", "QEMU emulator version 8.2.2"),
            ("qemu_sha256", _hex("a")),
            ("kvm_present", True),
            ("kvm_enabled", True),
            ("qmp_status", "prelaunch"),
            ("exit_code", 0),
            ("elapsed_seconds", 0.06),
            ("qemu_argv", [
                "qemu-system-aarch64", "-machine", "virt", "-accel", "kvm",
                "-cpu", "host", "-smp", "4", "-m", "2048", "-nographic", "-nodefaults", "-S",
            ]),
        ])),
        ("disk_immutability", OrderedDict([
            ("payload_disk_sha256_before", _hex("b")),
            ("payload_disk_sha256_after", _hex("b")),
            ("payload_disk_immutable", True),
            ("state_base_sha256_before", _hex("c")),
            ("state_base_sha256_after", _hex("c")),
            ("state_base_immutable", True),
        ])),
        ("boots", OrderedDict([
            ("cold", OrderedDict([
                ("round", "cold"),
                ("nonce", cold_nonce),
                ("qemu_exit_code", 0),
                ("wall_seconds", 1.5),
                ("guest_uname_m", "aarch64"),
                ("boot_id", "11111111-1111-4111-8111-111111111111"),
                ("pid1_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
                ("guest_rustc_absent", True),
                ("cold_marker_before", "ABSENT"),
                ("bundle_sha256_verified_in_guest", True),
            ])),
            ("reopen", OrderedDict([
                ("round", "reopen"),
                ("nonce", "2233445566778899"),
                ("qemu_exit_code", 0),
                ("wall_seconds", 1.2),
                ("guest_uname_m", "aarch64"),
                ("boot_id", "22222222-2222-4222-8222-222222222222"),
                ("pid1_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
                ("guest_rustc_absent", True),
                ("cold_marker_before", f"PRESENT:{cold_nonce}"),
                ("bundle_sha256_verified_in_guest", True),
            ])),
            ("fresh", OrderedDict([
                ("round", "fresh"),
                ("nonce", "9988776655443322"),
                ("qemu_exit_code", 0),
                ("wall_seconds", 1.3),
                ("guest_uname_m", "aarch64"),
                ("boot_id", "33333333-3333-4333-8333-333333333333"),
                ("pid1_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
                ("guest_rustc_absent", True),
                ("cold_marker_before", "ABSENT"),
                ("bundle_sha256_verified_in_guest", True),
            ])),
        ])),
        ("guest_app_execution_cold", copy.deepcopy(apps_exec)),
        ("guest_app_execution_fresh", copy.deepcopy(apps_exec)),
        ("guest_lifecycle", OrderedDict([
            ("persistence_across_reopen_passed", True),
            ("userdata_utf8_sha256", _hex("d")),
            ("upgrade_v1_to_v2_preserved_data", True),
            ("corrupt_1byte_upgrade_rejected_before_activation", True),
            ("rollback_v2_to_v1_preserved_data", True),
            ("service_disconnect_reconnect_passed", True),
        ])),
        ("os112_exclusion_reaudit", OrderedDict([
            ("reclassified_rows_count", 10),
            ("reclassified_rows_passed", 10),
            ("rows", os112_rows),
        ])),
        ("honest_boundaries", OrderedDict([
            ("guest_image_provenance", sb.GUEST_IMAGE_PROVENANCE),
            ("cosmic_wayland_gui_boundary", OrderedDict([
                ("status", sb.COSMIC_WAYLAND_BOUNDARY_STATUS),
                ("wayland_compositor_booted", False),
            ])),
        ])),
        ("handwritten_syntax_on_disk", _make_valid_handwritten()),
        ("symlinks_found", 0),
        ("leftover_worktrees", 0),
    ])


class TestStationBKvmVerification(unittest.TestCase):
    def test_valid_receipt_passes(self) -> None:
        receipt = _make_valid_receipt()
        viols = sb.validate_station_b_receipt(receipt)
        self.assertEqual(viols, [])

    def test_bad_schema_rejected(self) -> None:
        r = _make_valid_receipt()
        r["schema"] = "m85.station-b-kvm-receipt/999"
        self.assertIn(sb.ERR_BAD_SCHEMA, _codes(sb.validate_station_b_receipt(r)))

    def test_missing_kvm_acceleration_rejected(self) -> None:
        r1 = _make_valid_receipt()
        r1["qmp_kvm_probe"]["kvm_enabled"] = False
        self.assertIn(sb.ERR_KVM_NOT_ENABLED, _codes(sb.validate_station_b_receipt(r1)))

        r2 = _make_valid_receipt()
        r2["qmp_kvm_probe"]["qemu_argv"] = ["qemu-system-aarch64", "-machine", "virt", "-accel", "tcg"]
        self.assertIn(sb.ERR_KVM_NOT_ENABLED, _codes(sb.validate_station_b_receipt(r2)))

    def test_duplicate_boot_id_rejected(self) -> None:
        r = _make_valid_receipt()
        r["boots"]["reopen"]["boot_id"] = r["boots"]["cold"]["boot_id"]
        self.assertIn(sb.ERR_DUPLICATE_BOOT_ID, _codes(sb.validate_station_b_receipt(r)))

    def test_broken_cold_marker_lifecycle_rejected(self) -> None:
        r = _make_valid_receipt()
        r["boots"]["fresh"]["cold_marker_before"] = f"PRESENT:{r['boots']['cold']['nonce']}"
        self.assertIn(sb.ERR_MARKER_LIFECYCLE, _codes(sb.validate_station_b_receipt(r)))

    def test_mutated_base_image_rejected(self) -> None:
        r = _make_valid_receipt()
        r["disk_immutability"]["state_base_sha256_after"] = _hex("f")
        self.assertIn(sb.ERR_BASE_IMAGE_MUTATED, _codes(sb.validate_station_b_receipt(r)))

    def test_wrong_guest_arch_rejected(self) -> None:
        r = _make_valid_receipt()
        r["boots"]["cold"]["guest_uname_m"] = "x86_64"
        r["boots"]["cold"]["pid1_elf_machine"] = 62
        self.assertIn(sb.ERR_WRONG_GUEST_ARCH, _codes(sb.validate_station_b_receipt(r)))

    def test_guest_rustc_present_rejected(self) -> None:
        r = _make_valid_receipt()
        r["boots"]["cold"]["guest_rustc_absent"] = False
        self.assertIn(sb.ERR_RUSTC_PRESENT, _codes(sb.validate_station_b_receipt(r)))

    def test_missing_app_and_nonzero_aav_live_allocs_rejected(self) -> None:
        r1 = _make_valid_receipt()
        del r1["guest_app_execution_cold"]["apps"]["settings"]
        self.assertIn(sb.ERR_APP_EXEC_FAILED, _codes(sb.validate_station_b_receipt(r1)))

        r2 = _make_valid_receipt()
        r2["guest_app_execution_cold"]["apps"]["notes"]["aav"]["live_allocs"] = 1
        r2["guest_app_execution_cold"]["max_aav_live_allocs"] = 1
        self.assertIn(sb.ERR_APP_EXEC_FAILED, _codes(sb.validate_station_b_receipt(r2)))

    def test_corrupt_upgrade_accepted_rejected(self) -> None:
        r = _make_valid_receipt()
        r["guest_lifecycle"]["corrupt_1byte_upgrade_rejected_before_activation"] = False
        self.assertIn(sb.ERR_LIFECYCLE_FAILED, _codes(sb.validate_station_b_receipt(r)))

    def test_os112_missing_row_or_dishonest_wayland_rejected(self) -> None:
        r1 = _make_valid_receipt()
        r1["os112_exclusion_reaudit"]["rows"].pop()
        self.assertIn(sb.ERR_OS112_REAUDIT_INVALID, _codes(sb.validate_station_b_receipt(r1)))

        r2 = _make_valid_receipt()
        r2["honest_boundaries"]["cosmic_wayland_gui_boundary"]["status"] = "FABRICATED_PASS"
        self.assertIn(sb.ERR_OS112_REAUDIT_INVALID, _codes(sb.validate_station_b_receipt(r2)))

    def test_default_not_race_and_symlinks_rejected(self) -> None:
        r = _make_valid_receipt()
        r["default_product_impl"] = "AACE"
        r["symlinks_found"] = 1
        codes = _codes(sb.validate_station_b_receipt(r))
        self.assertIn(gate.ERR_DEFAULT_NOT_RACE, codes)
        self.assertIn(sb.ERR_SYMLINK_FOUND, codes)

    def test_tampered_handwritten_syntax_record_and_disk_rejected(self) -> None:
        r = _make_valid_receipt()
        r["handwritten_syntax_on_disk"]["files"][0]["actual_sha256"] = _hex("0")
        r["handwritten_syntax_on_disk"]["all_unchanged"] = False
        self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(sb.validate_station_b_receipt(r)))

        with tempfile.TemporaryDirectory() as td:
            fake_repo = Path(td)
            for idx, (rel, _sha) in enumerate(gate.EXPECTED_HANDWRITTEN_SHA256.items()):
                p = fake_repo / rel
                p.parent.mkdir(parents=True, exist_ok=True)
                real_bytes = (REPO_ROOT / rel).read_bytes()
                if idx == 0:
                    mut = bytearray(real_bytes)
                    mut[0] ^= 0x01
                    p.write_bytes(bytes(mut))
                else:
                    p.write_bytes(real_bytes)
            viols = sb.validate_station_b_receipt(_make_valid_receipt(), repo_root=fake_repo)
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(viols))

    def test_live_handwritten_syntax_on_disk_unchanged(self) -> None:
        viols = sb.validate_station_b_receipt(_make_valid_receipt(), repo_root=REPO_ROOT)
        self.assertEqual(viols, [])

    def test_optional_live_station_b_receipt_valid_and_zero_symlinks(self) -> None:
        live_dir = Path.home() / "autostack/plan-artifacts/plan-1523/m85-b"
        live_receipt = live_dir / sb.RECEIPT_FILENAME
        if not live_receipt.is_file():
            self.skipTest(f"Live Station B receipt not present at {live_receipt}")
        data = json.loads(live_receipt.read_text(encoding="utf-8"))
        viols = sb.validate_station_b_receipt(data, repo_root=REPO_ROOT)
        self.assertEqual(viols, [], f"Live receipt violations: {viols}")
        self.assertEqual(sb.count_symlinks(live_dir), [])

    def test_station_b_doc_verify_and_tamper_refusal(self) -> None:
        doc_path = REPO_ROOT / "docs/guides/m85-station-b-kvm-verification.md"
        viols = sb.verify_station_b_doc(doc_path)
        self.assertEqual(viols, [], f"Doc violations: {viols}")

        with tempfile.TemporaryDirectory() as td:
            tampered = Path(td) / "tampered.md"
            text = doc_path.read_text(encoding="utf-8").replace(sb.COSMIC_WAYLAND_BOUNDARY_STATUS, "REDACTED")
            tampered.write_text(text, encoding="utf-8")
            t_viols = sb.verify_station_b_doc(tampered)
            self.assertIn(sb.ERR_DOC_MISSING_TOKEN, _codes(t_viols))


def main() -> int:
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestStationBKvmVerification)
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\n[test_m85_b_kvm_guest_verify] elapsed={elapsed:.3f}s limit={WALL_LIMIT_SECONDS:.3f}s")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: exceeded wall time limit ({elapsed:.3f}s > {WALL_LIMIT_SECONDS:.3f}s)", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
