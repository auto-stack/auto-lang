#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO Cargo invocations) for PLAN-1519 (M8.5-A3):
  - Valid `m85.station-a-freeze/1` Station A joint freeze manifest passes;
  - Negative controls (all fail-closed):
      * Missing required Spark first-wave app (`M85_STATION_A_MISSING_APP`);
      * x86_64 ELF machine (`62`) injected instead of `EM_AARCH64` (`183`) (`M85_STATION_A_WRONG_ELF_MACHINE`);
      * Non-static AAC ELF rejected (`M85_STATION_A_WRONG_ELF_MACHINE`);
      * `default_product_impl != "RACE"` rejected (`M85_ISO_DEFAULT_NOT_RACE`);
      * Nonzero `unresolved_diff` rejected (`M85_STATION_A_UNRESOLVED_DIFF`);
      * Nonzero `symlinks_found` rejected (`M85_STATION_A_SYMLINK_FOUND`);
      * Nonzero `leftover_worktrees` / `lingering_processes` rejected (`M85_STATION_A_LEFTOVER_WORKTREE`);
      * Wrong `next_station` rejected (`M85_STATION_A_WRONG_NEXT_STATION`);
      * Missing or failed A1/A2/A3 receipt rejected (`M85_STATION_A_RECEIPT_INVALID`);
      * Tampered handwritten syntax (record & 1-byte temp-disk) rejected (`M85_ISO_HANDWRITTEN_TAMPERED`);
  - Live 5/5 on-disk handwritten syntax SHA-256 check;
  - Optional live verification of `$HOME/autostack/plan-artifacts/plan-1519/m85-a3/{station-a-freeze-manifest.json,a3-apps-parity.json}`;
  - Guide doc (`docs/guides/m85-station-a-signoff-and-handoff.md`) cross-check & tamper refusal.
