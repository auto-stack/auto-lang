#!/usr/bin/env python3
"""Fast unit & negative-control suite (<= 10.000s, ZERO implicit builds) for PLAN-1513 (M8 B3):
  - `m8.b3-install-upgrade/1` positive report validation;
  - Negative controls:
      * user-data SHA-256 drift on upgrade (`v1 -> v2`);
      * user-data SHA-256 drift on rollback (`v2 -> v1`);
      * corrupt upgrade activating `current.json` or missing required corrupt control;
      * symlink inside install root (report check + live filesystem pre-activation gate);
      * missing or prematurely removed `CS-34..37` / `CS-43` entries;
      * `default_race_preserved = false` / `aace_invocations != 0` / `sdk_probed = true`;
      * overlapping `v1` / `v2` cache namespaces;
  - Live atomic state-machine fixture test (`cold_install v1` -> `upgrade v2` -> 3 corrupt
    fail-closed rejections without touching `current.json` or `user-data/` -> `rollback v1`);
  - Live `docs/guides/m8-install-upgrade-and-hooks.md` consistency check.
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
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_b3_install_upgrade_verify as b3  # noqa: E402
import m8_sdk_package as sdk_pkg  # noqa: E402
from test_m8_sdk_package import _make_coff, _make_pe  # noqa: E402

WALL_LIMIT_SECONDS = 10.000

REQUIRED_GUIDE_TOKENS = (
    "m8.b3-install-upgrade/1",
    "m8.b3-installed-release/1",
    "m8.b3-current-pointer/1",
    "current.json",
    "os.replace",
    "symlinks == 0",
    "user-data/",
    "releases/v1",
    "releases/v2",
    "notes-core",
    "settings-core",
    "tampered_binary",
    "wrong_target_x86_64",
    "missing_runtime_archive",
    "aace.sdk/digest-mismatch",
    "aace.sdk/wrong-target",
    "aace.sdk/missing-file",
    "CS-34",
    "CS-35",
    "CS-36",
    "CS-37",
    "CS-43",
    "UiCompatInstaller",
    "load_backend_cdylib",
    "AceImplChoice",
    "auto-os",
    "auto-man",
    "auto-ui",
    "RACE",
    "default_race_preserved",
    "m8_b3_install_upgrade_verify.py",
    "test_m8_b3_install_upgrade_verify.py",
    "aace-module-dependencies.py",
    "--check-m8-isolation",
    "M8.5-B",
    "M8.5-D",
    "M8.5-E",
)


def _make_elf64(machine: int, with_interp: bool = False, with_dynamic: bool = False) -> bytes:
    ph_types = [1]  # PT_LOAD
    if with_interp:
        ph_types.append(3)  # PT_INTERP
    if with_dynamic:
        ph_types.append(2)  # PT_DYNAMIC
    ph_size = 56
    buf = bytearray(64 + len(ph_types) * ph_size)
    buf[0:4] = b"\x7fELF"
    buf[4] = 2
    buf[5] = 1
    buf[6] = 1
    struct.pack_into("<HH", buf, 16, 2, machine)
    struct.pack_into("<Q", buf, 32, 64)
    struct.pack_into("<HHH", buf, 52, 64, ph_size, len(ph_types))
    for i, pt in enumerate(ph_types):
        struct.pack_into("<I", buf, 64 + i * ph_size, pt)
    return bytes(buf)


def _make_ar(member_name: str, body: bytes) -> bytes:
    hdr = f"{member_name:<16}{0:<12}{0:<6}{0:<6}{100644:<8}{len(body):<10}`\n".encode("ascii")
    pad = b"\n" if len(body) % 2 == 1 else b""
    return b"!<arch>\n" + hdr + body + pad


def _write_sdk_entry(
    root: Path,
    rel: str,
    data: bytes,
    executable: bool = False,
    elf_machine: str | None = None,
    static_elf: bool | None = None,
) -> dict:
    full = root / rel
    full.parent.mkdir(parents=True, exist_ok=True)
    full.write_bytes(data)
    entry = {
        "rel_path": rel,
        "sha256": sdk_pkg.sha256_bytes(data),
        "size_bytes": len(data),
        "executable": executable,
    }
    if elf_machine is not None:
        entry["elf_machine"] = elf_machine
    if static_elf is not None:
        entry["static_elf"] = static_elf
    return entry


def _create_fixture_release(release_dir: Path, release_id: str, sdk_version: str) -> dict:
    sdk_root = release_dir / "sdk"
    arm_static = _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, False, False)
    arm_dyn = _make_elf64(sdk_pkg.ELF_MACHINE_AARCH64, True, True)
    arm_ar_1 = _make_ar("coll.o", arm_static)
    arm_ar_2 = _make_ar("text.o", arm_static)

    if b3.WINDOWS:
        tools = {key: _write_sdk_entry(sdk_root, f"bin/{name}.exe", _make_pe(), True)
                 for key, name in zip(sdk_pkg.ALL_TOOL_KEYS,
                                     ("aac1053-compile", "ace-aac-bridge", "aav", "aa2r", "auto-parser-auto"))}
    else:
        tools = {
            "aac": _write_sdk_entry(sdk_root, "bin/aac1053-compile.exe", arm_static, True, "EM_AARCH64", True),
            "ace_aac_bridge": _write_sdk_entry(sdk_root, "bin/ace-aac-bridge.exe", arm_dyn, True, "EM_AARCH64", False),
            "aav": _write_sdk_entry(sdk_root, "bin/aav", arm_static, True, "EM_AARCH64", True),
            "aa2r": _write_sdk_entry(sdk_root, "bin/aa2r", arm_static, True, "EM_AARCH64", True),
            "auto_parser_auto": _write_sdk_entry(sdk_root, "bin/auto-parser-auto.elf", arm_static, True, "EM_AARCH64", True),
        }
    frontend_files = [
        _write_sdk_entry(sdk_root, "frontend/aac/" + name, b"pub fn page_elems() int { return 256 }\n")
        for name in sdk_pkg.GENERATED_FRONTEND_FILES
    ]
    stdlib_files = [
        _write_sdk_entry(sdk_root, "stdlib/std/math.at", b"pub fn id(x int) int { return x }\n")
    ]
    runtime_archives = [
        _write_sdk_entry(sdk_root, f"lib/runtime-dev/{name}", _make_ar("rt.obj", _make_coff()))
        for name in b3.RUNTIMES
    ] if b3.WINDOWS else [
        _write_sdk_entry(sdk_root, "lib/runtime-dev/libace_collections_runtime.a", arm_ar_1, False, "EM_AARCH64"),
        _write_sdk_entry(sdk_root, "lib/runtime-dev/libac_text_runtime.a", arm_ar_2, False, "EM_AARCH64"),
    ]
    grammar_files = [
        _write_sdk_entry(sdk_root, "grammars/auto-source.at", b'grammar(name: "auto-source") {}\n')
    ]
    sdk_manifest = {
        "schema": sdk_pkg.SDK_MANIFEST_SCHEMA,
        "sdk_version": sdk_version,
        "sdk_digest": "",
        "target_triple": b3.TARGET_TRIPLE,
        "frontend_mode": sdk_pkg.FRONTEND_MODE,
        "frontend_profile": "aac",
        "frontend_digest": sdk_pkg.aggregate_entries_sha256(frontend_files),
        "stdlib_digest": sdk_pkg.aggregate_entries_sha256(stdlib_files),
        "handwritten_syntax_files": 0,
        "race_crates_count": 0,
        "default_product_impl": sdk_pkg.DEFAULT_PRODUCT_IMPL,
        "tools": tools,
        "frontend_files": frontend_files,
        "stdlib_files": stdlib_files,
        "runtime_archives": runtime_archives,
        "grammar_files": grammar_files,
        "cache_isolation": {
            "ace_impl": "auto",
            "shared_with_race": False,
            "aace_cache_namespace_prefix": f"cache/aace/{b3.TARGET_TRIPLE}",
            "race_cache_namespace": f"cache/race/{b3.TARGET_TRIPLE}",
        },
    }
    sdk_manifest["sdk_digest"] = sdk_pkg.compute_sdk_digest(sdk_manifest)
    b3.write_json(sdk_root / sdk_pkg.SDK_MANIFEST_FILENAME, sdk_manifest)

    cache_key = {
        "ace_impl": "auto",
        "frontend_identity": f"generated-auto-av@{sdk_manifest['frontend_digest'][:12]}",
        "target_triple": b3.TARGET_TRIPLE,
        "shared_with_race": False,
        "cache_namespace": f"cache/aace/{b3.TARGET_TRIPLE}/{release_id}-{sdk_manifest['sdk_digest'][:12]}",
        "race_cache_namespace": f"cache/race/{b3.TARGET_TRIPLE}/race-default",
        "cache_key": f"aace:{b3.TARGET_TRIPLE}:{release_id}:{sdk_manifest['sdk_digest'][:16]}",
        "race_cache_key": f"race:{b3.TARGET_TRIPLE}:race-default",
    }
    b3.write_json(sdk_root / "cache-key.json", cache_key)
    b3.write_json(release_dir / "cache-key.json", cache_key)

    notes_bytes = (_make_pe() if b3.WINDOWS else arm_static) + release_id.encode("ascii")
    notes_path = release_dir / b3.NOTES_PATH
    notes_path.parent.mkdir(parents=True, exist_ok=True)
    notes_path.write_bytes(notes_bytes)

    abc_bytes = b"ABC0" + release_id.encode("ascii")
    abc_path = release_dir / "apps/settings-core/payload/s.abc"
    abc_path.parent.mkdir(parents=True, exist_ok=True)
    abc_path.write_bytes(abc_bytes)

    rel_manifest = {
        "schema": b3.RELEASE_MANIFEST_SCHEMA,
        "release_id": release_id,
        "sdk_version": sdk_version,
        "sdk_digest": sdk_manifest["sdk_digest"],
        "target_triple": b3.TARGET_TRIPLE,
        "default_product_impl": b3.DEFAULT_PRODUCT_IMPL,
        "cache_namespace": cache_key["cache_namespace"],
        "apps": {
            "notes-core": {
                "kind": b3.NOTES_KIND,
                "rel_path": b3.NOTES_PATH,
                "sha256": sdk_pkg.sha256_bytes(notes_bytes),
                "size_bytes": len(notes_bytes),
            },
            "settings-core": {
                "kind": "checked-abc-aav",
                "rel_path": "apps/settings-core/payload/s.abc",
                "sha256": sdk_pkg.sha256_bytes(abc_bytes),
                "size_bytes": len(abc_bytes),
            },
        },
    }
    b3.write_json(release_dir / "release-manifest.json", rel_manifest)
    return rel_manifest


def _make_valid_report() -> dict:
    ud_sha = "a" * 64
    v1_sdk = "1" * 64
    v2_sdk = "2" * 64
    hooks = {}
    for hid in b3.REQUIRED_PRODUCT_HOOK_IDS:
        hooks[hid] = {
            "hook_id": hid,
            "service_id": "SVC-13",
            "symbol": f"sym::{hid}",
            "status_in_m8": "retained_race_product_hook",
            "removed_in_m8": False,
            "verified_live_call_sites": {},
            "m8_retention_rationale": "Retained while product default stays RACE.",
            "m85_e_cutover_disposition": "Reconcile and cut over in M8.5-E.",
        }
    scenarios = {}
    for sc, code in (
        ("tampered_binary", "aace.sdk/digest-mismatch"),
        ("wrong_target_x86_64", "aace.sdk/wrong-target"),
        ("missing_runtime_archive", "aace.sdk/missing-file"),
    ):
        scenarios[sc] = {
            "expected_error_code": code,
            "installer_rejected_before_activation": True,
            "installer_rejection_codes": [code],
            "cli_returncode": 2,
            "cli_error_code": code,
            "cli_race_invocations": 0,
            "cli_aace_invocations": 0,
            "current_pointer_unchanged": True,
            "active_release_remained": "v2",
            "user_data_sha256_unchanged": True,
            "v2_replay_passed": True,
        }
    return {
        "schema": b3.REPORT_SCHEMA,
        "generated_at_utc": "2026-12-27T12:00:00Z",
        "elapsed_seconds": 1.234,
        "target_triple": b3.TARGET_TRIPLE,
        "host": {"os": "linux", "arch": "aarch64", "python_version": "3.12"},
        "policy": {
            "default_product_impl": "RACE",
            "default_race_preserved": True,
            "aace_activation": "explicit-opt-in",
            "symlinks_allowed": False,
            "sibling_repos_modified": 0,
        },
        "install_root": {
            "path": "/tmp/outside-install-root",
            "outside_repo": True,
            "symlinks_count": 0,
            "pointer_mechanism": "atomic_os_replace_current_json",
            "race_cache_sentinel_untouched": True,
        },
        "stage1_cold_install_v1": {
            "build": {"sdk_digest": v1_sdk},
            "isolation_audit": {"passed": True, "files_scanned": 50, "symlinks_found": 0, "violations_count": 0},
            "app_execution": {
                "notes_core": {"exit_code": 41, "race_invocations": 0},
                "settings_core": {"aav_result": "i32:101", "race_invocations": 0},
            },
            "user_data_snapshot": {"files_count": 2, "aggregate_sha256": ud_sha, "files": {}},
        },
        "stage2_upgrade_v1_to_v2": {
            "build": {"sdk_digest": v2_sdk},
            "isolation_audit": {"passed": True, "files_scanned": 50, "symlinks_found": 0, "violations_count": 0},
            "app_execution": {
                "notes_core": {"exit_code": 52, "race_invocations": 0},
                "settings_core": {"aav_result": "i32:202", "race_invocations": 0},
            },
            "user_data_snapshot": {"files_count": 2, "aggregate_sha256": ud_sha, "files": {}},
            "user_data_preserved": True,
            "cache_namespaces_disjoint": True,
            "v1_cache_namespace": f"cache/aace/{b3.TARGET_TRIPLE}/v1-{v1_sdk[:12]}",
            "v2_cache_namespace": f"cache/aace/{b3.TARGET_TRIPLE}/v2-{v2_sdk[:12]}",
        },
        "stage3_corrupt_upgrade_controls": {
            "all_rejected_before_activation": True,
            "scenarios": scenarios,
        },
        "stage4_rollback_and_default_race": {
            "active_release_after_rollback": "v1",
            "user_data_snapshot": {"files_count": 2, "aggregate_sha256": ud_sha, "files": {}},
            "user_data_preserved": True,
            "default_race_preserved": True,
            "default_race_receipt": {
                "returncode": 0,
                "ok": True,
                "ace_impl": "rust",
                "origin": "default_omitted",
                "race_invocations": 1,
                "aace_invocations": 0,
                "sdk_probed": False,
            },
        },
        "stage5_product_hooks_and_auto_os": {
            "readonly_enforced": True,
            "sibling_repos_modified": 0,
            "hooks": hooks,
        },
        "all_passed": True,
    }


class TestM8B3InstallUpgradeVerify(unittest.TestCase):
    def test_01_valid_report_passes(self) -> None:
        rep = _make_valid_report()
        viols = b3.validate_b3_report(rep)
        self.assertEqual(viols, [])

    def test_02_rejects_user_data_sha_drift_on_upgrade_and_rollback(self) -> None:
        rep_up = _make_valid_report()
        rep_up["stage2_upgrade_v1_to_v2"]["user_data_snapshot"]["aggregate_sha256"] = "b" * 64
        codes_up = {v["code"] for v in b3.validate_b3_report(rep_up)}
        self.assertIn("M8_B3_USER_DATA_DRIFT_UPGRADE", codes_up)

        rep_rb = _make_valid_report()
        rep_rb["stage4_rollback_and_default_race"]["user_data_snapshot"]["aggregate_sha256"] = "c" * 64
        codes_rb = {v["code"] for v in b3.validate_b3_report(rep_rb)}
        self.assertIn("M8_B3_USER_DATA_DRIFT_ROLLBACK", codes_rb)

    def test_03_rejects_corrupt_upgrade_activating_current_json(self) -> None:
        rep = _make_valid_report()
        rep["stage3_corrupt_upgrade_controls"]["scenarios"]["tampered_binary"]["current_pointer_unchanged"] = False
        rep["stage3_corrupt_upgrade_controls"]["scenarios"]["tampered_binary"]["active_release_remained"] = "v3-tampered_binary"
        codes = {v["code"] for v in b3.validate_b3_report(rep)}
        self.assertIn("M8_B3_CORRUPT_ACTIVATED", codes)

        rep_miss = _make_valid_report()
        del rep_miss["stage3_corrupt_upgrade_controls"]["scenarios"]["missing_runtime_archive"]
        codes_miss = {v["code"] for v in b3.validate_b3_report(rep_miss)}
        self.assertIn("M8_B3_MISSING_CORRUPT_CONTROL", codes_miss)

    def test_04_rejects_symlink_inside_install_root(self) -> None:
        rep = _make_valid_report()
        rep["install_root"]["symlinks_count"] = 1
        codes = {v["code"] for v in b3.validate_b3_report(rep)}
        self.assertIn("M8_B3_SYMLINK_FORBIDDEN", codes)

    def test_05_rejects_missing_or_removed_product_hooks(self) -> None:
        rep = _make_valid_report()
        del rep["stage5_product_hooks_and_auto_os"]["hooks"]["CS-36"]
        codes = {v["code"] for v in b3.validate_b3_report(rep)}
        self.assertIn("M8_B3_MISSING_PRODUCT_HOOK", codes)

        rep2 = _make_valid_report()
        rep2["stage5_product_hooks_and_auto_os"]["hooks"]["CS-37"]["removed_in_m8"] = True
        codes2 = {v["code"] for v in b3.validate_b3_report(rep2)}
        self.assertIn("M8_B3_HOOK_REMOVED_PREMATURELY", codes2)

    def test_06_rejects_default_race_violation_and_cache_overlap(self) -> None:
        rep = _make_valid_report()
        rep["policy"]["default_race_preserved"] = False
        rep["stage4_rollback_and_default_race"]["default_race_preserved"] = False
        rep["stage4_rollback_and_default_race"]["default_race_receipt"]["sdk_probed"] = True
        codes = {v["code"] for v in b3.validate_b3_report(rep)}
        self.assertIn("M8_B3_DEFAULT_RACE_VIOLATION", codes)

        rep_c = _make_valid_report()
        rep_c["stage2_upgrade_v1_to_v2"]["v2_cache_namespace"] = rep_c["stage2_upgrade_v1_to_v2"]["v1_cache_namespace"]
        codes_c = {v["code"] for v in b3.validate_b3_report(rep_c)}
        self.assertIn("M8_B3_CACHE_OVERLAP", codes_c)

    def test_07_live_atomic_install_upgrade_corrupt_reject_rollback_state_machine(self) -> None:
        """Exercise real filesystem atomic pointer, 3 corrupt rejections, symlink rejection, and rollback (zero builds)."""
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "install-root"
            staging = Path(td) / "staging"
            root.mkdir(parents=True)
            staging.mkdir(parents=True)

            # Cold install v1
            v1_src = staging / "v1"
            _create_fixture_release(v1_src, "v1", "0.6.0-m8.1")
            res1 = b3.attempt_activate_release(root, v1_src, "v1", transition="cold_install")
            self.assertTrue(res1["activated"], res1)
            self.assertEqual(b3.read_current_pointer(root)["active_release"], "v1")
            self.assertEqual(b3.count_symlinks(root), [])

            # Persist UTF-8 Chinese user data
            ud = root / "user-data"
            (ud / "notes").mkdir(parents=True)
            (ud / "notes/welcome.md").write_text("# 持久化测试：甲乙丙丁\n", encoding="utf-8")
            snap1 = b3.snapshot_user_data(ud)

            # Upgrade v1 -> v2
            v2_src = staging / "v2"
            _create_fixture_release(v2_src, "v2", "0.6.0-m8.2")
            res2 = b3.attempt_activate_release(root, v2_src, "v2", transition="upgrade")
            self.assertTrue(res2["activated"], res2)
            self.assertEqual(b3.read_current_pointer(root)["active_release"], "v2")
            self.assertEqual(b3.snapshot_user_data(ud)["aggregate_sha256"], snap1["aggregate_sha256"])

            # Corrupt 1: tampered bin/aav
            c1 = staging / "c1"
            _create_fixture_release(c1, "v3-tamper", "0.6.0-m8.3")
            aav = c1 / b3.AAV_PATH
            raw = bytearray(aav.read_bytes())
            raw[-1] ^= 0xFF
            aav.write_bytes(bytes(raw))
            r_c1 = b3.attempt_activate_release(root, c1, "v3-tamper", transition="upgrade")
            self.assertFalse(r_c1["activated"])
            self.assertTrue(r_c1["pointer_unchanged"])
            self.assertIn("aace.sdk/digest-mismatch", r_c1["rejection_codes"])

            # Corrupt 2: EM_X86_64 archive even after digest re-sign
            c2 = staging / "c2"
            _create_fixture_release(c2, "v3-x64", "0.6.0-m8.3")
            x64_ar = sdk_pkg._make_minimal_x86_64_ar()
            ar_rel = "lib/runtime-dev/" + b3.RUNTIMES[0]
            (c2 / "sdk" / ar_rel).write_bytes(x64_ar)
            sm = json.loads((c2 / "sdk" / sdk_pkg.SDK_MANIFEST_FILENAME).read_text(encoding="utf-8"))
            for e in sm["runtime_archives"]:
                if e["rel_path"] == ar_rel:
                    e["sha256"] = sdk_pkg.sha256_bytes(x64_ar)
                    e["size_bytes"] = len(x64_ar)
            sm["sdk_digest"] = sdk_pkg.compute_sdk_digest(sm)
            b3.write_json(c2 / "sdk" / sdk_pkg.SDK_MANIFEST_FILENAME, sm)
            rm = json.loads((c2 / "release-manifest.json").read_text(encoding="utf-8"))
            rm["sdk_digest"] = sm["sdk_digest"]
            b3.write_json(c2 / "release-manifest.json", rm)
            r_c2 = b3.attempt_activate_release(root, c2, "v3-x64", transition="upgrade")
            self.assertFalse(r_c2["activated"])
            self.assertTrue(r_c2["pointer_unchanged"])
            self.assertIn("aace.sdk/wrong-target", r_c2["rejection_codes"])

            # Corrupt 3: missing libac_text_runtime.a
            c3 = staging / "c3"
            _create_fixture_release(c3, "v3-missing", "0.6.0-m8.3")
            (c3 / "sdk/lib/runtime-dev" / b3.RUNTIMES[1]).unlink()
            r_c3 = b3.attempt_activate_release(root, c3, "v3-missing", transition="upgrade")
            self.assertFalse(r_c3["activated"])
            self.assertTrue(r_c3["pointer_unchanged"])
            self.assertIn("aace.sdk/missing-file", r_c3["rejection_codes"])

            # Corrupt 4: symlink injected into candidate release
            c4 = staging / "c4"
            _create_fixture_release(c4, "v3-sym", "0.6.0-m8.3")
            if b3.WINDOWS:
                with patch.object(sdk_pkg, "is_link", side_effect=lambda p: p == c4 / "sdk/bin"):
                    r_c4 = b3.attempt_activate_release(root, c4, "v3-sym", transition="upgrade")
            else:
                os.symlink(c4 / "sdk/bin/aav", c4 / "sdk/bin/aav-link")
                r_c4 = b3.attempt_activate_release(root, c4, "v3-sym", transition="upgrade")
            self.assertFalse(r_c4["activated"])
            self.assertTrue(r_c4["pointer_unchanged"])
            self.assertIn("aace.sdk/symlink-forbidden", r_c4["rejection_codes"])

            # Still v2, user-data unchanged
            self.assertEqual(b3.read_current_pointer(root)["active_release"], "v2")
            self.assertEqual(b3.snapshot_user_data(ud)["aggregate_sha256"], snap1["aggregate_sha256"])

            # Explicit rollback v2 -> v1
            rb = b3.rollback_release(root, "v1")
            self.assertTrue(rb["activated"], rb)
            self.assertEqual(b3.read_current_pointer(root)["active_release"], "v1")
            self.assertEqual(b3.snapshot_user_data(ud)["aggregate_sha256"], snap1["aggregate_sha256"])
            self.assertEqual(b3.count_symlinks(root), [])

    def test_09_reject_mixed_release_metadata_without_touching_current(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td) / "installed"
            root.mkdir()
            v1 = Path(td) / "v1"
            _create_fixture_release(v1, "v1", "0.6.0-m8.1")
            self.assertTrue(b3.attempt_activate_release(root, v1, "v1", "cold_install")["activated"])
            before = (root / "current.json").read_bytes()
            v2 = Path(td) / "v2"
            manifest = _create_fixture_release(v2, "v2", "0.6.0-m8.2")
            for payload, code in [
                ({}, "aace.release/bad-manifest"),
                ([], "aace.release/bad-manifest"),
                ({**manifest, "release_id": "other"}, "aace.release/identity-mismatch"),
                ({**manifest, "sdk_version": "wrong"}, "aace.release/version-mismatch"),
                ({**manifest, "cache_namespace": "other"}, "aace.cache/invalid-key"),
            ]:
                b3.write_json(v2 / "release-manifest.json", payload)
                result = b3.attempt_activate_release(root, v2, "v2", "upgrade")
                self.assertFalse(result["activated"])
                self.assertIn(code, result["rejection_codes"])
                self.assertEqual((root / "current.json").read_bytes(), before)
            with self.assertRaises(ValueError):
                b3.attempt_activate_release(root, v1, "v1", "upgrade")
            self.assertEqual((root / "current.json").read_bytes(), before)

    def test_08_guide_doc_consistency(self) -> None:
        guide = REPO_ROOT / "docs/guides/m8-install-upgrade-and-hooks.md"
        self.assertTrue(guide.is_file(), f"missing guide: {guide}")
        text = guide.read_text(encoding="utf-8")
        missing = [tok for tok in REQUIRED_GUIDE_TOKENS if tok not in text]
        self.assertEqual(missing, [], f"guide missing required tokens: {missing}")


def main() -> int:
    t0 = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestM8B3InstallUpgradeVerify)
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    elapsed = monotonic() - t0
    print(f"\n[test_m8_b3_install_upgrade_verify] elapsed={elapsed:.3f}s limit={WALL_LIMIT_SECONDS:.3f}s")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: test_m8_b3_install_upgrade_verify exceeded wall budget ({elapsed:.3f}s > {WALL_LIMIT_SECONDS:.3f}s)")
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    raise SystemExit(main())
