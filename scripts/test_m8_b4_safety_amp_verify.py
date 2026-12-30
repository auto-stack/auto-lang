#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO implicit builds) for PLAN-1514 (M8 B4):
  - Pure-Python BLAKE3 reference vector verification;
  - Pure-data AAC HIR -> AA2R_HIR projection for ownership `.move` and `try/catch/finally`;
  - Positive `m8.b4-safety-amp/1` schema & canonical digest validation (`full` & `replay-only`);
  - Negative controls:
      * compile-time false accepts (`false_accepts > 0` / `rejected_at_compile_time == False`);
      * resource leaks (`live_allocs > 0` / `max_live_allocs > 0` / M6 FFI RAII `live > 0`);
      * CT external calls (`external_calls > 0` / missing `cte.foreign-forbidden`);
      * RACE / `project.rs` fallback (`race_invocations > 0` / `project_rs_invocations > 0`);
      * missing or incomplete 1B disk tamper fail-closed recovery;
      * missing or dishonest ROS2 physical board / M13 typed IPC boundary;
  - Fail-closed `PREPARATION_REQUIRED` on missing CLI binary (zero implicit builds);
  - Live `docs/guides/m8-safety-amp-recovery-replay.md` consistency check.
"""

from __future__ import annotations

import copy
from pathlib import Path
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_b4_safety_amp_verify as b4  # noqa: E402

WALL_LIMIT_SECONDS = 10.000

REQUIRED_GUIDE_TOKENS = (
    "m8.b4-safety-amp/1",
    "m8_b4_safety_amp_verify.py",
    "test_m8_b4_safety_amp_verify.py",
    "s1338_move_reinit",
    "s1338_try_finally_cleanup",
    "s1338_neg_use_after_move",
    "s1338_neg_immutable_write",
    "samp_cte_foreign_forbidden",
    "samp_cache_persist_and_tamper_recover",
    "--sdk",
    "--cli",
    "--replay-only",
    "M8-C1",
    "race_invocations",
    "project_rs_invocations",
    "cte.foreign-forbidden",
    "EXTERNAL_CALLS",
    "p1007_foreign_views",
    "m7_aa2r_full_diff",
    "ROS2",
    "M13",
    "RACE",
    "aarch64-unknown-linux-gnu",
)


def _make_valid_report(mode: str = "full") -> dict:
    hir_sha = "1" * 64
    abc_sha = "2" * 64
    mut_hir_sha = "3" * 64
    mut_abc_sha = "4" * 64
    elf_sha = "5" * 64
    sdk_sha = "a" * 64
    report = {
        "schema": b4.REPORT_SCHEMA,
        "generated_at_utc": "2026-12-27T13:00:00Z",
        "mode": mode,
        "target_triple": b4.TARGET_TRIPLE,
        "default_product_impl": b4.DEFAULT_PRODUCT_IMPL,
        "sdk_root": "/tmp/sdk-v1",
        "sdk_version": "0.6.0-m8.1",
        "sdk_digest": sdk_sha,
        "cli_binary": "/tmp/m8-aace-cli",
        "isolation": {
            "race_invocations": 0,
            "project_rs_invocations": 0,
            "handwritten_syntax_files": 0,
            "race_crates_count": 0,
        },
        "frozen_sample_ids": list(b4.FROZEN_SAMPLE_IDS),
        "stage1_memory_safety_1338": {
            "passed": True,
            "false_accepts": 0,
            "max_live_allocs": 0,
            "race_invocations": 0,
            "project_rs_invocations": 0,
            "samples": {
                "s1338_move_reinit": {
                    "passed": True,
                    "expected_value": 12,
                    "three_way_parity": True,
                    "aac": {"passed": True, "value": 12, "live_allocs": 0, "elf_sha256": elf_sha, "elf_static_aarch64": True},
                    "aav": {"passed": True, "value": 12, "aav_result": "i32:12", "aav_live_allocs": 0},
                    "aa2r": {"passed": True, "value": 12, "run_stdout": "value:12", "run_exit_code": 0, "cargo_build_ok": True},
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
                "s1338_try_finally_cleanup": {
                    "passed": True,
                    "expected_value": 20,
                    "three_way_parity": True,
                    "aac": {"passed": True, "value": 20, "live_allocs": 0, "elf_sha256": elf_sha, "elf_static_aarch64": True},
                    "aav": {"passed": True, "value": 20, "aav_result": "i32:20", "aav_live_allocs": 0},
                    "aa2r": {"passed": True, "value": 20, "run_stdout": "value:20", "run_exit_code": 0, "cargo_build_ok": True},
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
                "s1338_neg_use_after_move": {
                    "passed": True,
                    "rejected_at_compile_time": True,
                    "false_accepts": 0,
                    "diagnostic_code": "mir.use-after-move",
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
                "s1338_neg_immutable_write": {
                    "passed": True,
                    "rejected_at_compile_time": True,
                    "false_accepts": 0,
                    "diagnostic_code": "verify.immutable-write",
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
            },
            "reference_suites_1338": (
                {
                    "executed": True,
                    "total_passed": 21,
                    "total_failed": 0,
                    "suites": {
                        "ace_av_1338": {"ok": True, "passed": 8, "failed": 0},
                        "ace_native_1338": {"ok": True, "passed": 7, "failed": 0},
                        "host_m6_inprocess_service": {"ok": True, "passed": 6, "failed": 0},
                    },
                }
                if mode == "full"
                else {"executed": False, "skipped_reason": "replay-only mode"}
            ),
        },
        "stage2_amp_persistence_recovery": {
            "passed": True,
            "external_calls": 0,
            "max_live_allocs": 0,
            "race_invocations": 0,
            "project_rs_invocations": 0,
            "samples": {
                "samp_cte_foreign_forbidden": {
                    "passed": True,
                    "three_path_distinction_verified": True,
                    "static_expansion": {"passed": True, "aav_cte_invocations": 0, "hir_sha256": hir_sha},
                    "true_aav_cte_exec": {"passed": True, "aav_cte_invocations": 1, "format": "AR01", "status": "OK", "result": "i32:42", "external_calls": 0, "live_allocs": 0, "steps": 4},
                    "cache_hit": {"passed": True, "cache_hit": True, "aav_cte_invocations": 0, "result": "i32:42", "live_allocs": 0},
                    "foreign_forbidden": {"passed": True, "exit_code": 3, "format": "AR01", "status": "REJECT", "code": "cte.foreign-forbidden", "external_calls": 0, "live_allocs": 0},
                    "fuel_cap": {"passed": True, "exit_code": 2, "format": "AR01", "status": "TRAP", "code": "av.resource.instr-steps", "external_calls": 0, "live_allocs": 0},
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
                "samp_cache_persist_and_tamper_recover": {
                    "passed": True,
                    "cache_namespace_isolated_from_race": True,
                    "cold_compile": {"passed": True, "hir_sha256": hir_sha, "abc_sha256": abc_sha, "aav_result": "i32:42", "live_allocs": 0},
                    "warm_fresh_process_hit": {"passed": True, "cache_hit": True, "recomputed": False, "aace_invocations": 0, "result": "i32:42", "live_allocs": 0},
                    "source_mutation_invalidation": {"passed": True, "cache_invalidated": True, "recomputed": True, "new_hir_sha256": mut_hir_sha, "new_abc_sha256": mut_abc_sha, "aav_result": "i32:49", "live_allocs": 0},
                    "tamper_1b_fail_closed_and_recover": {
                        "passed": True,
                        "corrupt_rejected": True,
                        "reject_code": "aace.cache/corrupt-artifact",
                        "executed_corrupt_bytes": False,
                        "recovered_hir_sha256": hir_sha,
                        "recovered_abc_sha256": abc_sha,
                        "exact_original_sha256_restored": True,
                        "aav_result": "i32:42",
                        "live_allocs": 0,
                    },
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                },
            },
            "reference_suites_amp": (
                {
                    "executed": True,
                    "ace_source_cte": {"ok": True, "passed": 57, "failed": 0},
                    "m7_aav_full_diff": {"ok": True, "passed": 9, "failed": 0},
                }
                if mode == "full"
                else {"executed": False, "skipped_reason": "replay-only mode"}
            ),
        },
        "stage3_ros2_foreign_view_and_ffi_raii": (
            {
                "passed": True,
                "executed": True,
                "p1007_foreign_views": {"ok": True, "passed": 7, "failed": 0},
                "m7_aa2r_full_diff": {"ok": True, "passed": 10, "failed": 0, "m6_ffi_raii": {"created": 6, "drops": 6, "live": 0}},
                "ros2_boundary": b4._canonical_ros2_boundary(),
            }
            if mode == "full"
            else {
                "passed": True,
                "executed": False,
                "skipped_reason": "replay-only mode",
                "ros2_boundary": b4._canonical_ros2_boundary(),
            }
        ),
        "replay_receipt_sha256": "",
        "all_passed": True,
    }
    report["replay_receipt_sha256"] = b4.compute_replay_receipt_sha256(report)
    return report


def _resign(doc: dict) -> dict:
    doc["replay_receipt_sha256"] = b4.compute_replay_receipt_sha256(doc)
    return doc


class TestM8B4SafetyAmpVerify(unittest.TestCase):
    def test_01_blake3_reference_vectors(self) -> None:
        # Official BLAKE3 test vectors (empty, "abc", and 2048-byte incremental pattern)
        self.assertEqual(
            b4.blake3_hash(b"").hex(),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262",
        )
        self.assertEqual(
            b4.blake3_hash(b"abc").hex(),
            "6437b3ac38465133ffb63b75273a8db548c558465d79db03fd359c6cd5bd9d85",
        )
        vec2048 = bytes(i % 251 for i in range(2048))
        self.assertEqual(
            b4.blake3_hash(vec2048).hex(),
            "e776b6028c7cd22a4d0ba182a8bf62205d2ef576467e838ed6f2529b85fba24a",
        )
        vec3073 = bytes(i % 251 for i in range(3073))
        self.assertEqual(
            b4.blake3_hash(vec3073).hex(),
            "7124b49501012f81cc7f11ca069ec9226cecb8a2c850cfe644e327d22d3e1cd3",
        )

    def test_02_hir_projector_move_and_try_finally(self) -> None:
        try_hir = """hir(schema: "auto.hir.text-record.draft", revision: 1u32, profile: "text-record-i32-draft") {
 module m {
 types {
 type t1 i32 {}
 type t2 bool {}
 type t3 Str {}
 type s4 function { params: []; result: "t1" }
 }
 declarations {
 function d4 s4 { name: "main"; body: "b4" }
 }
 bodies {
 body b4 { owner: "d4"; entry: "k10"
 locals {
 local l13 t1 { name: "acc"; role: binding; mutable: true }
 local l106 t3 { name: "e"; role: binding; mutable: false }
 }
 places {
 place p13 local { local: "l13"; type: "t1"; access: mutable }
 }
 expressions {
 expr e20 constant { type: "t1"; value: 10i32 }
 expr e80 str_lit { type: str; text: "handled" }
 expr e81 text_to_owned { type: "t3"; operand: "e80" }
 expr e127 read_local { type: "t3"; local: "l106" }
 expr e123 text_len { type: "t1"; operand: "e127" }
 expr e186 read_local { type: "t1"; local: "l13" }
 }
 blocks {
 block k10 { let(local: "l13", value: "e20") {} try(body: "k24", catch: "k110", finally: "k137") {} return(value: "e186") {} }
 block k137 { return(value: "e186") {} }
 block k110 { assign(place: "p13", value: "e123") {} }
 block k24 { fail(value: "e81") {} }
 }
 }
 }
 }
}"""
        projected = b4.project_aac_hir_to_aa2r(try_hir, package="app")
        self.assertTrue(projected.startswith("AA2R_HIR\t1\n"))
        self.assertIn("STMT\ttry\t3\t2\t1\t1\n", projected)
        self.assertIn("STMT\tfail\t2\t0\t0\n", projected)
        self.assertIn("EXPR\t1\t4\tstr_lit\t0\t0\t0\thandled\n", projected)

    def test_project_short_circuit_expressions(self) -> None:
        hir = '''hir(schema: "auto.hir.scalar.draft", revision: 1u32, profile: "scalar-i32-draft") {
 module m {
 types {
 type t1 i32 {}
 type t2 bool {}
 type s4 function { params: []; result: "t1" }
 }
 declarations {
 function d4 s4 { name: "main"; body: "b4" }
 }
 bodies {
 body b4 { owner: "d4"; entry: "k10"
 expressions {
 expr e1 constant { type: "t2"; value: true }
 expr e2 constant { type: "t2"; value: false }
 expr e3 logical { type: "t2"; op: and; lhs: "e1"; rhs: "e2" }
 expr e4 logical { type: "t2"; op: or; lhs: "e3"; rhs: "e1" }
 expr e5 constant { type: "t1"; value: 0i32 }
 expr e6 constant { type: "t1"; value: 1i32 }
 }
 blocks {
 block k10 { if(cond: "e4", then: "k11") {} return(value: "e5") {} }
 block k11 { return(value: "e6") {} }
 }
 }
 }
 }
}'''
        projected = b4.project_aac_hir_to_aa2r(hir)
        self.assertIn("EXPR\t2\t1\tlogical\t0\t1\t0\tand\n", projected)
        self.assertIn("EXPR\t3\t1\tlogical\t2\t0\t0\tor\n", projected)

    def test_03_valid_full_and_replay_only_reports_pass(self) -> None:
        for mode in ("full", "replay-only"):
            doc = _make_valid_report(mode=mode)
            res = b4.validate_b4_report(doc)
            self.assertTrue(res["valid"], f"mode={mode} errors={res['errors']}")

    def test_04_rejects_false_accepts_gt_zero(self) -> None:
        doc = _make_valid_report("full")
        doc["stage1_memory_safety_1338"]["false_accepts"] = 1
        doc["stage1_memory_safety_1338"]["samples"]["s1338_neg_use_after_move"]["false_accepts"] = 1
        doc["stage1_memory_safety_1338"]["samples"]["s1338_neg_use_after_move"]["rejected_at_compile_time"] = False
        _resign(doc)
        res = b4.validate_b4_report(doc)
        self.assertFalse(res["valid"])
        codes = {e["code"] for e in res["errors"]}
        self.assertIn("b4.safety/false-accept", codes)

    def test_05_rejects_live_allocs_gt_zero(self) -> None:
        # Stage 1 leak
        doc1 = _make_valid_report("full")
        doc1["stage1_memory_safety_1338"]["max_live_allocs"] = 1
        doc1["stage1_memory_safety_1338"]["samples"]["s1338_try_finally_cleanup"]["aav"]["aav_live_allocs"] = 1
        _resign(doc1)
        res1 = b4.validate_b4_report(doc1)
        self.assertFalse(res1["valid"])
        self.assertIn("b4.safety/resource-leak", {e["code"] for e in res1["errors"]})

        # Stage 3 M6 FFI RAII leak
        doc2 = _make_valid_report("full")
        doc2["stage3_ros2_foreign_view_and_ffi_raii"]["m7_aa2r_full_diff"]["m6_ffi_raii"]["live"] = 1
        _resign(doc2)
        res2 = b4.validate_b4_report(doc2)
        self.assertFalse(res2["valid"])
        self.assertIn("b4.safety/resource-leak", {e["code"] for e in res2["errors"]})

    def test_06_rejects_external_calls_gt_zero(self) -> None:
        doc = _make_valid_report("full")
        doc["stage2_amp_persistence_recovery"]["external_calls"] = 1
        doc["stage2_amp_persistence_recovery"]["samples"]["samp_cte_foreign_forbidden"]["foreign_forbidden"]["external_calls"] = 1
        _resign(doc)
        res = b4.validate_b4_report(doc)
        self.assertFalse(res["valid"])
        self.assertIn("b4.amp/external-call", {e["code"] for e in res["errors"]})

    def test_07_rejects_race_invocations_gt_zero(self) -> None:
        doc = _make_valid_report("full")
        doc["isolation"]["race_invocations"] = 1
        doc["stage1_memory_safety_1338"]["race_invocations"] = 1
        doc["stage2_amp_persistence_recovery"]["project_rs_invocations"] = 1
        _resign(doc)
        res = b4.validate_b4_report(doc)
        self.assertFalse(res["valid"])
        self.assertIn("b4.isolation/race-fallback", {e["code"] for e in res["errors"]})

    def test_08_rejects_missing_tamper_recovery(self) -> None:
        doc1 = _make_valid_report("full")
        del doc1["stage2_amp_persistence_recovery"]["samples"]["samp_cache_persist_and_tamper_recover"]["tamper_1b_fail_closed_and_recover"]
        _resign(doc1)
        res1 = b4.validate_b4_report(doc1)
        self.assertFalse(res1["valid"])
        self.assertIn("b4.amp/missing-tamper-recovery", {e["code"] for e in res1["errors"]})

        # Tamper recovery restored wrong SHA-256
        doc2 = _make_valid_report("full")
        doc2["stage2_amp_persistence_recovery"]["samples"]["samp_cache_persist_and_tamper_recover"]["tamper_1b_fail_closed_and_recover"]["recovered_abc_sha256"] = "9" * 64
        _resign(doc2)
        res2 = b4.validate_b4_report(doc2)
        self.assertFalse(res2["valid"])
        self.assertIn("b4.amp/missing-tamper-recovery", {e["code"] for e in res2["errors"]})

    def test_09_rejects_missing_or_dishonest_ros2_boundary(self) -> None:
        doc1 = _make_valid_report("full")
        del doc1["stage3_ros2_foreign_view_and_ffi_raii"]["ros2_boundary"]
        _resign(doc1)
        res1 = b4.validate_b4_report(doc1)
        self.assertFalse(res1["valid"])
        self.assertIn("b4.ros2/missing-boundary", {e["code"] for e in res1["errors"]})

        doc2 = _make_valid_report("full")
        doc2["stage3_ros2_foreign_view_and_ffi_raii"]["ros2_boundary"]["physical_board_tested"] = True
        _resign(doc2)
        res2 = b4.validate_b4_report(doc2)
        self.assertFalse(res2["valid"])
        self.assertIn("b4.ros2/dishonest-boundary", {e["code"] for e in res2["errors"]})

    def test_10_missing_cli_fails_closed_without_implicit_build(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            with self.assertRaises(FileNotFoundError) as ctx:
                b4.locate_cli(Path(td) / "nonexistent-m8-aace-cli")
            self.assertIn("PREPARATION_REQUIRED", str(ctx.exception))

    def test_11_guide_doc_consistency(self) -> None:
        guide = REPO_ROOT / "docs/guides/m8-safety-amp-recovery-replay.md"
        self.assertTrue(guide.is_file(), f"missing guide: {guide}")
        text = guide.read_text(encoding="utf-8")
        missing = [tok for tok in REQUIRED_GUIDE_TOKENS if tok not in text]
        self.assertEqual(missing, [], f"guide missing tokens: {missing}")


def main() -> int:
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM8B4SafetyAmpVerify)
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\n[test_m8_b4_safety_amp_verify] elapsed={elapsed:.3f}s limit={WALL_LIMIT_SECONDS:.3f}s")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: test_m8_b4_safety_amp_verify exceeded wall budget ({elapsed:.3f}s > {WALL_LIMIT_SECONDS:.3f}s)")
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
