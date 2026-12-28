#!/usr/bin/env python3
"""PLAN-1524 (M8.5-CDE): Fast deterministic unittest suite (<= 10.000s, 0 Cargo/sandbox calls)
covering:
  1. `m85.windows-cd-handoff/1` valid schema & negative controls;
  2. Strict cross-platform anti-spoofing gates (`m85.station-c-windows-receipt/1` &
     `m85.station-d-vmware-receipt/1`): Spark linux/aarch64 & ARM64 KVM receipts MUST fail closed;
  3. `m85.station-e-rehearsal/1` valid schema & negative controls (sandbox cleanup,
     5 handwritten file deletion, default switch, master preservation, fail-closed negative controls);
  4. Optional live artifact validation on `$HOME/autostack/plan-artifacts/plan-1524/...`;
  5. Guide doc cross-check & tamper refusal.
"""

from __future__ import annotations

from collections import OrderedDict
import copy
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m85_cd_windows_handoff as cd_kit  # noqa: E402
import m85_e_cutover_rehearsal as st_e  # noqa: E402

SAMPLE_COMMIT = "4c57dffa3673c3cc6d1f7c06486ea8c99c7fd8a9"
SAMPLE_SHA64 = "a" * 64


def make_valid_handoff() -> dict:
    repos = OrderedDict()
    commits = {
        "auto-lang": SAMPLE_COMMIT,
        "auto-parser": "d167ed8917f17a4be2f564573f60f3f341b82021",
        "auto-ui": "05c8068f511bc04f9109745adcf9a6f2451b6116",
        "auto-man": "599270eb59ebb91496cabc829ef39daa451a41d1",
        "auto-os": "5c9024a85b4b68dd72dfc2300c05fdf8eba029d1",
        "auto-notes": "4e3d47e302b674379be4f42e65fd67621f7ecc0d",
        "auto-explorer": "bf057080380a7b606ed0f5a8d4cd036f5b289c63",
        "auto-launcher": "0d445a27d76a470e8c98588b3db1ad29e5eb4d9c",
        "auto-term": "65a115a994ef5a5a55e8d1c25320a3b2ad55e6d8",
        "auto-os-config": "b319f167fe962a2cb63fc6c7991ec1e4a4743fd9",
    }
    for name in cd_kit.REQUIRED_10_REPOS:
        repos[name] = {
            "name": name,
            "frozen_commit": commits[name],
            "frozen_ref": "main",
            "frozen_cargo_lock_sha256": cd_kit.PARSER_LOCKS.get(commits[name], SAMPLE_SHA64),
        }
    upstream = {}
    for k in (
        "plan_1515_three_path_recovery",
        "plan_1516_m8_freeze",
        "plan_1510_offline_sdk",
        "plan_1517_station_a1",
        "plan_1518_station_a2",
        "plan_1519_station_a3_freeze",
        "plan_1519_arm64_app_bundle",
        "plan_1523_station_b_kvm",
    ):
        upstream[k] = {"sha256": SAMPLE_SHA64, "validated": True}

    c_items = cd_kit.build_station_c_checklist(SAMPLE_COMMIT, commits["auto-parser"])
    d_items = cd_kit.build_station_d_checklist(
        SAMPLE_COMMIT,
        commits["auto-os"],
        "dba24061a43167282bab081dcd9df4dbc1520aab",
    )
    return {
        "schema": cd_kit.WINDOWS_CD_HANDOFF_SCHEMA,
        "plan_id": cd_kit.PLAN_ID,
        "spec_delta": cd_kit.SPEC_DELTA,
        "default_product_impl": "RACE",
        "station_c_status": cd_kit.STATION_C_PENDING_STATUS,
        "station_d_status": cd_kit.STATION_D_PENDING_STATUS,
        "spark_self_sign_forbidden": True,
        "master_cutover_gate": cd_kit.MASTER_CUTOVER_GATE,
        "cross_repo_freeze": repos,
        "supplementary_repos": {
            "auto-os-distro": {
                "name": "auto-os-distro",
                "frozen_commit": "dba24061a43167282bab081dcd9df4dbc1520aab",
                "frozen_ref": "main",
            }
        },
        "spark_upstream_receipts": upstream,
        "handwritten_syntax_on_disk": {"files_count": 5, "all_unchanged": True},
        "station_c_checklist": {
            "station": "M8.5-C",
            "total_items": len(c_items),
            "items": c_items,
        },
        "station_d_checklist": {
            "station": "M8.5-D",
            "total_items": len(d_items),
            "items": d_items,
        },
        "hygiene": {"symlinks_found": 0, "symlinks": []},
    }


