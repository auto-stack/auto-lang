#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO implicit builds) for PLAN-1506 (M7 C3):
  - Zero-handwritten-syntax clean closure construction & fail-closed injection refusal;
  - Repo handwritten syntax files remain physically intact on disk for RACE;
  - Final `m7.host-manifest/1` (`state="verified"`) + `m7.target-manifest/1` & cross-target refusal;
  - `docs/guides/m7-bootstrap-signoff-checklist.md` completeness, tamper rejection & cross-doc sync;
  - Live `$P/m7-c3/` receipt & manifest verification when artifact root is present.
"""

from __future__ import annotations

import copy
import json
import os
from pathlib import Path
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m7_baseline_audit as m7  # noqa: E402
import m7_c3_joint_verify as c3  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_verified_dual_manifests() -> tuple[dict, dict]:
    lock_sha = _hex("c")
    lld_sha = _hex("d")
    host = {
        "schema": m7.HOST_MANIFEST_SCHEMA,
        "generated_at_utc": "2026-12-27T05:30:00Z",
        "host": {
            "os": "linux",
            "arch": "aarch64",
            "triple": m7.TARGET_TRIPLE,
            "uname": "Linux spark-805f 6.11.0-1014-nvidia aarch64 GNU/Linux",
        },
        "toolchain": {
            "rustc_version": "rustc 1.100.1 (20ddd0171 2026-11-25)",
            "cargo_version": "cargo 1.100.1",
            "python_version": "3.12.3",
            "linker": {
                "identity": "ld.lld",
                "path": "/sysroot/bin/gcc-ld/ld.lld",
                "version": "LLD 23.1.5",
                "sha256": lld_sha,
            },
        },
        "source_baseline": {
            "auto_lang_commit": _hex("1", 40),
            "auto_lang_branch": "plan-1506-dev",
            "cargo_lock_sha256": lock_sha,
            "auto_parser_commit": _hex("2", 40),
        },
        "compilers": {
            "gen0": {
                "kind": "rust-race-gen0",
                "rustc_version": "rustc 1.100.1 (20ddd0171 2026-11-25)",
                "prepare_gen1_path": "/work/target/release/prepare-gen1",
                "prepare_gen1_sha256": _hex("3"),
            },
            "gen1_debug": {
                "mode": "debug",
                "compile_path": "direct-ac",
                "codegen_backend": "cranelift",
                "source_fingerprint_blake3": _hex("4"),
                "compile_exe_sha256": _hex("5"),
                "bridge_exe_sha256": _hex("6"),
                "worker_exe_sha256": _hex("7"),
            },
            "gen1_release": {
                "mode": "release",
                "compile_path": "a2r",
                "codegen_backend": "rustc-llvm",
                "source_fingerprint_blake3": _hex("4"),
                "compile_exe_sha256": _hex("8"),
                "bridge_exe_sha256": _hex("6"),
                "worker_exe_sha256": _hex("7"),
            },
        },
        "seed_provenance": {
            "policy": "dual-path-bootstrap",
            "gen0_seed_origin": "auto-lang Rust workspace (cargo --offline --locked)",
            "default_product_impl": "RACE",
            "aace_activation": "explicit-opt-in",
            "aace_dev_readonly": True,
        },
        "aa2r_recovery_snapshot": copy.deepcopy(c3.PLAN1505_VERIFIED_RECOVERY),
    }
    target = {
        "schema": m7.TARGET_MANIFEST_SCHEMA,
        "generated_at_utc": "2026-12-27T05:30:00Z",
        "target": {
            "triple": m7.TARGET_TRIPLE,
            "os": "linux",
            "arch": "aarch64",
            "env": "gnu",
            "elf_machine": m7.TARGET_ELF_MACHINE,
            "abi": m7.TARGET_ABI,
        },
        "elf_policy": {
            "format": "ELF64",
            "endianness": "little",
            "pt_interp": "none",
            "static_executable": True,
            "forbidden_dynamic_imports": [
                "libc.so.6",
                "libpthread.so.0",
                "ld-linux-aarch64.so.1",
            ],
        },
        "linker": {
            "identity": "ld.lld",
            "path": "/sysroot/bin/gcc-ld/ld.lld",
            "version": "LLD 23.1.5",
            "sha256": lld_sha,
        },
        "runtime_archives": [
            {
                "role": role,
                "crate": crate,
                "filename": fname,
                "path": f"/target/{m7.TARGET_TRIPLE}/runtime-dev/{fname}",
                "profile": "runtime-dev",
                "target_triple": m7.TARGET_TRIPLE,
                "elf_machine": m7.TARGET_ELF_MACHINE,
                "bytes": 12345,
                "sha256": _hex("9"),
            }
            for role, crate, fname in m7.EXPECTED_RUNTIME_ARCHIVES
        ],
        "host_manifest_ref": {
            "schema": m7.HOST_MANIFEST_SCHEMA,
            "host_triple": m7.TARGET_TRIPLE,
            "cargo_lock_sha256": lock_sha,
        },
    }
    return host, target


class TestCleanClosureZeroHandwritten(unittest.TestCase):
    def test_clean_closure_build_and_fail_closed_tamper_controls(self):
        parser_root = c3.resolve_parser_root(REPO_ROOT)
        with tempfile.TemporaryDirectory() as td:
            dest = Path(td) / "clean-closure"
            audit = c3.build_clean_closure(REPO_ROOT, parser_root, dest)
            self.assertTrue(audit["valid"], f"clean closure invalid: {audit['errors']}")
            self.assertEqual(audit["symlinks_count"], 0)
            self.assertEqual(audit["forbidden_files_found"], [])
            self.assertEqual(audit["forbidden_imports_found"], [])
            self.assertGreater(audit["total_at_files"], 60)
            self.assertEqual(audit["components"]["generated-frontend"]["files"], 5)
            self.assertEqual(audit["components"]["auto-parser-auto"]["files"], 10)
            self.assertGreaterEqual(audit["components"]["aav"]["files"], 7)
            self.assertGreaterEqual(audit["components"]["aa2r"]["files"], 5)

            # Comments mentioning `use app.syntax_parse` must NOT false-positive.
            note_file = dest / "aac/support/comment_probe.at"
            note_file.write_text(
                "// reference only: use app.syntax_parse.foo\n"
                "/* block: use app.syntax_lexer.bar */\n"
                "pub fn ok() int { return 1 }\n",
                encoding="utf-8",
            )
            audit_comment = c3.audit_clean_closure(dest)
            self.assertTrue(audit_comment["valid"], audit_comment["errors"])
            note_file.unlink()

            # Negative control 1: inject forbidden legacy handwritten file `syntax_lexer.at`.
            bad_lex = dest / "aac/syntax/syntax_lexer.at"
            bad_lex.parent.mkdir(parents=True, exist_ok=True)
            bad_lex.write_text("pub fn lex() int { return 0 }\n", encoding="utf-8")
            audit_bad_lex = c3.audit_clean_closure(dest)
            self.assertFalse(audit_bad_lex["valid"])
            self.assertIn("aac/syntax/syntax_lexer.at", audit_bad_lex["forbidden_files_found"])
            bad_lex.unlink()

            # Negative control 2: inject forbidden `syntax_frontend.at`.
            bad_fe = dest / "aac/syntax/syntax_frontend.at"
            bad_fe.write_text("pub fn fe() int { return 0 }\n", encoding="utf-8")
            audit_bad_fe = c3.audit_clean_closure(dest)
            self.assertFalse(audit_bad_fe["valid"])
            self.assertIn("aac/syntax/syntax_frontend.at", audit_bad_fe["forbidden_files_found"])
            bad_fe.unlink()

            # Negative control 3: inject live `use app.syntax_parse` import.
            bad_imp = dest / "aac/semantics/bad_import.at"
            bad_imp.write_text(
                "use app.syntax_parse.parse_program\npub fn bad() int { return 0 }\n",
                encoding="utf-8",
            )
            audit_bad_imp = c3.audit_clean_closure(dest)
            self.assertFalse(audit_bad_imp["valid"])
            self.assertEqual(len(audit_bad_imp["forbidden_imports_found"]), 1)
            self.assertEqual(
                audit_bad_imp["forbidden_imports_found"][0]["file"],
                "aac/semantics/bad_import.at",
            )
            bad_imp.unlink()

            # Final re-audit after cleanup returns to clean valid state.
            self.assertTrue(c3.audit_clean_closure(dest)["valid"])

    def test_repo_handwritten_files_remain_intact_on_disk(self):
        intact = c3.audit_repo_handwritten_intact(REPO_ROOT)
        self.assertTrue(intact["intact"], f"missing repo handwritten files: {intact['missing']}")
        self.assertEqual(intact["files_count"], 5)


class TestDualManifestsFinalVerified(unittest.TestCase):
    def test_verified_dual_manifests_and_negative_controls(self):
        host, target = _make_verified_dual_manifests()
        self.assertEqual(c3.validate_final_verified_dual_manifests(host, target), [])
        neg = c3.verify_dual_manifest_negative_controls(host, target)
        self.assertTrue(neg["all_rejected"], neg)
        self.assertEqual(neg["count"], 5)

        # Reject non-zero external dependencies or manual .rs edits
        bad_deps = copy.deepcopy(host)
        bad_deps["aa2r_recovery_snapshot"]["external_dependencies"] = 1
        self.assertTrue(c3.validate_final_verified_dual_manifests(bad_deps, target))

        bad_edits = copy.deepcopy(host)
        bad_edits["aa2r_recovery_snapshot"]["manual_rs_edits"] = 1
        self.assertTrue(c3.validate_final_verified_dual_manifests(bad_edits, target))

        bad_count = copy.deepcopy(host)
        bad_count["aa2r_recovery_snapshot"]["snapshot_files_count"] = 119
        self.assertTrue(c3.validate_final_verified_dual_manifests(bad_count, target))


class TestSignoffChecklistAndCrossDocs(unittest.TestCase):
    def test_live_signoff_checklist_valid_and_tamper_rejected(self):
        checklist_path = REPO_ROOT / "docs/guides/m7-bootstrap-signoff-checklist.md"
        self.assertTrue(checklist_path.is_file(), f"missing {checklist_path}")
        text = checklist_path.read_text(encoding="utf-8")
        res = c3.validate_signoff_checklist_doc(text)
        self.assertTrue(res["valid"], f"signoff checklist validation failed: {res['errors']}")

        # Tampering a critical token must be rejected.
        tampered = text.replace("m7.target-manifest/1", "m7.tampered/0")
        res_bad = c3.validate_signoff_checklist_doc(tampered)
        self.assertFalse(res_bad["valid"])
        self.assertTrue(any("m7.target-manifest/1" in e for e in res_bad["errors"]))

    def test_cross_doc_consistency(self):
        res = c3.validate_cross_doc_consistency(REPO_ROOT)
        self.assertTrue(res["valid"], f"cross-doc consistency failed: {res['errors']}")


class TestOptionalLiveM7C3Artifacts(unittest.TestCase):
    def _locate_m7_c3_dir(self) -> Path | None:
        if os.environ.get("M7_C3_ARTIFACTS"):
            p = Path(os.environ["M7_C3_ARTIFACTS"]).resolve()
            return p if p.is_dir() else None
        if os.environ.get("AUTO_PLAN_ARTIFACTS"):
            p = Path(os.environ["AUTO_PLAN_ARTIFACTS"]).resolve() / "m7-c3"
            return p if p.is_dir() else None
        default_p = (Path.home() / "autostack/plan-artifacts/plan-1506/m7-c3").resolve()
        return default_p if default_p.is_dir() else None

    def test_live_receipts_and_verified_dual_manifests_if_present(self):
        c3_dir = self._locate_m7_c3_dir()
        if c3_dir is None:
            return

        cr_path = c3_dir / "clean-rebuild-receipt.json"
        if cr_path.is_file():
            cr = json.loads(cr_path.read_text(encoding="utf-8"))
            self.assertEqual(cr["schema"], c3.CLEAN_REBUILD_SCHEMA)
            self.assertTrue(cr["all_passed"])
            self.assertTrue(cr["clean_closure"]["valid"])
            self.assertEqual(cr["clean_closure"]["forbidden_files_found"], [])
            self.assertEqual(cr["clean_closure"]["forbidden_imports_found"], [])
            self.assertEqual(cr["clean_closure"]["symlinks_count"], 0)
            self.assertTrue(cr["repo_handwritten_intact"]["intact"])
            self.assertGreaterEqual(cr["totals"]["tests_passed"], 48)
            self.assertEqual(cr["totals"]["tests_failed"], 0)

        perf_path = c3_dir / "perf-debug-vs-release.json"
        if perf_path.is_file():
            perf = json.loads(perf_path.read_text(encoding="utf-8"))
            self.assertEqual(perf["schema"], c3.PERF_SCHEMA)
            self.assertTrue(perf["all_passed"])
            self.assertEqual(
                perf["modes"]["debug"]["source_fingerprint_blake3"],
                perf["modes"]["release"]["source_fingerprint_blake3"],
            )
            self.assertGreater(perf["modes"]["debug"]["compile_exe_bytes"], 0)
            self.assertGreater(perf["modes"]["release"]["compile_exe_bytes"], 0)
            self.assertEqual(len(perf["compile_workloads"]), len(c3.BENCHMARK_WORKLOADS))
            for wl in perf["compile_workloads"]:
                self.assertTrue(wl["parity_exact"], wl)
                self.assertGreater(wl["debug_median_ms"], 0.0)
                self.assertGreater(wl["release_median_ms"], 0.0)

        host_p = c3_dir / "host-manifest.json"
        target_p = c3_dir / "target-manifest.json"
        if host_p.is_file() and target_p.is_file():
            host = json.loads(host_p.read_text(encoding="utf-8"))
            target = json.loads(target_p.read_text(encoding="utf-8"))
            self.assertEqual(c3.validate_final_verified_dual_manifests(host, target), [])
            neg = c3.verify_dual_manifest_negative_controls(host, target)
            self.assertTrue(neg["all_rejected"], neg)


def main() -> int:
    started = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - started
    print(f"test_m7_c3_joint_verify wall={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: exceeded {WALL_LIMIT_SECONDS:.3f}s wall limit ({elapsed:.3f}s)", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