"""

from __future__ import annotations

from collections import OrderedDict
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

import m85_a3_product_parity as a3  # noqa: E402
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


def _make_valid_station_a_freeze() -> dict:
    apps = OrderedDict()
    for idx, app_id in enumerate(a3.REQUIRED_SPARK_APPS):
        ch = f"{(idx + 1):x}"
        exp_val = a3.EXPECTED_APP_VALUES[app_id]
        apps[app_id] = OrderedDict([
            ("display_name", app_id.title()),
            ("source_repo", "auto-ui"),
            ("source_repo_head_sha", _hex(ch, 40)),
            ("same_source_sha256", _hex(ch)),
            ("expected_value", exp_val),
            ("standalone_verified", True),
            ("aac_elf", OrderedDict([
                ("rel_path", f"apps/{app_id}/{app_id}.aac.elf"),
                ("kind", "aac-static-elf64"),
                ("size_bytes", 4600),
                ("sha256", _hex(ch)),
                ("elf_machine", m8sdk.ELF_MACHINE_AARCH64),
                ("elf_machine_name", "EM_AARCH64"),
                ("static_elf", True),
                ("verified_exit_or_stdout", f"exit:{exp_val}"),
            ])),
            ("aa2r_elf", OrderedDict([
                ("rel_path", f"apps/{app_id}/{app_id}.aa2r.elf"),
                ("kind", "aa2r-native-elf64"),
                ("size_bytes", 4610000),
                ("sha256", _hex(ch)),
                ("elf_machine", m8sdk.ELF_MACHINE_AARCH64),
                ("elf_machine_name", "EM_AARCH64"),
                ("static_elf", False),
                ("verified_exit_or_stdout", f"value:{exp_val}"),
            ])),
            ("checked_abc", OrderedDict([
                ("rel_path", f"apps/{app_id}/{app_id}.abc"),
                ("kind", "checked-abc"),
                ("size_bytes", 640),
                ("sha256", _hex(ch)),
                ("elf_machine", None),
                ("elf_machine_name", None),
                ("static_elf", False),
                ("verified_exit_or_stdout", f"i32:{exp_val} (live_allocs=0)"),
            ])),
            ("sources", []),
        ])

    return OrderedDict([
        ("schema", a3.STATION_A_FREEZE_SCHEMA),
        ("generated_at_utc", "2026-12-28T05:00:00Z"),
        ("plan_id", a3.PLAN_ID),
        ("spec_delta", a3.SPEC_DELTA),
        ("station", a3.STATION),
        ("next_station", a3.NEXT_STATION),
        ("station_a_passed", True),
        ("target_triple", gate.TARGET_TRIPLE),
        ("target_abi", "AAPCS64"),
        ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
        ("default_product_impl", "RACE"),
        ("unresolved_diff", 0),
        ("symlinks_found", 0),
        ("leftover_worktrees", 0),
        ("lingering_processes", 0),
        ("receipts", OrderedDict([
            ("plan_1516_m8_freeze", {"schema": gate.FREEZE_MANIFEST_SCHEMA, "sha256": _hex("a"), "passed": True}),
            ("plan_1510_offline_sdk", {"schema": gate.SDK_MANIFEST_SCHEMA, "sha256": _hex("b"), "passed": True}),
            ("plan_1517_a1_isolation", {"schema": gate.A1_ISOLATION_RECEIPT_SCHEMA, "sha256": _hex("c"), "passed": True}),
            ("plan_1518_a2_matrix", {"schema": gate.DUAL_TRACK_PARITY_SCHEMA, "sha256": _hex("d"), "unresolved_diff": 0, "passed": True}),
            ("plan_1519_a3_product", {"schema": a3.A3_PRODUCT_PARITY_SCHEMA, "sha256": _hex("e"), "passed": True}),
            ("plan_1519_a3_apps_parity", {"schema": gate.DUAL_TRACK_PARITY_SCHEMA, "sha256": _hex("f"), "unresolved_diff": 0, "passed": True}),
            ("plan_1519_arm64_app_bundle", {"schema": a3.ARM64_APP_BUNDLE_SCHEMA, "sha256": _hex("9"), "passed": True}),
        ])),
        ("arm64_app_bundle", OrderedDict([
            ("schema", a3.ARM64_APP_BUNDLE_SCHEMA),
            ("target_triple", gate.TARGET_TRIPLE),
            ("target_elf_machine", m8sdk.ELF_MACHINE_AARCH64),
            ("target_elf_machine_name", "EM_AARCH64"),
            ("sdk_digest", _hex("b")),
            ("bundle_digest", _hex("8")),
            ("apps_count", len(apps)),
            ("files_count", 30),
            ("symlinks_found", 0),
            ("zero_dev_tree_dependency_verified", True),
            ("apps", apps),
        ])),
        ("handwritten_syntax_on_disk", _make_valid_handwritten()),
    ])


class TestStationAFreezeValidation(unittest.TestCase):
    def test_valid_station_a_freeze_passes(self):
        manifest = _make_valid_station_a_freeze()
        self.assertEqual(a3.validate_station_a_freeze(manifest, repo_root=REPO_ROOT), [])

    def test_neg_missing_app_rejected(self):
        m = _make_valid_station_a_freeze()
        del m["arm64_app_bundle"]["apps"]["autoterm"]
        self.assertIn(a3.ERR_FREEZE_MISSING_APP, _codes(a3.validate_station_a_freeze(m)))

    def test_neg_x86_64_elf_machine_rejected(self):
        # Inject EM_X86_64 (62) into AAC ELF
        m1 = _make_valid_station_a_freeze()
        m1["arm64_app_bundle"]["apps"]["counter"]["aac_elf"]["elf_machine"] = 62
        self.assertIn(a3.ERR_FREEZE_WRONG_ELF_MACHINE, _codes(a3.validate_station_a_freeze(m1)))

        # Inject EM_X86_64 (62) into AA2R ELF
        m2 = _make_valid_station_a_freeze()
        m2["arm64_app_bundle"]["apps"]["settings"]["aa2r_elf"]["elf_machine"] = 62
        self.assertIn(a3.ERR_FREEZE_WRONG_ELF_MACHINE, _codes(a3.validate_station_a_freeze(m2)))

        # Non-static AAC ELF rejected
        m3 = _make_valid_station_a_freeze()
        m3["arm64_app_bundle"]["apps"]["notes"]["aac_elf"]["static_elf"] = False
        self.assertIn(a3.ERR_FREEZE_WRONG_ELF_MACHINE, _codes(a3.validate_station_a_freeze(m3)))

    def test_neg_default_product_impl_not_race_rejected(self):
        m = _make_valid_station_a_freeze()
        m["default_product_impl"] = "AACE"
        self.assertIn(gate.ERR_DEFAULT_NOT_RACE, _codes(a3.validate_station_a_freeze(m)))

    def test_neg_unresolved_diff_rejected(self):
        m1 = _make_valid_station_a_freeze()
        m1["unresolved_diff"] = 1
        self.assertIn(a3.ERR_FREEZE_UNRESOLVED_DIFF, _codes(a3.validate_station_a_freeze(m1)))

        m2 = _make_valid_station_a_freeze()
        m2["receipts"]["plan_1518_a2_matrix"]["unresolved_diff"] = 1
        self.assertIn(a3.ERR_FREEZE_UNRESOLVED_DIFF, _codes(a3.validate_station_a_freeze(m2)))

    def test_neg_symlinks_and_leftover_worktrees_rejected(self):
        m1 = _make_valid_station_a_freeze()
        m1["symlinks_found"] = 1
        self.assertIn(a3.ERR_FREEZE_SYMLINK_FOUND, _codes(a3.validate_station_a_freeze(m1)))

        m2 = _make_valid_station_a_freeze()
        m2["arm64_app_bundle"]["symlinks_found"] = 1
        self.assertIn(a3.ERR_FREEZE_SYMLINK_FOUND, _codes(a3.validate_station_a_freeze(m2)))

        m3 = _make_valid_station_a_freeze()
        m3["leftover_worktrees"] = 1
        self.assertIn(a3.ERR_FREEZE_LEFTOVER_WORKTREE, _codes(a3.validate_station_a_freeze(m3)))

        m4 = _make_valid_station_a_freeze()
        m4["lingering_processes"] = 1
        self.assertIn(a3.ERR_FREEZE_LEFTOVER_WORKTREE, _codes(a3.validate_station_a_freeze(m4)))

    def test_neg_wrong_next_station_and_missing_receipt_rejected(self):
        m1 = _make_valid_station_a_freeze()
        m1["next_station"] = "M8.5-E"
        self.assertIn(a3.ERR_FREEZE_WRONG_NEXT_STATION, _codes(a3.validate_station_a_freeze(m1)))

        m2 = _make_valid_station_a_freeze()
        del m2["receipts"]["plan_1517_a1_isolation"]
        self.assertIn(a3.ERR_FREEZE_RECEIPT_INVALID, _codes(a3.validate_station_a_freeze(m2)))

        m3 = _make_valid_station_a_freeze()
        m3["receipts"]["plan_1518_a2_matrix"]["passed"] = False
        self.assertIn(a3.ERR_FREEZE_RECEIPT_INVALID, _codes(a3.validate_station_a_freeze(m3)))

    def test_neg_handwritten_syntax_record_and_1byte_disk_tamper(self):
        m = _make_valid_station_a_freeze()
        m["handwritten_syntax_on_disk"]["files"][0]["actual_sha256"] = _hex("0")
        self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(a3.validate_station_a_freeze(m)))

        with tempfile.TemporaryDirectory() as tmp:
            fake_repo = Path(tmp)
            for rel in gate.EXPECTED_HANDWRITTEN_SHA256:
                src = REPO_ROOT / rel
                dst = fake_repo / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_bytes(src.read_bytes())

            valid = _make_valid_station_a_freeze()
            self.assertEqual(a3.validate_station_a_freeze(valid, repo_root=fake_repo), [])

            target = fake_repo / "aac/syntax/syntax_lexer.at"
            raw = bytearray(target.read_bytes())
            raw[-1] ^= 0x01
            target.write_bytes(bytes(raw))
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(a3.validate_station_a_freeze(valid, repo_root=fake_repo)))


class TestLiveStationAArtifactsAndSignoffDoc(unittest.TestCase):
    def test_five_handwritten_syntax_files_unchanged_on_disk(self):
        hw = gate.verify_handwritten_syntax_on_disk(REPO_ROOT)
        self.assertEqual(hw["files_count"], 5)
        self.assertTrue(hw["all_present"], hw["missing"])
        self.assertTrue(hw["all_unchanged"], hw["mismatches"])

    def test_optional_live_station_a_freeze_and_apps_parity(self):
        a3_dir = Path.home() / "autostack/plan-artifacts/plan-1519/m85-a3"
        freeze_path = a3_dir / a3.FREEZE_MANIFEST_FILENAME
        apps_path = a3_dir / a3.APPS_PARITY_FILENAME
        if not freeze_path.is_file() or not apps_path.is_file():
            self.skipTest(f"live A3 artifacts not present under {a3_dir}")

        freeze = json.loads(freeze_path.read_text(encoding="utf-8"))
        v_freeze = a3.validate_station_a_freeze(freeze, repo_root=REPO_ROOT)
        self.assertEqual(v_freeze, [], f"live station-a-freeze violations: {v_freeze}")
        self.assertTrue(freeze["station_a_passed"])
        self.assertEqual(freeze["next_station"], "M8.5-B")
        self.assertEqual(freeze["default_product_impl"], "RACE")
        self.assertEqual(freeze["symlinks_found"], 0)
        self.assertEqual(freeze["leftover_worktrees"], 0)

        apps_parity = json.loads(apps_path.read_text(encoding="utf-8"))
        v_gate = gate.validate_dual_track_report(
            apps_parity, expected_case_ids=set(a3.REQUIRED_SPARK_APPS), repo_root=REPO_ROOT
        )
        self.assertEqual(v_gate, [], f"live a3-apps-parity gate violations: {v_gate}")
        self.assertTrue(apps_parity["passed"])
        self.assertEqual(apps_parity["summary"]["exact_match"], len(a3.REQUIRED_SPARK_APPS))
        self.assertEqual(apps_parity["summary"]["unresolved_diff"], 0)

    def test_signoff_doc_consistency_and_tamper_refusal(self):
        doc_path = REPO_ROOT / "docs/guides/m85-station-a-signoff-and-handoff.md"
        self.assertTrue(doc_path.is_file(), f"missing {doc_path}")

        freeze_path = Path.home() / "autostack/plan-artifacts/plan-1519/m85-a3" / a3.FREEZE_MANIFEST_FILENAME
        live_freeze = json.loads(freeze_path.read_text(encoding="utf-8")) if freeze_path.is_file() else None
        viols = a3.validate_signoff_doc(doc_path, freeze_manifest=live_freeze)
        self.assertEqual(viols, [], f"signoff doc violations: {viols}")

        original = doc_path.read_text(encoding="utf-8")
        with tempfile.TemporaryDirectory() as tmp:
            t1 = Path(tmp) / "tampered-app.md"
            t1.write_text(original.replace("autoterm", "REDACTED_APP"), encoding="utf-8")
            self.assertIn(a3.ERR_FREEZE_DOC_MISSING_TOKEN, _codes(a3.validate_signoff_doc(t1)))

            first_sha = next(iter(gate.EXPECTED_HANDWRITTEN_SHA256.values()))
            t2 = Path(tmp) / "tampered-sha.md"
            t2.write_text(original.replace(first_sha, _hex("0")), encoding="utf-8")
            self.assertIn(gate.ERR_HANDWRITTEN_TAMPERED, _codes(a3.validate_signoff_doc(t2)))


if __name__ == "__main__":
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\ntest_m85_a3_product_parity.py wall_seconds={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if not result.wasSuccessful():
        raise SystemExit(1)
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"FAIL: unit test wall time {elapsed:.3f}s exceeded {WALL_LIMIT_SECONDS:.3f}s limit")
        raise SystemExit(1)
    raise SystemExit(0)