def make_valid_station_c_receipt(commit: str = SAMPLE_COMMIT) -> dict:
    return {
        "schema": cd_kit.STATION_C_RECEIPT_SCHEMA,
        "station": "M8.5-C",
        "target_triple": "x86_64-pc-windows-msvc",
        "session_restore_os_error_32_verified": True,
        "linux_amd64_handoff_manifest_sha256": "a" * 64,
        "host_os": "windows",
        "host_arch": "x86_64",
        "auto_lang_commit": commit,
        "default_product_impl": "RACE",
        "unresolved_diff": 0,
        "silent_fallbacks": 0,
        "checklist_results": {
            cid: {"status": "PASSED", "evidence": f"Verified {cid} on real Windows 11 x64 MSVC host",
                  **({"manifest_sha256": "a" * 64} if cid == "C-11" else {})}
            for cid in cd_kit.STATION_C_CHECKLIST_IDS
        },
        "passed": True,
    }


def make_valid_station_d_receipt(commit: str = SAMPLE_COMMIT) -> dict:
    return {
        "schema": cd_kit.STATION_D_RECEIPT_SCHEMA,
        "guest_os": "linux",
        "guest_arch": "x86_64",
        "hypervisor": "vmware",
        "auto_lang_commit": commit,
        "default_product_impl": "RACE",
        "unresolved_diff": 0,
        "silent_fallbacks": 0,
        "checklist_results": {
            did: {"status": "PASSED", "evidence": f"Verified {did} on VMware Workstation Aunix x64"}
            for did in cd_kit.STATION_D_CHECKLIST_IDS
        },
        "passed": True,
    }


def make_valid_station_e_receipt() -> dict:
    apps = OrderedDict()
    for app_id, expected_val in st_e.EXPECTED_APP_VALUES.items():
        apps[app_id] = {
            "expected": expected_val,
            "run_origin": "default_omitted",
            "run_ace_impl": "auto",
            "aav_result": f"i32:{expected_val}",
            "aav_steps": 100,
            "aav_live_allocs": 0,
            "build_origin": "default_omitted",
            "build_ace_impl": "auto",
            "elf_static_aarch64": True,
            "elf_bytes": 5500,
            "elf_sha256": SAMPLE_SHA64,
            "verify_run_exit_code": expected_val,
            "race_invocations": 0,
            "project_rs_invocations": 0,
            "passed": True,
        }
    return {
        "schema": st_e.STATION_E_REHEARSAL_SCHEMA,
        "plan_id": st_e.PLAN_ID,
        "spec_delta": st_e.SPEC_DELTA,
        "rehearsal_only": True,
        "master_cutover_gate": cd_kit.MASTER_CUTOVER_GATE,
        "default_product_impl_on_master": "RACE",
        "sandbox_cleaned_up": True,
        "leftover_worktrees": 0,
        "master_still_race_default": True,
        "master_handwritten_intact": True,
        "symlinks_found": 0,
        "phase1_pre_rehearsal_safety": {
            "passed": True,
            "master_default_is_race": True,
            "master_handwritten_5_of_5_unchanged": True,
            "plan_1515_recovery_valid": True,
            "plan_1519_station_a_valid": True,
            "plan_1523_station_b_valid": True,
        },
        "phase2_sandbox_creation": {"passed": True},
        "phase3_sandbox_cutover_and_rollback": {
            "passed": True,
            "sandbox_patch": {"ace_impl_default_after_patch": "AceImplChoice::Auto"},
            "unit_tests": {
                "ace_impl_passed": 6,
                "ace_impl_failed": 0,
                "aace_cli_passed": 5,
                "aace_cli_failed": 0,
            },
            "default_omitted_aace_5_commands": {
                cmd: {
                    "ok": True,
                    "ace_impl": "auto",
                    "origin": "default_omitted",
                    "race_invocations": 0,
                    "project_rs_invocations": 0,
                }
                for cmd in ("check", "run", "build", "emit_rust", "gen_frontend")
            },
            "explicit_rollback_to_race": {
                "ok": True,
                "ace_impl": "rust",
                "origin": "cli_flag",
                "sdk_probed": False,
                "race_invocations": 1,
                "aace_invocations": 0,
            },
        },
        "phase4_sandbox_physical_retirement": {
            "passed": True,
            "deleted_handwritten_files": list(st_e.HANDWRITTEN_SYNTAX_PATHS),
            "sandbox_handwritten_deleted_count": 5,
            "sandbox_handwritten_remaining": 0,
            "aace_module_dependencies_check_passed": True,
            "six_apps_default_aace": apps,
            "negative_controls": {
                "missing_sdk_root": {
                    "ok": False,
                    "origin": "default_omitted",
                    "error_code": "aace.sdk/missing-manifest",
                    "race_invocations": 0,
                    "silent_fallback": False,
                    "passed": True,
                },
                "tampered_sdk_1byte_aav": {
                    "ok": False,
                    "origin": "default_omitted",
                    "error_code": "aace.sdk/digest-mismatch",
                    "race_invocations": 0,
                    "silent_fallback": False,
                    "passed": True,
                },
            },
        },
        "phase5_teardown_and_master_integrity": {
            "passed": True,
            "sandbox_cleaned_up": True,
            "leftover_worktrees": 0,
            "master_still_race_default": True,
            "master_handwritten_intact": True,
            "protected_paths_git_diff_empty": True,
            "symlinks_found": 0,
        },
        "passed": True,
    }


