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
from types import SimpleNamespace
import unittest
from unittest.mock import patch

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_c1_three_path_recovery as c1  # noqa: E402
import m8_isolation_audit as m8_audit  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


class WindowsSeedSourceTests(unittest.TestCase):
    def test_seed_binds_platform_generator_and_both_operation_tables(self):
        import m85_windows_seed as seed

        base = ["Cargo.lock", "aa2r/driver/aa2r_main.at", "aav/driver/aav_main.at",
                "auto-parser-auto/grammar_frontend_gen.at", "tests/aac-syntax/semantic_driver.at",
                "crates/av/examples/prepare_m7_aa2r_closure_native.rs"]
        platform = ["tests/aac-syntax/src/platform_signatures.rs",
                    "crates/av-core/src/platform_io.rs", "crates/core/src/source/platform_io.rs"]
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name in base + platform:
                f = root / name
                f.parent.mkdir(parents=True, exist_ok=True)
                f.write_text(name, encoding="utf-8")
            with patch.object(seed, "ROOT", root), patch.dict(
                os.environ, {"AUTO_PARSER_AUTO_DIR": str(root / "auto-parser-auto")}
            ):
                lines = {n: f"{seed.sha(root / n)}  {n}\n" for n in base + platform}
                manifest = root / "sources.sha256"
                manifest.write_text("".join(lines.values()), encoding="utf-8")
                self.assertEqual(set(seed.check_sources(root)), set(lines))
                for missing in platform:
                    manifest.write_text("".join(v for k, v in lines.items() if k != missing),
                                        encoding="utf-8")
                    with self.assertRaisesRegex(ValueError, "missing-source"):
                        seed.check_sources(root)
                manifest.write_text("".join(lines.values()), encoding="utf-8")
                (root / platform[1]).write_text("changed budget", encoding="utf-8")
                with self.assertRaisesRegex(ValueError, "stale-source"):
                    seed.check_sources(root)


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
            if os.name == "nt":
                # A standard Windows account cannot create a link. Inject the
                # filesystem observation, preserving the real admission call.
                with patch.object(Path, "is_symlink", return_value=True):
                    with self.assertRaises(c1.RecoveryError) as cm_sym:
                        c1.admit_seed_binary(elf_path)
            else:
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

    def test_windows_raw_pe_fixed_point_checks_bytecode_and_parent(self):
        from m7_bootstrap_verify import compare
        children = {
            f"gen{gen}-{entry}": {
                "image_sha256": entry, "s_abc_sha256": entry, "validation": entry,
                "source_digest": entry, "grammar_digest": "grammar",
                "stdlib_digest": "std", "runtime_identity": "runtime",
                "bridge_digest": "bridge", "parent_compiler_digest": "previous" if gen == 2 else "g2",
                "image_blake3": "g2" if entry == "compiler" else "boot",
            }
            for gen in (2, 3) for entry in ("compiler", "boot")
        }
        compare(children)
        for entry in ("compiler", "boot"):
            for field in ("image_sha256", "s_abc_sha256", "parent_compiler_digest", "bridge_digest"):
                changed = copy.deepcopy(children)
                changed[f"gen3-{entry}"][field] = "changed"
                with self.subTest(entry=entry, field=field), self.assertRaises(ValueError):
                    compare(changed)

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


