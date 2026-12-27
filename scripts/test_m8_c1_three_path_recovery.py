#!/usr/bin/env python3
"""Fast unit & negative-control tests (<= 10.000s, ZERO implicit builds) for PLAN-1515 (M8 C1).

Verifies:
  - Canonical `target_candidate_digest` computation & `m8.three-path-recovery/1` integration
    with `scripts/m8_isolation_audit.py::validate_three_path_recovery`;
  - Cross-path 0-byte convergence enforcement (target digest, 6 core artifacts, sdk_digest,
    replay_receipt_sha256, and product / memory_safety_1338 / amp_persistence sub-receipts);
  - Fail-closed negative controls for missing path, shared seed_kind/seed_digest, diverged
    artifact/replay digests, RACE fallback, non-zero leaks/false_accepts/external_calls,
    unrejected negative controls, leftover worktrees, and symlinks;
  - Direct filesystem fail-closed checks on `admit_seed_binary`, `admit_seed_snapshot`,
    and `admit_native_services` (missing seed, symlink, external crate dep, missing ld.lld,
    1-byte tampered seed);
  - Live `three-path-recovery.json` & `docs/guides/m8-three-path-recovery.md` consistency
    when `$AUTO_PLAN_ARTIFACTS/m8-c1/three-path-recovery.json` is present.
"""

from __future__ import annotations

import copy
import json
import os
from pathlib import Path
import struct
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_c1_three_path_recovery as c1  # noqa: E402
import m8_isolation_audit as m8_audit  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_minimal_aarch64_elf() -> bytes:
    """Minimal valid ELF64 little-endian EM_AARCH64 static header (64 bytes, 0 PHDRs)."""
    elf = bytearray(64)
    elf[0:4] = b"\x7fELF"
    elf[4] = 2  # ELF64
    elf[5] = 1  # Little-endian
    elf[6] = 1  # EV_CURRENT
    struct.pack_into("<HH", elf, 16, 2, 183)  # ET_EXEC, EM_AARCH64
    return bytes(elf)


def _make_valid_receipt() -> dict:
    core = {
        "aac1053_compile_exe": _hex("a"),
        "auto_parser_auto_elf": _hex("b"),
        "aav": _hex("c"),
        "aa2r": _hex("d"),
        "s_abc": _hex("e"),
        "frontend_5_modules_aggregate": _hex("f"),
    }
    target = c1.compute_target_candidate_digest(core)
    sdk_digest = _hex("9")
    replay_sha = _hex("8")
    sub_replays = {
        "product": {
            "passed": True,
            "cases_passed": 6,
            "sha256": _hex("7"),
            "race_invocations": 0,
            "project_rs_invocations": 0,
        },
        "memory_safety_1338": {
            "passed": True,
            "cases_passed": 4,
            "false_accepts": 0,
            "max_live_allocs": 0,
            "sha256": _hex("6"),
            "race_invocations": 0,
            "project_rs_invocations": 0,
        },
        "amp_persistence": {
            "passed": True,
            "cases_passed": 2,
            "external_calls": 0,
            "max_live_allocs": 0,
            "sha256": _hex("5"),
            "race_invocations": 0,
            "project_rs_invocations": 0,
        },
    }

    def mk_path(seed_kind: str, seed_digest: str, extra: dict) -> dict:
        base = {
            "isolated_env": True,
            "cache_cleared": True,
            "seed_kind": seed_kind,
            "seed_digest": seed_digest,
            "core_artifacts_sha256": dict(core),
            "produced_candidate_digest": target,
            "sdk_digest": sdk_digest,
            "isolation_audit": {
                "passed": True,
                "files_scanned": 50,
                "symlinks_found": 0,
                "violations_count": 0,
            },
            "cli_5_commands_passed": True,
            "replay_receipt_sha256": replay_sha,
            "replay_receipts": copy.deepcopy(sub_replays),
            "symlinks_found": 0,
            "stages": [{"name": "recover-and-replay", "status": "pass"}],
        }
        base.update(extra)
        return base

    return {
        "schema": c1.SCHEMA,
        "generated_at_utc": "2026-12-27T14:00:00Z",
        "target_triple": c1.TARGET_TRIPLE,
        "default_product_impl": "RACE",
        "target_candidate_digest": target,
        "paths": {
            "previous_ace": mk_path(
                "previous_ace_binary",
                _hex("1"),
                {"gen2_eq_gen3_zero_diff": True},
            ),
            "aa2r_zero_seed_rust_snapshot": mk_path(
                "aa2r_offline_rust_snapshot",
                _hex("2"),
                {"zero_auto_binaries": True, "zero_handwritten_race": True},
            ),
            "frozen_compatible_race": mk_path(
                "frozen_race_source_tag",
                _hex("3"),
                {"frozen_race_baseline_commit": c1.FROZEN_V06_M7_COMMIT},
            ),
        },
        "negative_controls": {
            "all_passed": True,
            "missing_seed": {
                "passed": True,
                "rejected_fail_closed": True,
                "fallback_occurred": False,
                "error_codes": ["m8.recovery/missing-seed"],
            },
            "missing_native_service": {
                "passed": True,
                "rejected_fail_closed": True,
                "fallback_occurred": False,
                "error_codes": ["m8.recovery/missing-native-service"],
            },
            "tampered_seed_or_artifact": {
                "passed": True,
                "rejected_fail_closed": True,
                "fallback_occurred": False,
                "seed_reject_code": "m8.recovery/tampered-seed",
                "sdk_reject_codes": ["aace.sdk/digest-mismatch"],
            },
        },
        "hygiene": {
            "leftover_worktrees": 0,
            "symlinks_total": 0,
            "handwritten_syntax_on_disk": 5,
            "handwritten_syntax_untouched": True,
        },
    }