def _codes(viols: list[dict[str, str]]) -> set[str]:
    return {v["code"] for v in viols}


class TestWindowsCDHandoffAndAntiSpoofing(unittest.TestCase):
    def test_valid_handoff_manifest_passes(self) -> None:
        m = make_valid_handoff()
        self.assertEqual(cd_kit.validate_handoff_manifest(m), [])

    def test_handoff_negative_controls(self) -> None:
        # 1. Bad schema
        bad_schema = make_valid_handoff()
        bad_schema["schema"] = "m85.windows-cd-handoff/999"
        self.assertIn(cd_kit.ERR_BAD_SCHEMA, _codes(cd_kit.validate_handoff_manifest(bad_schema)))

        # 2. Spark trying to mark Station C as PASSED in handoff
        self_sign = make_valid_handoff()
        self_sign["station_c_status"] = "PASSED"
        self.assertIn(cd_kit.ERR_SELF_SIGN_FORBIDDEN, _codes(cd_kit.validate_handoff_manifest(self_sign)))

        # 3. Default impl mutated away from RACE
        mutated = make_valid_handoff()
        mutated["default_product_impl"] = "AACE"
        self.assertIn(cd_kit.ERR_DEFAULT_IMPL_MUTATED, _codes(cd_kit.validate_handoff_manifest(mutated)))

        # 4. Missing Station C checklist item
        short_c = make_valid_handoff()
        short_c["station_c_checklist"]["items"].pop()
        self.assertIn(cd_kit.ERR_INCOMPLETE_CHECKLIST, _codes(cd_kit.validate_handoff_manifest(short_c)))

        # 5. Symlink present
        sym = make_valid_handoff()
        sym["hygiene"]["symlinks_found"] = 1
        self.assertIn(cd_kit.ERR_SYMLINK_FOUND, _codes(cd_kit.validate_handoff_manifest(sym)))

    def test_parser_handoff_pins_each_commit_to_its_own_lock(self) -> None:
        handoff = make_valid_handoff()
        parser = handoff["cross_repo_freeze"]["auto-parser"]
        for pin, lock in cd_kit.PARSER_LOCKS.items():
            parser.update(frozen_commit=pin, frozen_cargo_lock_sha256=lock)
            self.assertEqual(cd_kit.validate_handoff_manifest(handoff), [])
            parser["frozen_cargo_lock_sha256"] = SAMPLE_SHA64
            self.assertIn(cd_kit.ERR_COMMIT_MISMATCH, _codes(cd_kit.validate_handoff_manifest(handoff)))
            parser.update(frozen_commit=pin[:10] + "0" * 30, frozen_cargo_lock_sha256=lock)
            self.assertIn(cd_kit.ERR_COMMIT_MISMATCH, _codes(cd_kit.validate_handoff_manifest(handoff)))

    def test_station_c_accepts_windows_x64_and_rejects_spark_aarch64(self) -> None:
        valid_c = make_valid_station_c_receipt(SAMPLE_COMMIT)
        self.assertEqual(cd_kit.validate_station_c_receipt(valid_c, SAMPLE_COMMIT), [])
        for value in (None, False, 1, "true"):
            missing = dict(valid_c, session_restore_os_error_32_verified=value)
            self.assertIn(cd_kit.ERR_INCOMPLETE_CHECKLIST,
                          _codes(cd_kit.validate_station_c_receipt(missing, SAMPLE_COMMIT)))
        stale = make_valid_station_c_receipt()
        stale["checklist_results"]["C-11"]["manifest_sha256"] = "b" * 64
        self.assertIn(cd_kit.ERR_BUNDLE_MISMATCH,
                      _codes(cd_kit.validate_station_c_receipt(stale, SAMPLE_COMMIT)))

        # Spark Linux aarch64 spoofing Station C MUST be rejected!
        spark_spoof = copy.deepcopy(valid_c)
        spark_spoof["host_os"] = "linux"
        spark_spoof["host_arch"] = "aarch64"
        self.assertIn(
            cd_kit.ERR_WRONG_HOST_PLATFORM,
            _codes(cd_kit.validate_station_c_receipt(spark_spoof, SAMPLE_COMMIT)),
        )

        # Windows ARM64 also rejected (must be x86_64)
        win_arm64 = copy.deepcopy(valid_c)
        win_arm64["host_arch"] = "aarch64"
        self.assertIn(
            cd_kit.ERR_WRONG_HOST_PLATFORM,
            _codes(cd_kit.validate_station_c_receipt(win_arm64, SAMPLE_COMMIT)),
        )

        # Incomplete checklist (missing C-09 session_restore.rs:476)
        missing_c09 = copy.deepcopy(valid_c)
        del missing_c09["checklist_results"]["C-09"]
        self.assertIn(
            cd_kit.ERR_INCOMPLETE_CHECKLIST,
            _codes(cd_kit.validate_station_c_receipt(missing_c09, SAMPLE_COMMIT)),
        )

        # Commit mismatch
        bad_commit = copy.deepcopy(valid_c)
        bad_commit["auto_lang_commit"] = "0" * 40
        self.assertIn(
            cd_kit.ERR_COMMIT_MISMATCH,
            _codes(cd_kit.validate_station_c_receipt(bad_commit, SAMPLE_COMMIT)),
        )

        # Unresolved diff > 0
        diff_c = copy.deepcopy(valid_c)
        diff_c["unresolved_diff"] = 1
        self.assertIn(
            cd_kit.ERR_UNRESOLVED_DIFF,
            _codes(cd_kit.validate_station_c_receipt(diff_c, SAMPLE_COMMIT)),
        )

    def test_station_d_accepts_vmware_x64_and_rejects_arm64_kvm(self) -> None:
        valid_d = make_valid_station_d_receipt(SAMPLE_COMMIT)
        self.assertEqual(cd_kit.validate_station_d_receipt(valid_d, SAMPLE_COMMIT), [])

        # Spark ARM64 KVM spoofing Station D MUST be rejected!
        kvm_arm64 = copy.deepcopy(valid_d)
        kvm_arm64["guest_arch"] = "aarch64"
        kvm_arm64["hypervisor"] = "kvm"
        self.assertIn(
            cd_kit.ERR_WRONG_GUEST_PLATFORM,
            _codes(cd_kit.validate_station_d_receipt(kvm_arm64, SAMPLE_COMMIT)),
        )

        # Non-VMware x86_64 guest also rejected
        qemu_x64 = copy.deepcopy(valid_d)
        qemu_x64["hypervisor"] = "qemu-kvm"
        self.assertIn(
            cd_kit.ERR_WRONG_GUEST_PLATFORM,
            _codes(cd_kit.validate_station_d_receipt(qemu_x64, SAMPLE_COMMIT)),
        )

        # Incomplete checklist (D-04 Wayland not PASSED)
        pending_d04 = copy.deepcopy(valid_d)
        pending_d04["checklist_results"]["D-04"]["status"] = "PENDING"
        self.assertIn(
            cd_kit.ERR_INCOMPLETE_CHECKLIST,
            _codes(cd_kit.validate_station_d_receipt(pending_d04, SAMPLE_COMMIT)),
        )

        # Commit mismatch & silent fallback
        bad_d = copy.deepcopy(valid_d)
        bad_d["auto_lang_commit"] = "1" * 40
        bad_d["silent_fallbacks"] = 1
        codes = _codes(cd_kit.validate_station_d_receipt(bad_d, SAMPLE_COMMIT))
        self.assertIn(cd_kit.ERR_COMMIT_MISMATCH, codes)
        self.assertIn(cd_kit.ERR_UNRESOLVED_DIFF, codes)