class TestWindowsReplay(unittest.TestCase):
    def test_boot_reduction_rejects_old_exit_and_changed_grammar(self):
        import m7_bootstrap_verify as pe

        expected = "boot-exit=1128033384"
        pe.check_boot_validation(expected, REPO_ROOT)
        for wrong in ("boot-exit=1123076701", "boot-exit=1272708636", "boot-exit=1128033385", expected + "0"):
            with self.subTest(wrong=wrong), self.assertRaisesRegex(ValueError, "wrong Windows Boot"):
                pe.check_boot_validation(wrong, REPO_ROOT)

        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            grammar = Path("grammars/auto-source.at")
            lock = Path("tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json")
            for rel in (grammar, lock):
                (root / rel).parent.mkdir(parents=True, exist_ok=True)
                (root / rel).write_bytes((REPO_ROOT / rel).read_bytes())
            pe.check_boot_validation(expected, root)
            (root / grammar).write_bytes((REPO_ROOT / grammar).read_bytes() + b" ")
            with self.assertRaisesRegex(ValueError, "grammar source"):
                pe.check_boot_validation(expected, root)
            (root / grammar).write_bytes((REPO_ROOT / grammar).read_bytes())
            data = json.loads((root / lock).read_bytes())
            profile = next(r for r in data["profiles"] if r["config"] == "aac")
            profile["n_rules"] -= 1
            (root / lock).write_text(json.dumps(data), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "grammar profile"):
                pe.check_boot_validation(expected, root)

    def test_generation_rehashes_actual_services_smokes_and_both_manifests(self):
        import m7_bootstrap_verify as pe
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            folder = root / "gen2-compiler"
            folder.mkdir()
            seed = root / "previous.exe"
            image, abc = folder / pe.COMPILER, folder / "s.abc"
            bridge, runtime = root / "ace-aac-bridge.exe", root / "collections.lib"
            for path in (seed, image, abc, bridge, runtime):
                path.write_bytes(path.name.encode())
            for name in ("compiler-smoke", "seed-smoke"):
                (folder / name).mkdir()
                (folder / name / "main.at").write_bytes(b"fn main() int { return 42 }\n")
                (folder / name / "s.abc").write_bytes(name.encode())
            child_smoke = folder / "compiler-smoke/s.abc"
            seed_smoke = folder / "seed-smoke/s.abc"
            validation = "compiler-smoke=" + pe.sha(child_smoke)
            record = dict(schema="aac-gen-next/1", target=pe.TARGET, entry="compiler",
                          child_exe=pe.COMPILER, frontend_mode="generated-auto-av", handwritten_syntax_files=0,
                          image_sha256=pe.sha(image), image_blake3=pe.sha(image), image_bytes=image.stat().st_size,
                          s_abc_sha256=pe.sha(abc), s_abc_blake3=pe.sha(abc), s_abc_bytes=abc.stat().st_size,
                          parent_compiler_digest=pe.sha(seed), bridge_digest=pe.sha(bridge),
                          runtime_identity=pe.sha(runtime), validation=validation,
                          source_digest="src", grammar_digest="grammar", stdlib_digest="std",
                          recovery_seed=dict(sha256=pe.sha(seed), target=pe.TARGET, purpose="recovery-compiler",
                                             smoke_result=42, cache_enabled=False, smoke_abc_blake3=pe.sha(seed_smoke)))
            manifest = folder / "generation.manifest"
            manifest.write_text(json.dumps(record), encoding="utf-8")
            native = folder / "compile.manifest"
            native.write_text("\n".join([
                "fingerprint", pe.sha(image), pe.sha(seed), pe.sha(bridge), pe.sha(runtime), "link-receipt=x",
                validation, "bridge-source=src", "bridge-grammar=grammar", "bridge-passes=x", "bridge-stdlib=std",
                "bridge-dependencies=x", "abc=" + pe.sha(abc), "target=" + pe.TARGET, "abc-sha256=" + pe.sha(abc),
                "image-sha256=" + pe.sha(image), "frontend_mode=generated-auto-av", "handwritten_syntax_files=0",
            ]), encoding="utf-8")
            options = dict(gen_next=root / "driver.exe", parent=root, seed=seed, seed_sha=pe.sha(seed))
            # Substitute the digest engine and PE parser only. Every path is read from disk.
            with patch.dict(os.environ, ACE_AAC_COLLECTIONS_LIB=str(runtime)), \
                    patch.object(pe, "blake3", side_effect=lambda driver, path: pe.sha(path)), \
                    patch.object(pe, "check_pe", side_effect=pe.sha):
                self.assertEqual(pe.audit_child(folder, "compiler", 2, **options), record)
                for path in (seed, image, abc, bridge, runtime, child_smoke, seed_smoke, native):
                    original = path.read_bytes()
                    path.write_bytes(original + b"!")
                    with self.subTest(path=path), self.assertRaises(ValueError):
                        pe.audit_child(folder, "compiler", 2, **options)
                    path.write_bytes(original)
                for key in ("image_blake3", "s_abc_blake3", "parent_compiler_digest"):
                    manifest.write_text(json.dumps({**record, key: "0" * 64}), encoding="utf-8")
                    with self.subTest(key=key), self.assertRaises(ValueError):
                        pe.audit_child(folder, "compiler", 2, **options)

    def test_three_paths_bind_external_pins_and_per_path_receipts(self):
        import m7_bootstrap_verify as pe
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            args = SimpleNamespace(gen_next=root / "driver.exe", gen_next_sha256="d" * 64, gen1=root / "gen1",
                                   seed_digest="a" * 64, race_digest="b" * 64, promotion_digest="c" * 64)
            parents = {name: (root / name, str(i) * 64)
                       for i, name in enumerate(("previous-ace", "zero-auto", "frozen-race"), 1)}
            children = {f"gen{n}-{entry}": dict(image_sha256=entry, s_abc_sha256=entry, validation=entry,
                        source_digest=entry, grammar_digest="grammar", stdlib_digest="std", runtime_identity="lib",
                        bridge_digest="bridge", parent_compiler_digest="g2" if n == 3 else "seed",
                        image_blake3="g2", wall_seconds=1.0) for entry in ("compiler", "boot") for n in (2, 3)}
            doc = dict(schema="m85.windows-three-path-recovery/1", target=pe.WINDOWS_TARGET,
                       source_commit="f" * 40, snapshot_sha256=args.seed_digest, frozen_receipt_sha256=args.race_digest,
                       promotions_sha256=args.promotion_digest, paths={})
            for name, (folder, digest) in parents.items():
                folder.mkdir()
                item = dict(schema="m85.windows-pe-bootstrap/1", target=pe.WINDOWS_TARGET,
                            parent_sha256=digest, gen_next_sha256=args.gen_next_sha256, children=children)
                doc["paths"][name] = item
                (folder / "windows-bootstrap.json").write_text(json.dumps(item), encoding="utf-8")

            def observe(path, entry, n, **kwargs):
                self.assertEqual(kwargs["seed_sha"], parents[path.parent.name][1] if n == 2 else None)
                return {k: v for k, v in children[path.name].items() if k != "wall_seconds"}

            with patch.object(c1, "admit_windows_inputs", return_value=parents), \
                    patch.object(m8_audit, "git_output", return_value=doc["source_commit"]), \
                    patch.object(pe, "check_pe", return_value=args.gen_next_sha256), \
                    patch.object(pe, "audit_child", side_effect=observe) as audit:
                c1.validate_windows_drill(doc, root, args)
                self.assertEqual(audit.call_count, 12)
                for key in ("source_commit", "snapshot_sha256", "frozen_receipt_sha256", "promotions_sha256"):
                    changed = {**doc, key: "0" * len(doc[key])}
                    with self.subTest(key=key), self.assertRaises(ValueError):
                        c1.validate_windows_drill(changed, root, args)
                receipt = root / "previous-ace/windows-bootstrap.json"
                for key in ("gen_next_sha256", "parent_sha256"):
                    changed = copy.deepcopy(doc)
                    altered = changed["paths"]["previous-ace"]
                    altered[key] = "0" * 64
                    receipt.write_text(json.dumps(altered), encoding="utf-8")
                    with self.subTest(key=key), self.assertRaises(ValueError):
                        c1.validate_windows_drill(changed, root, args)
                    with self.assertRaises(ValueError):
                        c1.validate_windows_drill(doc, root, args)

    def test_zero_seed_requires_build_and_replay_evidence_in_addition_to_counts(self):
        import m85_windows_seed as seed
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            out = root / "cold"
            out.mkdir()
            (out / "build.log").write_bytes(b"offline build")
            pin = "a" * 64
            info = {"seed_digest": "b" * 64}
            binary = {"aac_recovered": {"sha256": "c" * 64}}
            build = dict(schema="m85.aa2r-windows-build/1", manifest_digest=pin, snapshot=info,
                         target=seed.sdk.WINDOWS_TARGET, binaries=binary, build_log_sha256=seed.sha(out / "build.log"),
                         command=["cargo", "build", "--offline", "--locked", "--release"],
                         rustc=["host: " + seed.sdk.WINDOWS_TARGET])
            seed.save(out / "build.json", build)
            hashes = {str(i): "d" * 64 for i in range(30)}
            modules = {str(i): {str(n): "e" * 64 for n in range(5)} for i in range(8)}
            reports = {"case_14": ["RESULT=i32:14", "LIVE_ALLOCS=0"]}
            result = dict(schema="m85.aa2r-windows-recovery/1", seed_kind="aa2r_offline_rust_snapshot",
                          target=seed.sdk.WINDOWS_TARGET, seed_digest=info["seed_digest"], manifest_digest=pin,
                          build_sha256=seed.sha(out / "build.json"), recovered_binaries=binary,
                          aa2r_gen1_eq_gen2_files=120, emitted={name: hashes for name in seed.CRATES},
                          frontend_files=40, frontend=modules, compiler_and_aav=reports, replay_directory="replay")
            receipt = out / "recovery.json"
            seed.save(receipt, result)
            with patch.object(seed, "admit", return_value=info), patch.object(seed, "binaries", return_value=binary), \
                    patch.object(seed, "files", return_value=hashes), patch.object(seed, "check_crate", return_value=hashes), \
                    patch.object(seed, "verify_frontend", return_value=modules) as frontend, \
                    patch.object(seed, "verify_compiler", return_value=reports) as compiler, patch.object(seed, "run") as run:
                self.assertEqual(seed.admit_recovery(root, pin, out), result)
                frontend.assert_called_once_with(None, out / "replay/frontend", None)
                compiler.assert_called_once_with(None, None, root / "fixtures", out / "replay/aac", None)
                for field in ("emitted", "frontend", "compiler_and_aav", "recovered_binaries"):
                    receipt.write_text(json.dumps({**result, field: {}}), encoding="utf-8")
                    with self.subTest(field=field), self.assertRaises(ValueError):
                        seed.admit_recovery(root, pin, out)
                receipt.write_text(json.dumps(result), encoding="utf-8")
                (out / "build.log").write_bytes(b"wrong")
                with self.assertRaises(ValueError):
                    seed.admit_recovery(root, pin, out)
                run.assert_not_called()

    def test_frozen_transition_admits_closures_and_rejects_conflicting_pair_or_size(self):
        import m85_frozen_stages as stages
        with tempfile.TemporaryDirectory() as td, patch.object(stages, "check_pe", return_value="a" * 64):
            out = Path(td)
            (out / "transition.log").write_bytes(b"value:0\n")
            (out / "transition.txt").write_bytes(b"MIR aac.base-mir/1 32\n")
            abc = out / "transition.abc"
            header = struct.pack("<4sHHI", b"AVAD", 5, 6, 1) + bytes(20)
            abc.write_bytes(header)
            self.assertEqual(stages.project_evidence(out, None, "transition")["abc_sha256"], stages.sha(abc))
            for wrong in (header + b"!", header[:6] + b"\x02" + header[7:], header[:4] + b"\x01" + header[5:]):
                abc.write_bytes(wrong)
                with self.assertRaises(ValueError):
                    stages.project_evidence(out, None, "transition")


