#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO implicit builds) for PLAN-1507 (M8 A1):
  - Live `--freeze-baseline` cross-repo capture & honest gap counts;
  - Clean AACE candidate closure audit positive controls;
  - All 5 injected negative controls (plus symlink, Rust generator CLI, policy tampers):
      1. Injected handwritten syntax file (`syntax_parse.at`) & `use app.syntax_lexer` import;
      2. Injected `ace-frontend-autoparser` bridge edge (source, Cargo.toml, cargo metadata, manifest);
      3. Injected `auto-lang-ace-host/src/project.rs` / `auto_lang_ace_host::project` edge;
      4. Shared RACE/AACE cache namespace collision & missing cache isolation axes;
      5. Three-path recovery digest mismatch, missing path, non-independent seed, or missing replay;
  - `aace-module-dependencies.py --check-m8-isolation` positive & injected negative controls;
  - Live `docs/guides/m8-candidate-inventory.md` & `$P/m8-a1/baseline.json` consistency verification.
"""

from __future__ import annotations

import copy
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from time import monotonic
import unittest

SCRIPT_DIR = Path(__file__).resolve().parent
REPO_ROOT = SCRIPT_DIR.parent
if str(SCRIPT_DIR) not in sys.path:
    sys.path.insert(0, str(SCRIPT_DIR))

import m8_isolation_audit as m8  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _load_aace_deps_module():
    spec = importlib.util.spec_from_file_location(
        "aace_module_dependencies", SCRIPT_DIR / "aace-module-dependencies.py"
    )
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


DEPS = _load_aace_deps_module()


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_valid_cache_isolation() -> dict:
    return {
        "ace_impl": "auto",
        "frontend_identity": "generated-auto-av@9387ff8745",
        "target_triple": m8.TARGET_TRIPLE,
        "shared_with_race": False,
        "cache_namespace": "cache/aace/aarch64-unknown-linux-gnu/generated-auto-av",
        "race_cache_namespace": "cache/race/aarch64-unknown-linux-gnu/race-default",
        "cache_key": "aace:aarch64-unknown-linux-gnu:generated-auto-av:01234567",
        "race_cache_key": "race:aarch64-unknown-linux-gnu:race-default:89abcdef",
        "cache_entries": [
            {
                "ace_impl": "auto",
                "frontend_identity": "generated-auto-av@9387ff8745",
                "target_triple": m8.TARGET_TRIPLE,
                "namespace": "cache/aace/aarch64-unknown-linux-gnu/generated-auto-av/pkg-demo",
            }
        ],
    }


def _make_valid_candidate_manifest() -> dict:
    return {
        "schema": m8.CANDIDATE_MANIFEST_SCHEMA,
        "generated_at_utc": "2026-12-27T07:30:00Z",
        "target_triple": m8.TARGET_TRIPLE,
        "candidate_digest": _hex("a"),
        "isolation_passed": True,
        "policy": {
            "default_product_impl": "RACE",
            "aace_activation": "explicit-opt-in",
            "aace_dev_readonly": True,
            "handwritten_sources_preserved_on_disk": True,
        },
        "source_baseline": {
            "auto_lang_commit": _hex("1", 40),
            "auto_lang_cargo_lock_sha256": _hex("2"),
            "auto_parser_commit": _hex("3", 40),
            "auto_parser_cargo_lock_sha256": _hex("4"),
        },
        "components": {
            "aac": {"files_count": 78, "sha256": _hex("5")},
            "aav": {"files_count": 7, "sha256": _hex("6")},
            "aa2r": {"files_count": 5, "sha256": _hex("7")},
            "auto_parser_auto": {"files_count": 10, "sha256": _hex("8")},
            "generated_frontend": {"files_count": 5, "sha256": _hex("9")},
        },
        "retained_native_services": [
            {"service_id": "SVC-05", "crates": ["ace-aac-bridge"]},
            {"service_id": "SVC-06", "crates": ["ace-native", "ld.lld"]},
            {"service_id": "SVC-09", "crates": ["auto-host-runtime", "auto-diagnostics"]},
            {"service_id": "SVC-11", "crates": ["a2r-std", "auto-host-runtime"]},
        ],
        "excluded_retirement_targets": {
            cat: {"count": 0, "isolated": True} for cat in m8.RETIREMENT_CATEGORIES
        },
        "dependencies": ["auto-host-runtime", "ace-native", "ace-aac-bridge", "a2r-std"],
        "cache_isolation": _make_valid_cache_isolation(),
    }


def _make_replay_receipts(tag: str) -> dict:
    return {
        "product": {"passed": True, "cases_passed": 12, "sha256": m8.sha256_bytes(f"prod-{tag}".encode())},
        "memory_safety_1338": {"passed": True, "cases_passed": 21, "sha256": m8.sha256_bytes(f"1338-{tag}".encode())},
        "amp_persistence": {"passed": True, "cases_passed": 83, "sha256": m8.sha256_bytes(f"amp-{tag}".encode())},
    }


def _make_valid_three_path_recovery() -> dict:
    target_digest = _hex("e")
    return {
        "schema": m8.THREE_PATH_RECOVERY_SCHEMA,
        "generated_at_utc": "2026-12-27T07:30:00Z",
        "target_triple": m8.TARGET_TRIPLE,
        "default_product_impl": "RACE",
        "target_candidate_digest": target_digest,
        "paths": {
            "previous_ace": {
                "isolated_env": True,
                "cache_cleared": True,
                "seed_kind": "verified-gen-n-minus-1-static-elf64",
                "seed_digest": _hex("1"),
                "gen2_eq_gen3_zero_diff": True,
                "stages": [
                    {"name": "compile-auto-parser-auto", "status": "pass"},
                    {"name": "gen2-eq-gen3-fixed-point", "status": "pass"},
                ],
                "produced_candidate_digest": target_digest,
                "replay_receipts": _make_replay_receipts("p1"),
            },
            "aa2r_zero_seed_rust_snapshot": {
                "isolated_env": True,
                "cache_cleared": True,
                "seed_kind": "aa2r-offline-rust-snapshot-zero-auto",
                "seed_digest": _hex("2"),
                "zero_auto_binaries": True,
                "zero_handwritten_race": True,
                "stages": [
                    {"name": "cargo-offline-locked-release", "status": "pass"},
                    {"name": "regenerate-5-modules", "status": "pass"},
                ],
                "produced_candidate_digest": target_digest,
                "replay_receipts": _make_replay_receipts("p2"),
            },
            "frozen_compatible_race": {
                "isolated_env": True,
                "cache_cleared": True,
                "seed_kind": "frozen-v06-m7-compatible-race-source",
                "seed_digest": _hex("3"),
                "frozen_race_baseline_commit": "ec0e41fe152cca8fbc3209c75c796025e41bdeee",
                "stages": [
                    {"name": "build-historical-aace", "status": "pass"},
                    {"name": "promote-to-target-m8", "status": "pass"},
                ],
                "produced_candidate_digest": target_digest,
                "replay_receipts": _make_replay_receipts("p3"),
            },
        },
    }


def _create_clean_closure_dir(root: Path) -> Path:
    closure = root / "clean-aace-candidate"
    (closure / "frontend").mkdir(parents=True)
    (closure / "aac").mkdir(parents=True)
    (closure / "aav").mkdir(parents=True)
    (closure / "aa2r").mkdir(parents=True)
    (closure / "host").mkdir(parents=True)

    # Pure generated frontend + pure Auto components (note comment mentions are ignored)
    (closure / "frontend/aace_gen_ast.at").write_text(
        "// Generated by auto-parser-auto (replaces syntax_frontend.at)\n"
        "use app.aace_gen_kinds.NodeKind\n"
        "pub fn parse_unit() int { return 0 }\n",
        encoding="utf-8",
    )
    (closure / "aac/semantic_frontend.at").write_text(
        "use app.aace_gen_ast.parse_unit\n"
        "pub fn frontend_id() Str { return \"generated-auto-av\" }\n",
        encoding="utf-8",
    )
    (closure / "aav/vm.at").write_text(
        "pub fn run_abc() int { return 42 }\n",
        encoding="utf-8",
    )
    (closure / "aa2r/emit.at").write_text(
        "pub fn emit_rust() Str { return \"fn main() {}\" }\n",
        encoding="utf-8",
    )
    (closure / "host/Cargo.toml").write_text(
        "[package]\nname = \"aace-clean-host\"\nversion = \"0.1.0\"\n\n"
        "[dependencies]\nauto-host-runtime = { path = \"../auto-host-runtime\" }\n"
        "ace-native = { path = \"../ace-native\" }\n",
        encoding="utf-8",
    )
    (closure / "host/main.rs").write_text(
        "// Neutral host driver: zero ace-frontend-autoparser, zero project.rs\n"
        "fn main() { let _ = \"generated-auto-av\"; }\n",
        encoding="utf-8",
    )
    m8.write_json(closure / "cache-key.json", _make_valid_cache_isolation())
    return closure


class TestBaselineFreezeAndInventory(unittest.TestCase):
    def test_freeze_baseline_live_measurements_real(self):
        with tempfile.TemporaryDirectory() as td:
            out_dir = Path(td)
            baseline = m8.freeze_baseline(REPO_ROOT, out_dir)
            self.assertTrue((out_dir / "baseline.json").is_file())
            self.assertEqual(baseline["schema"], m8.BASELINE_SCHEMA)
            self.assertEqual(baseline["policy"]["default_product_impl"], "RACE")
            self.assertTrue(baseline["policy"]["handwritten_sources_preserved_on_disk"])

            # Verify all 5 repos were inspected (at least auto-lang and auto-parser must be available)
            al = baseline["repos"]["auto-lang"]
            self.assertTrue(al["available"])
            self.assertTrue(m8.HEX40_RE.match(al["head_commit"]))
            self.assertTrue(m8.HEX64_RE.match(al["cargo_lock_sha256"]))
            ap = baseline["repos"]["auto-parser"]
            self.assertTrue(ap["available"])
            self.assertTrue(ap["readonly"])
            self.assertTrue(m8.HEX40_RE.match(ap["head_commit"]))

            # Components real counts
            self.assertEqual(baseline["components"]["aac"]["files_count"], 83)
            self.assertEqual(baseline["components"]["aav"]["files_count"], 7)
            self.assertEqual(baseline["components"]["aa2r"]["files_count"], 5)
            self.assertEqual(baseline["components"]["auto_parser_auto_plan022"]["files_count"], 10)
            self.assertGreaterEqual(baseline["components"]["auto_parser_auto_plan022"]["lines_total"], 7033)

            # Handwritten files preserved on disk (5/5)
            hw = baseline["handwritten_syntax_on_disk"]
            self.assertTrue(hw["all_present"])
            self.assertEqual(hw["files_count"], 5)

            # Honest current gaps (PLAN-1508 closed gen1_modules & gen1_compile_modules handwritten refs)
            gaps = baseline["starting_gaps"]
            self.assertEqual(gaps["gen1_handwritten_refs"]["gen1_modules"]["retired_handwritten_syntax_count"], 0)
            self.assertFalse(gaps["gen1_handwritten_refs"]["gen1_compile_modules"]["calls_handwritten_semantic_modules"])
            self.assertGreater(gaps["ace_frontend_autoparser_refs"]["matches_total"], 0)
            self.assertTrue(gaps["ace_host_project_rs"]["present"])
            self.assertGreater(gaps["ace_host_project_rs"]["workspace_refs"]["matches_total"], 0)
            self.assertEqual(gaps["neutral_facade_cleanliness"]["autoparser_bridge_refs"], 0)
            self.assertEqual(gaps["neutral_facade_cleanliness"]["ace_host_project_refs"], 0)

    def test_live_inventory_doc_matches_baseline_and_rejects_tamper(self):
        inv_path = REPO_ROOT / "docs/guides/m8-candidate-inventory.md"
        baseline = m8.freeze_baseline(REPO_ROOT, None)
        violations = m8.validate_inventory_doc(inv_path, baseline)
        self.assertEqual(violations, [], f"inventory doc violations: {violations}")

        # Negative control: strip a mandatory token from a copy -> rejected
        with tempfile.TemporaryDirectory() as td:
            tampered = Path(td) / "m8-candidate-inventory.md"
            text = inv_path.read_text(encoding="utf-8").replace("m8.three-path-recovery/1", "tampered")
            tampered.write_text(text, encoding="utf-8")
            bad = m8.validate_inventory_doc(tampered, baseline)
            self.assertTrue(any(v["code"] == "M8_INVENTORY_MISSING_TOKEN" for v in bad))


class TestCleanClosureAndFiveNegativeControls(unittest.TestCase):
    def test_positive_clean_closure_and_manifest_pass(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            manifest_path = root / "candidate.json"
            m8.write_json(manifest_path, _make_valid_candidate_manifest())
            report = m8.audit_clean_closure(closure, manifest_path, root / "out")
            self.assertTrue(report["passed"], f"unexpected violations: {report['violations']}")
            self.assertEqual(report["violations_count"], 0)
            self.assertEqual(report["stats"]["symlinks_found"], 0)
            self.assertTrue((root / "out/closure-audit.json").is_file())

    def test_neg1_injected_handwritten_syntax_file_and_import(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            # 1a. Inject syntax_parse.at file
            (closure / "aac/syntax_parse.at").write_text("pub fn legacy_parse() int { return 0 }\n", encoding="utf-8")
            # 1b. Inject `use app.syntax_lexer` import
            (closure / "aac/bad_import.at").write_text(
                "use app.syntax_lexer.lex_source\npub fn run() int { return 1 }\n", encoding="utf-8"
            )
            report = m8.audit_clean_closure(closure)
            self.assertFalse(report["passed"])
            codes = {v["code"] for v in report["violations"]}
            self.assertIn("M8_ISO_HANDWRITTEN_SYNTAX_FILE", codes)
            self.assertIn("M8_ISO_HANDWRITTEN_SYNTAX_IMPORT", codes)

    def test_neg2_injected_autoparser_bridge_edge(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            # Inject via Cargo.toml, Rust source, and cargo-metadata.json
            (closure / "host/Cargo.toml").write_text(
                "[package]\nname = \"bad\"\n[dependencies]\nace-frontend-autoparser = { path = \"../x\" }\n",
                encoding="utf-8",
            )
            (closure / "host/bridge.rs").write_text(
                "use ace_frontend_autoparser::PilotDispatch;\n", encoding="utf-8"
            )
            m8.write_json(closure / "cargo-metadata.json", {
                "packages": [
                    {"name": "aace-clean", "dependencies": [{"name": "ace-frontend-autoparser", "path": ""}]}
                ]
            })
            report = m8.audit_clean_closure(closure)
            self.assertFalse(report["passed"])
            codes = {v["code"] for v in report["violations"]}
            self.assertIn("M8_ISO_AUTOPARSER_BRIDGE", codes)
            # Also verify CLI returns non-zero
            proc = subprocess.run(
                [sys.executable, "-B", str(SCRIPT_DIR / "m8_isolation_audit.py"),
                 "--audit-closure", str(closure)],
                capture_output=True, text=True,
            )
            self.assertNotEqual(proc.returncode, 0)
            self.assertIn("M8_ISO_AUTOPARSER_BRIDGE", proc.stdout)

    def test_neg3_injected_rust_project_rs_edge(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            (closure / "host/caller.rs").write_text(
                "use auto_lang_ace_host::project::project_host;\n", encoding="utf-8"
            )
            manifest = _make_valid_candidate_manifest()
            manifest["dependencies"].append("crates/auto-lang-ace-host/src/project.rs")
            mpath = root / "manifest.json"
            m8.write_json(mpath, manifest)
            report = m8.audit_clean_closure(closure, mpath)
            self.assertFalse(report["passed"])
            codes = {v["code"] for v in report["violations"]}
            self.assertIn("M8_ISO_RUST_PROJECT_RS", codes)

    def test_neg4_shared_race_aace_cache_namespace_collision(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            # 4a. Overlapping cache_namespace with RACE
            bad_cache = _make_valid_cache_isolation()
            bad_cache["cache_namespace"] = bad_cache["race_cache_namespace"]
            m8.write_json(closure / "cache-key.json", bad_cache)
            report = m8.audit_clean_closure(closure)
            self.assertFalse(report["passed"])
            codes = {v["code"] for v in report["violations"]}
            self.assertIn("M8_ISO_CACHE_KEY_COLLISION", codes)

            # 4b. shared_with_race=True & ace_impl="rust" & missing frontend_identity
            bad_manifest = _make_valid_candidate_manifest()
            bad_manifest["cache_isolation"]["ace_impl"] = "rust"
            bad_manifest["cache_isolation"]["shared_with_race"] = True
            bad_manifest["cache_isolation"]["frontend_identity"] = ""
            mviol = m8.validate_candidate_manifest(bad_manifest)
            mcodes = {v["code"] for v in mviol}
            self.assertIn("M8_ISO_CACHE_KEY_COLLISION", mcodes)
            self.assertIn("M8_ISO_CACHE_KEY_INVALID", mcodes)

    def test_neg5_three_path_recovery_digest_mismatch_and_missing_path(self):
        # Positive control first
        good = _make_valid_three_path_recovery()
        self.assertEqual(m8.validate_three_path_recovery(good), [])

        # 5a. Digest mismatch on path 3 (frozen_compatible_race)
        mismatch = copy.deepcopy(good)
        mismatch["paths"]["frozen_compatible_race"]["produced_candidate_digest"] = _hex("f")
        v_mis = m8.validate_three_path_recovery(mismatch)
        self.assertTrue(any(v["code"] == "M8_RECOVERY_DIGEST_MISMATCH" for v in v_mis))

        # 5b. Missing path (drop aa2r_zero_seed_rust_snapshot)
        missing = copy.deepcopy(good)
        del missing["paths"]["aa2r_zero_seed_rust_snapshot"]
        v_miss = m8.validate_three_path_recovery(missing)
        self.assertTrue(any(v["code"] == "M8_RECOVERY_MISSING_PATH" for v in v_miss))

        # 5c. Missing replay receipt (drop memory_safety_1338)
        no_replay = copy.deepcopy(good)
        del no_replay["paths"]["previous_ace"]["replay_receipts"]["memory_safety_1338"]
        v_rep = m8.validate_three_path_recovery(no_replay)
        self.assertTrue(any(v["code"] == "M8_RECOVERY_MISSING_REPLAY" for v in v_rep))

        # 5d. Non-independent seed digest shared between two paths
        dup_seed = copy.deepcopy(good)
        dup_seed["paths"]["frozen_compatible_race"]["seed_digest"] = dup_seed["paths"]["previous_ace"]["seed_digest"]
        v_dup = m8.validate_three_path_recovery(dup_seed)
        self.assertTrue(any(v["code"] == "M8_RECOVERY_NON_INDEPENDENT_SEED" for v in v_dup))

    def test_additional_hygiene_symlink_rust_generator_and_policy_redlines(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            closure = _create_clean_closure_dir(root)
            # Symlink inside closure
            target_file = root / "outside.txt"
            target_file.write_text("x", encoding="utf-8")
            os.symlink(target_file, closure / "aac/link.at")
            # Rust generator CLI reference
            (closure / "host/gen.rs").write_text(
                "fn run() { let _ = auto_parser_cli::generate(); }\n", encoding="utf-8"
            )
            report = m8.audit_clean_closure(closure)
            codes = {v["code"] for v in report["violations"]}
            self.assertIn("M8_ISO_SYMLINK", codes)
            self.assertIn("M8_ISO_RUST_GENERATOR_CLI", codes)

        # Policy redline tamper: default_product_impl != RACE, handwritten deleted, retired SVC-04 listed
        bad_m = _make_valid_candidate_manifest()
        bad_m["policy"]["default_product_impl"] = "AACE"
        bad_m["policy"]["handwritten_sources_preserved_on_disk"] = False
        bad_m["retained_native_services"].append({"service_id": "SVC-04", "crates": ["ace-core"]})
        v = m8.validate_candidate_manifest(bad_m)
        vcodes = {item["code"] for item in v}
        self.assertIn("M8_MANIFEST_DEFAULT_IMPL_VIOLATION", vcodes)
        self.assertIn("M8_MANIFEST_HANDWRITTEN_DELETED", vcodes)
        self.assertIn("M8_ISO_UNWHITELISTED_SERVICE", vcodes)
        self.assertIn("M8_ISO_RACE_CORE_DEPENDENCY", vcodes)


class TestAaceModuleDependenciesM8Isolation(unittest.TestCase):
    def test_live_check_m8_isolation_passes(self):
        violations, facts = DEPS.check_m8_isolation(REPO_ROOT, cargo_graph=None)
        self.assertEqual(violations, [], f"unexpected M8 isolation violations: {violations}")
        self.assertGreater(facts["neutral_facade"]["rs_files"], 10)
        self.assertEqual(facts["neutral_facade"]["forbidden_references"], 0)
        self.assertEqual(facts["pure_auto_roots"]["aav"]["at_files"], 7)
        self.assertEqual(facts["pure_auto_roots"]["aa2r"]["at_files"], 5)
        self.assertGreaterEqual(facts["pure_auto_roots"]["generated-frontend"]["at_files"], 6)

    def test_injected_violations_in_neutral_facade_and_pure_auto_roots_rejected(self):
        with tempfile.TemporaryDirectory() as td:
            fake_repo = Path(td)
            (fake_repo / "crates/auto-host-runtime/src").mkdir(parents=True)
            (fake_repo / "aav").mkdir(parents=True)
            (fake_repo / "aa2r").mkdir(parents=True)
            (fake_repo / "tests/aac-syntax/fixtures/aace-frontend/aac").mkdir(parents=True)

            # Inject forbidden refs into neutral facade, aav, and generated frontend
            (fake_repo / "crates/auto-host-runtime/src/bad.rs").write_text(
                "use auto_lang_ace_host::project::ProjectHost;\n"
                "use ace_frontend_autoparser::Wave1Kinds;\n",
                encoding="utf-8",
            )
            (fake_repo / "aav/bad.at").write_text(
                "use app.syntax_lexer.lex\n",
                encoding="utf-8",
            )
            (fake_repo / "tests/aac-syntax/fixtures/aace-frontend/aac/syntax_parse.at").write_text(
                "pub fn bad() int { return 0 }\n",
                encoding="utf-8",
            )

            violations, facts = DEPS.check_m8_isolation(fake_repo, cargo_graph=None)
            self.assertGreaterEqual(len(violations), 4)
            ends = {v["end"] for v in violations}
            self.assertIn("auto-lang-ace-host::project", ends)
            self.assertIn("ace-frontend-autoparser", ends)
            self.assertIn("handwritten-syntax", ends)
            self.assertEqual(facts["violations_count"], len(violations))


class TestOptionalLiveArtifacts(unittest.TestCase):
    def test_live_plan1507_baseline_json_if_present(self):
        art_root = Path(os.environ.get("AUTO_PLAN_ARTIFACTS", str(Path.home() / "autostack/plan-artifacts/plan-1507")))
        bpath = art_root / "m8-a1/baseline.json"
        if not bpath.is_file():
            self.skipTest(f"{bpath} not generated yet")
        data = json.loads(bpath.read_text(encoding="utf-8"))
        self.assertEqual(data["schema"], m8.BASELINE_SCHEMA)
        inv_path = REPO_ROOT / "docs/guides/m8-candidate-inventory.md"
        self.assertEqual(m8.validate_inventory_doc(inv_path, data), [])


def main() -> int:
    started = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    runner = unittest.TextTestRunner(verbosity=2)
    result = runner.run(suite)
    wall = monotonic() - started
    print(f"test_m8_isolation_audit wall={wall:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if wall > WALL_LIMIT_SECONDS:
        print(f"ERROR: wall time {wall:.3f}s exceeded {WALL_LIMIT_SECONDS:.3f}s limit", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