class TestStationERehearsalGate(unittest.TestCase):
    def test_valid_station_e_receipt_passes(self) -> None:
        r = make_valid_station_e_receipt()
        self.assertEqual(st_e.validate_rehearsal_receipt(r), [])

    def test_station_e_negative_controls(self) -> None:
        # 1. Sandbox not cleaned up
        unclean = make_valid_station_e_receipt()
        unclean["sandbox_cleaned_up"] = False
        unclean["phase5_teardown_and_master_integrity"]["sandbox_cleaned_up"] = False
        self.assertIn(st_e.ERR_SANDBOX_NOT_CLEANED, _codes(st_e.validate_rehearsal_receipt(unclean)))

        # 2. Leftover worktree
        wt = make_valid_station_e_receipt()
        wt["leftover_worktrees"] = 1
        self.assertIn(st_e.ERR_LEFTOVER_WORKTREE, _codes(st_e.validate_rehearsal_receipt(wt)))

        # 3. Handwritten files not deleted during Phase 4
        not_del = make_valid_station_e_receipt()
        not_del["phase4_sandbox_physical_retirement"]["sandbox_handwritten_remaining"] = 1
        not_del["phase4_sandbox_physical_retirement"]["sandbox_handwritten_deleted_count"] = 4
        self.assertIn(st_e.ERR_HANDWRITTEN_NOT_DELETED, _codes(st_e.validate_rehearsal_receipt(not_del)))

        # 4. Default not switched in sandbox
        no_sw = make_valid_station_e_receipt()
        no_sw["phase3_sandbox_cutover_and_rollback"]["sandbox_patch"]["ace_impl_default_after_patch"] = "AceImplChoice::Rust"
        self.assertIn(st_e.ERR_DEFAULT_NOT_SWITCHED, _codes(st_e.validate_rehearsal_receipt(no_sw)))

        # 5. Master mutated / not preserved as RACE
        mut = make_valid_station_e_receipt()
        mut["master_still_race_default"] = False
        self.assertIn(st_e.ERR_MASTER_MUTATED, _codes(st_e.validate_rehearsal_receipt(mut)))

        # 6. Silent fallback on tampered SDK
        fb = make_valid_station_e_receipt()
        fb["phase4_sandbox_physical_retirement"]["negative_controls"]["tampered_sdk_1byte_aav"]["race_invocations"] = 1
        fb["phase4_sandbox_physical_retirement"]["negative_controls"]["tampered_sdk_1byte_aav"]["silent_fallback"] = True
        self.assertIn(st_e.ERR_SILENT_FALLBACK, _codes(st_e.validate_rehearsal_receipt(fb)))

        # 7. App leak / bad exit code
        app_bad = make_valid_station_e_receipt()
        app_bad["phase4_sandbox_physical_retirement"]["six_apps_default_aace"]["notes"]["aav_live_allocs"] = 1
        self.assertIn(st_e.ERR_APP_VERIFY_FAILED, _codes(st_e.validate_rehearsal_receipt(app_bad)))