class TestPlan1522WorktreeCleanupGuards(unittest.TestCase):
    """PLAN-1522 §5.3 negative controls: simulated guard rejection, stranger dirs,
    pre-existing paths, and symlinks must perform ZERO removals and forbid repo prune."""

    def test_fresh_target_rejects_preexisting_symlink_and_stranger_with_zero_removal(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td).resolve()
            dedicated = root / "path3"
            dedicated.mkdir()
            stranger = root / "other-plan-wt"
            stranger.mkdir()
            marker = stranger / "keep.txt"
            marker.write_text("precious", encoding="utf-8")

            # 1) Stranger path outside dedicated root -> rejected, zero removal
            with patch.object(c1, "list_git_worktrees", return_value=[]):
                with self.assertRaises(c1.RecoveryError) as cm:
                    c1.guard_fresh_worktree_target(dedicated, stranger, root)
                self.assertEqual(cm.exception.code, "m8.recovery/unsafe-worktree-target")
            self.assertTrue(marker.is_file())

            # 2) Pre-existing path inside dedicated root -> rejected, zero removal
            preexist = dedicated / "frozen-v06-m7"
            preexist.mkdir()
            pre_keep = preexist / "keep.txt"
            pre_keep.write_text("untouched", encoding="utf-8")
            with patch.object(c1, "list_git_worktrees", return_value=[]):
                with self.assertRaises(c1.RecoveryError) as cm2:
                    c1.guard_fresh_worktree_target(dedicated, preexist, root)
                self.assertEqual(cm2.exception.code, "m8.recovery/unsafe-worktree-target")
            self.assertTrue(pre_keep.is_file())

            # 3) Symlink target -> rejected, zero removal
            sym = dedicated / "sym-wt"
            sym.symlink_to(stranger)
            with patch.object(c1, "list_git_worktrees", return_value=[]):
                with self.assertRaises(c1.RecoveryError) as cm3:
                    c1.guard_fresh_worktree_target(dedicated, sym, root)
                self.assertEqual(cm3.exception.code, "m8.recovery/unsafe-worktree-target")
            self.assertTrue(sym.is_symlink() and marker.is_file())

    def test_guarded_remove_rejects_dirty_unavailable_and_stranger_zero_removal(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td).resolve()
            dedicated = root / "path3"
            dedicated.mkdir()
            wt = dedicated / "frozen-v06-m7"
            wt.mkdir()
            keep = wt / "important.txt"
            keep.write_text("do-not-delete", encoding="utf-8")
            stranger = root / "stranger-wt"
            stranger.mkdir()
            stranger_keep = stranger / "do-not-touch.txt"
            stranger_keep.write_text("safe", encoding="utf-8")

            # 1) Stranger directory not in dedicated root -> zero removal, subprocess never invoked
            with patch.object(c1, "list_git_worktrees", return_value=[wt, stranger]), \
                    patch.object(c1.subprocess, "run") as mock_run:
                with self.assertRaises(c1.RecoveryError) as cm:
                    c1.guarded_remove_owned_worktree(root, dedicated, stranger, owned_targets={wt})
                self.assertEqual(cm.exception.code, "m8.recovery/worktree-not-owned")
                mock_run.assert_not_called()
            self.assertTrue(stranger_keep.is_file())

            # 2) Unowned directory inside dedicated root -> zero removal
            with patch.object(c1, "list_git_worktrees", return_value=[wt]), \
                    patch.object(c1.subprocess, "run") as mock_run:
                with self.assertRaises(c1.RecoveryError) as cm2:
                    c1.guarded_remove_owned_worktree(root, dedicated, wt, owned_targets=set())
                self.assertEqual(cm2.exception.code, "m8.recovery/worktree-not-owned")
                mock_run.assert_not_called()
            self.assertTrue(keep.is_file())

            # 3) Simulated dirty worktree guard rejection -> scene preserved, zero removal
            dirty_proc = SimpleNamespace(returncode=0, stdout=" M dirty.rs\n", stderr="")
            with patch.object(c1, "list_git_worktrees", return_value=[wt]), \
                    patch.object(c1.subprocess, "run", return_value=dirty_proc) as mock_run:
                with self.assertRaises(c1.RecoveryError) as cm3:
                    c1.guarded_remove_owned_worktree(root, dedicated, wt, owned_targets={wt})
                self.assertEqual(cm3.exception.code, "m8.recovery/worktree-guard-dirty")
                self.assertEqual(mock_run.call_count, 1)  # only `git status`, never `worktree remove`
            self.assertTrue(keep.is_file())

            # 4) Simulated guard unavailable (git status rc=128) -> scene preserved, zero removal
            err_proc = SimpleNamespace(returncode=128, stdout="", stderr="fatal: not a git repo")
            with patch.object(c1, "list_git_worktrees", return_value=[wt]), \
                    patch.object(c1.subprocess, "run", return_value=err_proc) as mock_run:
                with self.assertRaises(c1.RecoveryError) as cm4:
                    c1.guarded_remove_owned_worktree(root, dedicated, wt, owned_targets={wt})
                self.assertEqual(cm4.exception.code, "m8.recovery/worktree-guard-unavailable")
                self.assertEqual(mock_run.call_count, 1)
            self.assertTrue(keep.is_file())

            # 5) Clean owned worktree -> calls ONLY non-forced `git worktree remove` (never --force, never prune)
            ok_status = SimpleNamespace(returncode=0, stdout="", stderr="")
            ok_rm = SimpleNamespace(returncode=0, stdout="", stderr="")
            with patch.object(c1, "list_git_worktrees", return_value=[wt]), \
                    patch.object(c1.m8_audit, "git_output", return_value=c1.FROZEN_V06_M7_COMMIT), \
                    patch.object(c1.subprocess, "run", side_effect=[ok_status, ok_rm]) as mock_run:
                c1.guarded_remove_owned_worktree(
                    root, dedicated, wt, owned_targets={wt}, expected_head=c1.FROZEN_V06_M7_COMMIT
                )
                self.assertEqual(mock_run.call_count, 2)
                rm_cmd = mock_run.call_args_list[1].args[0]
                self.assertEqual(rm_cmd, ["git", "-C", str(root), "worktree", "remove", str(wt)])
                self.assertNotIn("--force", rm_cmd)
                self.assertNotIn("prune", rm_cmd)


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