class TestM8C1ReceiptValidation(unittest.TestCase):
    def test_valid_receipt_passes_both_validators(self):
        doc = _make_valid_receipt()
        audit_viols = m8_audit.validate_three_path_recovery(doc)
        self.assertEqual(audit_viols, [], f"unexpected audit violations: {audit_viols}")
        c1_res = c1.validate_c1_recovery_receipt(doc)
        self.assertTrue(c1_res["valid"], f"unexpected c1 violations: {c1_res}")

    def test_rejects_target_digest_and_core_artifact_divergence(self):
        # 1. produced_candidate_digest mismatch
        doc1 = _make_valid_receipt()
        doc1["paths"]["frozen_compatible_race"]["produced_candidate_digest"] = _hex("0")
        self.assertTrue(
            any(v["code"] == "M8_RECOVERY_DIGEST_MISMATCH" for v in m8_audit.validate_three_path_recovery(doc1))
        )
        # 2. single core artifact mismatch (1 path diverges on aac1053_compile_exe)
        doc2 = _make_valid_receipt()
        doc2["paths"]["aa2r_zero_seed_rust_snapshot"]["core_artifacts_sha256"]["aac1053_compile_exe"] = _hex("0")
        res2 = c1.validate_c1_recovery_receipt(doc2)
        self.assertFalse(res2["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_ARTIFACT_DIVERGENCE" for v in res2["violations"]))

    def test_rejects_missing_path_and_shared_seeds(self):
        # Missing path
        doc_miss = _make_valid_receipt()
        del doc_miss["paths"]["frozen_compatible_race"]
        self.assertTrue(
            any(v["code"] == "M8_RECOVERY_MISSING_PATH" for v in m8_audit.validate_three_path_recovery(doc_miss))
        )

        # Shared seed_kind
        doc_kind = _make_valid_receipt()
        doc_kind["paths"]["aa2r_zero_seed_rust_snapshot"]["seed_kind"] = doc_kind["paths"]["previous_ace"]["seed_kind"]
        self.assertTrue(
            any(v["code"] == "M8_RECOVERY_NON_INDEPENDENT_SEED" for v in m8_audit.validate_three_path_recovery(doc_kind))
        )

        # Shared seed_digest
        doc_dig = _make_valid_receipt()
        doc_dig["paths"]["frozen_compatible_race"]["seed_digest"] = doc_dig["paths"]["previous_ace"]["seed_digest"]
        self.assertTrue(
            any(v["code"] == "M8_RECOVERY_NON_INDEPENDENT_SEED" for v in m8_audit.validate_three_path_recovery(doc_dig))
        )

    def test_rejects_replay_and_sdk_divergence(self):
        # SDK digest divergence
        doc_sdk = _make_valid_receipt()
        doc_sdk["paths"]["aa2r_zero_seed_rust_snapshot"]["sdk_digest"] = _hex("0")
        res_sdk = c1.validate_c1_recovery_receipt(doc_sdk)
        self.assertFalse(res_sdk["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_SDK_DIGEST_DIVERGENCE" for v in res_sdk["violations"]))

        # B4 replay_receipt_sha256 divergence
        doc_rep = _make_valid_receipt()
        doc_rep["paths"]["frozen_compatible_race"]["replay_receipt_sha256"] = _hex("0")
        res_rep = c1.validate_c1_recovery_receipt(doc_rep)
        self.assertFalse(res_rep["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_REPLAY_DIVERGENCE" for v in res_rep["violations"]))

        # Sub-replay product sha256 divergence
        doc_prod = _make_valid_receipt()
        doc_prod["paths"]["previous_ace"]["replay_receipts"]["product"]["sha256"] = _hex("0")
        res_prod = c1.validate_c1_recovery_receipt(doc_prod)
        self.assertFalse(res_prod["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_SUB_REPLAY_DIVERGENCE" for v in res_prod["violations"]))

    def test_rejects_race_fallback_and_safety_or_amp_violations(self):
        doc_race = _make_valid_receipt()
        doc_race["paths"]["previous_ace"]["replay_receipts"]["product"]["race_invocations"] = 1
        res_race = c1.validate_c1_recovery_receipt(doc_race)
        self.assertFalse(res_race["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_RACE_FALLBACK" for v in res_race["violations"]))

        doc_safe = _make_valid_receipt()
        doc_safe["paths"]["aa2r_zero_seed_rust_snapshot"]["replay_receipts"]["memory_safety_1338"]["false_accepts"] = 1
        res_safe = c1.validate_c1_recovery_receipt(doc_safe)
        self.assertFalse(res_safe["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_SAFETY_VIOLATION" for v in res_safe["violations"]))

        doc_amp = _make_valid_receipt()
        doc_amp["paths"]["frozen_compatible_race"]["replay_receipts"]["amp_persistence"]["external_calls"] = 1
        res_amp = c1.validate_c1_recovery_receipt(doc_amp)
        self.assertFalse(res_amp["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_AMP_VIOLATION" for v in res_amp["violations"]))

    def test_rejects_negative_control_failure_and_hygiene_violations(self):
        doc_neg = _make_valid_receipt()
        doc_neg["negative_controls"]["missing_native_service"]["rejected_fail_closed"] = False
        res_neg = c1.validate_c1_recovery_receipt(doc_neg)
        self.assertFalse(res_neg["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_NEG_CONTROL_FAILED" for v in res_neg["violations"]))

        doc_wt = _make_valid_receipt()
        doc_wt["hygiene"]["leftover_worktrees"] = 1
        res_wt = c1.validate_c1_recovery_receipt(doc_wt)
        self.assertFalse(res_wt["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_LEFTOVER_WORKTREES" for v in res_wt["violations"]))

        doc_sym = _make_valid_receipt()
        doc_sym["hygiene"]["symlinks_total"] = 1
        res_sym = c1.validate_c1_recovery_receipt(doc_sym)
        self.assertFalse(res_sym["valid"])
        self.assertTrue(any(v["code"] == "M8_C1_SYMLINKS_TOTAL" for v in res_sym["violations"]))