class TestWorkspaceAndLiveArtifacts(unittest.TestCase):
    def test_real_workspace_master_invariants_preserved(self) -> None:
        self.assertTrue(
            st_e._check_ace_impl_default_is_rust(REPO_ROOT),
            "REAL WORKSPACE MUST KEEP AceImplChoice::Rust AS DEFAULT!",
        )
        hw = cd_kit.check_handwritten_syntax_on_disk(REPO_ROOT)
        self.assertEqual(hw["files_count"], 5)
        self.assertTrue(hw["all_unchanged"], f"handwritten syntax files altered: {hw}")

    def test_optional_live_artifacts_if_present(self) -> None:
        p_root = Path(os.environ.get("AUTO_PLAN_ARTIFACTS", str(Path.home() / "autostack/plan-artifacts/plan-1524")))
        handoff_file = p_root / "m85-cd/windows-cd-handoff-manifest.json"
        if handoff_file.is_file():
            data = json.loads(handoff_file.read_text(encoding="utf-8"))
            self.assertEqual(cd_kit.validate_handoff_manifest(data), [])
            self.assertEqual(cd_kit.count_symlinks(handoff_file.parent), [])

        rehearsal_file = p_root / "m85-e/station-e-rehearsal-receipt.json"
        if rehearsal_file.is_file():
            data = json.loads(rehearsal_file.read_text(encoding="utf-8"))
            self.assertEqual(st_e.validate_rehearsal_receipt(data), [])
            self.assertEqual(st_e.count_symlinks(rehearsal_file.parent), [])

    def test_guide_doc_verification_and_tamper_refusal(self) -> None:
        doc_path = REPO_ROOT / "docs/guides/m85-windows-cd-handoff-and-e-rehearsal.md"
        if doc_path.is_file():
            self.assertEqual(st_e.verify_guide_doc(doc_path), [])
            original = doc_path.read_text(encoding="utf-8")
            with tempfile.TemporaryDirectory() as td:
                tampered = Path(td) / "tampered.md"
                tampered.write_text(
                    original.replace("M85_CD_WRONG_HOST_PLATFORM", "REDACTED_TOKEN"),
                    encoding="utf-8",
                )
                viols = st_e.verify_guide_doc(tampered)
                self.assertIn(st_e.ERR_DOC_MISSING_TOKEN, _codes(viols))


if __name__ == "__main__":
    unittest.main(verbosity=2)
