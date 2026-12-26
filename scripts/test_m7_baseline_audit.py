#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, zero implicit builds) for PLAN-1496:
  - `scripts/m7_baseline_audit.py` (corpus freeze, Spark CL conservation & tamper controls,
    `m7.host-manifest/1` & `m7.target-manifest/1` dual manifests & cross-target mixing refusal,
    and `docs/guides/m7-bootstrap-inventory.md` completeness).
  - `scripts/aace-module-dependencies.py` M7 `aav/` & `aa2r/` zero-RACE-fallback guard.
"""

from __future__ import annotations

import copy
import importlib.util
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

WALL_LIMIT_SECONDS = 10.000


def _load_dep_module():
    spec = importlib.util.spec_from_file_location(
        "aace_module_dependencies", SCRIPT_DIR / "aace-module-dependencies.py"
    )
    mod = importlib.util.module_from_spec(spec)
    assert spec.loader is not None
    spec.loader.exec_module(mod)
    return mod


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_sample_rows() -> list[dict]:
    return [
        {
            "case": "case.pass.1",
            "case_file": "expressions.case.ad",
            "check": "av",
            "status": "PASS",
            "phase": "run",
            "code": "",
            "gap_family": "",
            "gap_code": "",
            "owner": "",
            "source_sha256": _hex("a"),
            "oracle_sha256": _hex("b"),
            "evidence": {"executable_blake3": _hex("e")},
            "detail": "",
        },
        {
            "case": "case.fail.1",
            "case_file": "array-slice.case.ad",
            "check": "av",
            "status": "FAIL",
            "phase": "run",
            "code": "",
            "gap_family": "",
            "gap_code": "",
            "owner": "PLAN-1142",
            "source_sha256": _hex("1"),
            "oracle_sha256": _hex("2"),
            "evidence": {},
            "detail": "exit 1 != 42",
        },
        {
            "case": "case.gap.py",
            "case_file": "python-context.case.ad",
            "check": "av",
            "status": "named_gap",
            "phase": "foreign",
            "code": "gen1.scope.foreign-python",
            "gap_family": "ffi",
            "gap_code": "AC-SCOPE-PYTHON",
            "owner": "PLAN-1164",
            "source_sha256": _hex("3"),
            "oracle_sha256": _hex("4"),
            "evidence": {},
            "detail": "python out of native scope",
        },
        {
            "case": "case.gap.fmod",
            "case_file": "float-boundaries.case.ad",
            "check": "av",
            "status": "named_gap",
            "phase": "link",
            "code": "gen1.link",
            "gap_family": "runtime",
            "gap_code": "gen1.link.fmod",
            "owner": "PLAN-1142",
            "source_sha256": _hex("5"),
            "oracle_sha256": _hex("6"),
            "evidence": {},
            "detail": "undefined symbol: fmod",
        },
        {
            "case": "case.no.av",
            "case_file": "legacy-native-library.case.ad",
            "check": "none",
            "status": "no_paired_av_check",
            "phase": "skip",
            "code": "",
            "gap_family": "",
            "gap_code": "",
            "owner": "",
            "source_sha256": _hex("7"),
            "oracle_sha256": "",
            "evidence": {},
            "detail": "no AV language-source probe check",
        },
    ]


def _make_valid_dual_manifests() -> tuple[dict, dict]:
    lock_sha = _hex("c")
    lld_sha = _hex("d")
    host = {
        "schema": m7.HOST_MANIFEST_SCHEMA,
        "generated_at_utc": "2026-12-26T14:00:00Z",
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
                "version": "LLD 20.1.0",
                "sha256": lld_sha,
            },
        },
        "source_baseline": {
            "auto_lang_commit": _hex("1", 40),
            "auto_lang_branch": "plan-1496-dev",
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
        "aa2r_recovery_snapshot": {
            "state": "not_yet_generated",
            "owner": "M7-C2",
            "contract": "offline cargo build --offline --locked",
        },
    }
    target = {
        "schema": m7.TARGET_MANIFEST_SCHEMA,
        "generated_at_utc": "2026-12-26T14:00:00Z",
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
            "forbidden_dynamic_imports": ["libc.so.6", "libpthread.so.0", "ld-linux-aarch64.so.1"],
        },
        "linker": {
            "identity": "ld.lld",
            "path": "/sysroot/bin/gcc-ld/ld.lld",
            "version": "LLD 20.1.0",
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


class TestCorpusFreeze(unittest.TestCase):
    def test_live_language_suite_denominator_exact(self):
        ls = m7.parse_language_suite(REPO_ROOT)
        self.assertEqual(ls["files_count"], 47)
        self.assertEqual(ls["cases_count"], 821)
        self.assertEqual(ls["declared_checks_count"], 3104)
        self.assertEqual(ls["rows_total"], 821)
        self.assertEqual(ls["required_cl_rows"], 752)
        self.assertEqual(ls["no_paired_av_check"], 69)
        self.assertEqual(ls["declared_skip"], 0)
        self.assertEqual(ls["ac_scope_python"], 67)
        self.assertEqual(ls["native_elf_applicable_rows"], 685)
        self.assertEqual(
            ls["required_cl_rows"] + ls["no_paired_av_check"] + ls["declared_skip"],
            ls["rows_total"],
        )
        self.assertTrue(m7.HEX64_RE.match(ls["suite_sha256"]))

    def test_live_aac_aav_aa2r_and_corpora_topology(self):
        corpus = m7.scan_m7_corpus(REPO_ROOT)
        self.assertEqual(corpus["schema"], m7.CORPUS_SCHEMA)
        aac = corpus["module_topology"]["aac"]
        self.assertEqual(aac["files_count"], 83)
        self.assertGreater(aac["total_lines"], 60000)
        iso = aac["handwritten_syntax_isolation"]
        self.assertEqual(iso["files_count"], 4)
        self.assertEqual(
            sorted(f["path"] for f in iso["files"]),
            sorted(m7.HANDWRITTEN_SYNTAX_ISOLATION_FILES),
        )
        aav_disk = len(list((REPO_ROOT / "aav").rglob("*.at"))) if (REPO_ROOT / "aav").is_dir() else 0
        aa2r_disk = len(list((REPO_ROOT / "aa2r").rglob("*.at"))) if (REPO_ROOT / "aa2r").is_dir() else 0
        self.assertEqual(corpus["module_topology"]["aav"]["at_files_count"], aav_disk)
        self.assertEqual(corpus["module_topology"]["aa2r"]["at_files_count"], aa2r_disk)
        self.assertGreaterEqual(aav_disk, 4)
        self.assertGreaterEqual(aa2r_disk, 4)
        apa = corpus["module_topology"]["auto_parser_auto"]
        self.assertTrue(apa["available"])
        self.assertTrue(apa["readonly"])
        self.assertGreaterEqual(apa["files_count"], 3)
        self.assertGreater(corpus["memory_safety_1338"]["total_tests"], 10)
        self.assertGreater(corpus["amp_comptime"]["ac_cte_files_count"], 10)
        self.assertGreater(corpus["age_checked_events"]["checked_events_tests"]["test_count"], 10)

    def test_missing_case_file_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            cases = root / "crates/auto-lang/test/cases"
            cases.mkdir(parents=True)
            (cases / "language.suite.ad").write_text(
                '```test-suite\nsuite { include: ["language/missing.case.ad"] }\n```\n',
                encoding="utf-8",
            )
            with self.assertRaises(FileNotFoundError):
                m7.parse_language_suite(root)


class TestSparkClConservation(unittest.TestCase):
    def test_valid_cl_baseline_passes_conservation(self):
        rows = _make_sample_rows()
        baseline = m7.classify_cl_rows(rows, suite_sha256=_hex("f"), mode="release", wall_seconds=1.23)
        self.assertEqual(baseline["counts"]["required"], 4)
        self.assertEqual(baseline["counts"]["pass"], 1)
        self.assertEqual(baseline["counts"]["fail"], 1)
        self.assertEqual(baseline["counts"]["named_gap"], 2)
        self.assertEqual(baseline["counts"]["ac_scope_python"], 1)
        self.assertEqual(baseline["counts"]["non_python_named_gap"], 1)
        self.assertEqual(baseline["counts"]["adapter_error"], 0)
        self.assertEqual(baseline["counts"]["no_paired_av_check"], 1)
        self.assertEqual(
            m7.validate_cl_baseline(baseline, rows=rows, expected_required=4, require_zero_adapter_errors=True),
            [],
        )

    def test_tampered_count_or_missing_or_mutated_row_rejected(self):
        rows = _make_sample_rows()
        baseline = m7.classify_cl_rows(rows, suite_sha256=_hex("f"))

        # 1. Tamper pass count by +1 without changing required
        bad_count = copy.deepcopy(baseline)
        bad_count["counts"]["pass"] += 1
        errs = m7.validate_cl_baseline(bad_count)
        self.assertTrue(any("bucket conservation" in e for e in errs), errs)

        # 2. Drop 1 row from the row ledger
        errs = m7.validate_cl_baseline(baseline, rows=rows[:-1])
        self.assertTrue(any("row ledger length" in e for e in errs), errs)

        # 3. Mutate 1 row from FAIL to PASS without updating summary
        mutated_rows = copy.deepcopy(rows)
        mutated_rows[1]["status"] = "PASS"
        mutated_rows[1]["evidence"] = {"executable_blake3": _hex("e")}
        errs = m7.validate_cl_baseline(baseline, rows=mutated_rows)
        self.assertTrue(any("row ledger mismatch" in e for e in errs), errs)

        # 4. Forged PASS row with no observation evidence
        forged_rows = copy.deepcopy(rows)
        forged_rows[0]["evidence"] = {}
        forged_rows[0]["code"] = ""
        errs = m7.validate_cl_baseline(baseline, rows=forged_rows)
        self.assertTrue(any("binds no real observation" in e for e in errs), errs)

        # 5. Duplicate row
        dup_rows = copy.deepcopy(rows)
        dup_rows[1]["case"] = dup_rows[0]["case"]
        dup_rows[1]["check"] = dup_rows[0]["check"]
        errs = m7.validate_cl_baseline(baseline, rows=dup_rows)
        self.assertTrue(any("duplicate row" in e for e in errs), errs)

    def test_strict_zero_adapter_error_gate(self):
        rows = _make_sample_rows()
        rows.append({
            "case": "case.spark.collections",
            "case_file": "list-places.case.ad",
            "check": "av",
            "status": "adapter_error",
            "phase": "bridge",
            "code": "gen1.bridge",
            "gap_family": "",
            "gap_code": "",
            "owner": "",
            "source_sha256": _hex("8"),
            "oracle_sha256": _hex("9"),
            "evidence": {},
            "detail": "unsupported Spark service NativeCollections",
        })
        baseline = m7.classify_cl_rows(rows, suite_sha256=_hex("f"))
        self.assertEqual(m7.validate_cl_baseline(baseline, rows=rows, require_zero_adapter_errors=False), [])
        errs = m7.validate_cl_baseline(baseline, rows=rows, require_zero_adapter_errors=True)
        self.assertTrue(any("adapter_error must be 0" in e for e in errs), errs)
        self.assertEqual(
            baseline["buckets"]["adapter_error_by_reason"]["spark.bridge.unsupported-native-collections"],
            1,
        )


class TestDualManifests(unittest.TestCase):
    def test_valid_dual_manifest_pair_passes(self):
        host, target = _make_valid_dual_manifests()
        self.assertEqual(m7.validate_dual_manifest_pair(host, target), [])

    def test_missing_required_fields_rejected(self):
        host, target = _make_valid_dual_manifests()
        bad_host = copy.deepcopy(host)
        del bad_host["aa2r_recovery_snapshot"]
        self.assertTrue(m7.validate_host_manifest(bad_host))

        bad_target = copy.deepcopy(target)
        bad_target["runtime_archives"] = bad_target["runtime_archives"][:-1]
        errs = m7.validate_target_manifest(bad_target)
        self.assertTrue(any("missing required runtime archive roles" in e for e in errs), errs)

    def test_cross_target_mixing_rejected(self):
        host, target = _make_valid_dual_manifests()

        # 1. x86_64 archive mixed into aarch64 target manifest
        bad_arch = copy.deepcopy(target)
        bad_arch["runtime_archives"][0]["elf_machine"] = "EM_X86_64"
        bad_arch["runtime_archives"][0]["target_triple"] = "x86_64-unknown-linux-gnu"
        errs = m7.validate_dual_manifest_pair(host, bad_arch)
        self.assertTrue(any("cross-target mixing" in e for e in errs), errs)

        # 2. Win64 ABI mixed into Linux ARM64 target manifest
        bad_abi = copy.deepcopy(target)
        bad_abi["target"]["abi"] = "Win64"
        errs = m7.validate_dual_manifest_pair(host, bad_abi)
        self.assertTrue(any("target.abi" in e for e in errs), errs)

        # 3. Dynamic PT_INTERP violates static ELF64 policy
        bad_elf = copy.deepcopy(target)
        bad_elf["elf_policy"]["pt_interp"] = "/lib/ld-linux-aarch64.so.1"
        errs = m7.validate_target_manifest(bad_elf)
        self.assertTrue(any("pt_interp" in e for e in errs), errs)

        # 4. Cargo.lock mismatch between host and target
        bad_lock = copy.deepcopy(target)
        bad_lock["host_manifest_ref"]["cargo_lock_sha256"] = _hex("0")
        errs = m7.validate_dual_manifest_pair(host, bad_lock)
        self.assertTrue(any("Cargo.lock drift" in e for e in errs), errs)

        # 5. Host/target separation violation
        mixed_host = copy.deepcopy(host)
        mixed_host["runtime_archives"] = []
        errs = m7.validate_host_manifest(mixed_host)
        self.assertTrue(any("must not embed target-only" in e for e in errs), errs)


class TestM7ModuleGuard(unittest.TestCase):
    def test_clean_m7_roots_and_comment_mentions_pass(self):
        dep = _load_dep_module()
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "aav").mkdir()
            (root / "aa2r").mkdir()
            (root / "aav/vm.at").write_text(
                '// Never call ace_av::run or ace_core::source::parser\n'
                'pub fn step() int { let note = "ace_a2x_rust"; return 42 }\n',
                encoding="utf-8",
            )
            (root / "aa2r/emit.at").write_text(
                '/* no ace_a2x_rust fallback */\npub fn emit() Str { return "fn main() {}" }\n',
                encoding="utf-8",
            )
            violations, facts = dep.check_m7_roots(root)
            self.assertEqual(violations, [])
            self.assertEqual(facts["roots"]["aav"]["at_files"], 1)
            self.assertEqual(facts["roots"]["aa2r"]["at_files"], 1)
            self.assertEqual(facts["roots"]["aav"]["forbidden_references"], 0)
            self.assertEqual(facts["roots"]["aa2r"]["forbidden_references"], 0)

    def test_forbidden_race_fallback_in_aav_and_aa2r_rejected(self):
        dep = _load_dep_module()
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "aav").mkdir()
            (root / "aa2r").mkdir()
            (root / "aav/bad_vm.at").write_text(
                "pub fn bad() int {\n    return ace_av::run(0)\n}\n",
                encoding="utf-8",
            )
            (root / "aa2r/bad_emit.at").write_text(
                "pub fn bad() int {\n    let x = ace_core::source::parser()\n    return ace_a2x_rust(x)\n}\n",
                encoding="utf-8",
            )
            violations, facts = dep.check_m7_roots(root)
            self.assertEqual(len(violations), 3, violations)
            self.assertEqual({v["kind"] for v in violations}, {"m7.race-fallback"})
            self.assertEqual({v["end"] for v in violations}, {"race-av-run", "race-parser", "race-a2x-rust"})
            self.assertEqual(facts["roots"]["aav"]["forbidden_references"], 1)
            self.assertEqual(facts["roots"]["aa2r"]["forbidden_references"], 2)


class TestLiveInventoryAndArtifacts(unittest.TestCase):
    def test_live_inventory_doc_valid_and_tamper_rejected(self):
        inv_path = REPO_ROOT / "docs/guides/m7-bootstrap-inventory.md"
        self.assertTrue(inv_path.is_file(), f"missing {inv_path}")
        text = inv_path.read_text(encoding="utf-8")
        res = m7.validate_inventory_doc(text)
        self.assertTrue(res["valid"], f"inventory validation failed: {res['errors']}")

        tampered = text.replace("m7.target-manifest/1", "m7.removed/0")
        res_bad = m7.validate_inventory_doc(tampered)
        self.assertFalse(res_bad["valid"])
        self.assertTrue(any("m7.target-manifest/1" in e for e in res_bad["errors"]))

    def test_optional_live_run_artifacts_valid(self):
        run_dir = m7.default_artifacts_root() / "run"
        host_p = run_dir / "host-manifest.json"
        target_p = run_dir / "target-manifest.json"
        if host_p.is_file() and target_p.is_file():
            host = json.loads(host_p.read_text(encoding="utf-8"))
            target = json.loads(target_p.read_text(encoding="utf-8"))
            self.assertEqual(m7.validate_dual_manifest_pair(host, target), [])

        cl_p = run_dir / "spark-cl-baseline.json"
        if cl_p.is_file():
            baseline = json.loads(cl_p.read_text(encoding="utf-8"))
            rows_p = Path(baseline["rows_jsonl_path"])
            rows = (
                [json.loads(line) for line in rows_p.read_text(encoding="utf-8").splitlines() if line.strip()]
                if rows_p.is_file()
                else None
            )
            self.assertEqual(m7.validate_cl_baseline(baseline, rows=rows, expected_required=752), [])


def main() -> int:
    started = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - started
    print(f"test_m7_baseline_audit wall={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: exceeded {WALL_LIMIT_SECONDS:.3f}s wall limit ({elapsed:.3f}s)", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