class TestFailClosedAdmissionGates(unittest.TestCase):
    def test_missing_seed_and_tampered_seed_fail_closed(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            # Missing seed binary
            with self.assertRaises(c1.RecoveryError) as cm1:
                c1.admit_seed_binary(root / "no-such.exe")
            self.assertEqual(cm1.exception.code, "m8.recovery/missing-seed")

            # Valid ELF64 seed + 1-byte tamper
            elf_path = root / "seed.exe"
            elf_bytes = _make_minimal_aarch64_elf()
            elf_path.write_bytes(elf_bytes)
            good = c1.admit_seed_binary(elf_path)
            self.assertEqual(good["elf_machine"], "EM_AARCH64")

            # Symlink seed rejected
            sym_path = root / "seed-link.exe"
            sym_path.symlink_to(elf_path)
            with self.assertRaises(c1.RecoveryError) as cm_sym:
                c1.admit_seed_binary(sym_path)
            self.assertEqual(cm_sym.exception.code, "m8.recovery/missing-seed")

            # 1-byte flip rejected against expected_sha256
            flipped = bytearray(elf_bytes)
            flipped[-1] ^= 0x01
            elf_path.write_bytes(bytes(flipped))
            with self.assertRaises(c1.RecoveryError) as cm_tamp:
                c1.admit_seed_binary(elf_path, expected_sha256=good["sha256"])
            self.assertEqual(cm_tamp.exception.code, "m8.recovery/tampered-seed")

    def test_snapshot_external_dep_and_missing_native_service_fail_closed(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            # Missing snapshot dir
            with self.assertRaises(c1.RecoveryError) as cm1:
                c1.admit_seed_snapshot(root / "missing-snap")
            self.assertEqual(cm1.exception.code, "m8.recovery/missing-seed")

            # Snapshot with external `source = ` in Cargo.lock rejected
            snap = root / "bad-snap"
            ws = snap / "workspace"
            for crate in ("aa2r_recovered", "aav_recovered", "autoparser_recovered", "aac_recovered"):
                (ws / crate).mkdir(parents=True)
                (ws / crate / "Cargo.toml").write_text(f"[package]\nname = \"{crate}\"\nversion = \"0.1.0\"\n", encoding="utf-8")
            (ws / "Cargo.toml").write_text("[workspace]\nmembers = []\n", encoding="utf-8")
            (ws / "Cargo.lock").write_text('version = 4\n[[package]]\nname = "evil"\nsource = "registry+https://crates.io"\n', encoding="utf-8")
            with self.assertRaises(c1.RecoveryError) as cm2:
                c1.admit_seed_snapshot(snap)
            self.assertEqual(cm2.exception.code, "m8.recovery/external-dep-forbidden")

            # Missing native services (ld.lld / ace-aac-bridge)
            dummy = root / "dummy"
            dummy.write_bytes(_make_minimal_aarch64_elf())
            with self.assertRaises(c1.RecoveryError) as cm3:
                c1.admit_native_services(dummy, root / "missing-ld.lld", root / "missing.a")
            self.assertEqual(cm3.exception.code, "m8.recovery/missing-native-service")


class TestLiveReceiptAndGuideConsistency(unittest.TestCase):
    def test_live_receipt_and_guide_when_present(self):
        art_base = Path(
            os.environ.get(
                "AUTO_PLAN_ARTIFACTS",
                str(Path.home() / "autostack/plan-artifacts/plan-1515"),
            )
        )
        receipt_path = art_base / "m8-c1" / c1.RECEIPT_FILENAME
        guide_path = REPO_ROOT / "docs/guides/m8-three-path-recovery.md"
        if not receipt_path.is_file():
            # Allow running unit tests before `--run` has finished; still validate guide if present
            if guide_path.is_file():
                text = guide_path.read_text(encoding="utf-8")
                self.assertIn("m8.three-path-recovery/1", text)
            return

        doc = json.loads(receipt_path.read_text(encoding="utf-8"))
        audit_viols = m8_audit.validate_three_path_recovery(doc)
        self.assertEqual(audit_viols, [], f"live receipt failed m8_isolation_audit: {audit_viols}")
        c1_res = c1.validate_c1_recovery_receipt(doc)
        self.assertTrue(c1_res["valid"], f"live receipt failed C1 validator: {c1_res}")

        self.assertTrue(guide_path.is_file(), f"missing guide: {guide_path}")
        guide_text = guide_path.read_text(encoding="utf-8")
        for token in (
            "m8.three-path-recovery/1",
            "previous_ace",
            "aa2r_zero_seed_rust_snapshot",
            "frozen_compatible_race",
            "v0.6-M7",
            "ec0e41fe15",
            "missing_seed",
            "missing_native_service",
            "tampered_seed_or_artifact",
            doc["target_candidate_digest"][:16],
            doc["convergence"]["sdk_digest"][:16],
            doc["convergence"]["replay_receipt_sha256"][:16],
        ):
            self.assertIn(token, guide_text, f"guide missing live token `{token}`")


def main() -> int:
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"test_m8_c1_three_path_recovery elapsed: {elapsed:.3f}s (limit <= {WALL_LIMIT_SECONDS:.3f}s)")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"FAIL: exceeded {WALL_LIMIT_SECONDS:.3f}s wall limit!", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
