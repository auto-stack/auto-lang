"""Unit tests for M3.5 D1 fixed-group platform audit (PLAN-1393, V-01..V-06)."""
from __future__ import annotations

import importlib.util
import json
import os
from pathlib import Path
import shutil
import stat
import subprocess
import sys
import tempfile
import unittest

REPO_ROOT = Path(__file__).resolve().parent.parent.parent
AUDIT_SCRIPT = REPO_ROOT / "scripts/m35_group_audit.py"
CONFIG_PATH = REPO_ROOT / "scripts/test-groups.toml"
TOOLCHAINS_PATH = REPO_ROOT / "scripts/test-governance/toolchains.json"
FIXED_DRIVER = REPO_ROOT / "scripts/fixed-tests.py"


def _load_module(name: str, path: Path):
    spec = importlib.util.spec_from_file_location(name, path)
    assert spec is not None and spec.loader is not None
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


audit = _load_module("m35_group_audit_under_test", AUDIT_SCRIPT)
fixed = _load_module("fixed_tests_ref", FIXED_DRIVER)


def _fake_rev(ch: str = "a") -> str:
    return ch * 40


class M35GroupAuditTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls) -> None:
        cls.doc = audit.audit_repository(
            repo_root=REPO_ROOT,
            config_path=CONFIG_PATH,
            toolchains_path=TOOLCHAINS_PATH,
            no_git=True,
            run_driver_crosscheck=True,
        )
        cls.stable = cls.doc["stable"]
        cls.groups = {g["name"]: g for g in cls.stable["groups"]}

    # --- V-01: Config denominator, uniqueness, and alias expansion ---
    def test_v01_denominator_and_alias_expansion(self) -> None:
        drv_val, drv_groups = fixed.configuration()
        expected_names = sorted(drv_groups.keys())
        actual_names = [g["name"] for g in self.stable["groups"]]

        # Strictly sorted, unique, exact match to TOML native groups.
        self.assertEqual(actual_names, expected_names)
        self.assertEqual(self.stable["denominator"]["group_count"], len(expected_names))

        # Aliases must NOT occupy denominator.
        for alias in ("all", "ace", "default"):
            self.assertNotIn(alias, self.groups)
            self.assertIn(alias, self.stable["entries"]["aliases_excluded_from_denominator"])

        # Default Linux vs Windows (daily-core appended on Windows).
        drv_default_linux = audit.expand_select([], drv_val, drv_groups, is_windows=False)
        drv_default_win = audit.expand_select([], drv_val, drv_groups, is_windows=True)
        self.assertEqual(self.stable["entries"]["default_linux"], drv_default_linux)
        self.assertEqual(self.stable["entries"]["default_windows"], drv_default_win)
        self.assertEqual(
            self.stable["entries"]["driver_select_diff"]["windows_only_appended_to_default"],
            ["daily-core"],
        )

        # sets.ace and all expansion match fixed-tests.py::select().
        self.assertEqual(
            self.stable["entries"]["sets"]["ace"],
            [g["name"] for g in fixed.select(["ace"], drv_val, drv_groups)],
        )
        self.assertEqual(
            self.stable["entries"]["all_expanded"],
            [g["name"] for g in fixed.select(["all"], drv_val, drv_groups)],
        )
        self.assertNotIn("daily", self.stable["entries"]["all_expanded"])
        self.assertTrue(self.doc["observation"]["driver_crosscheck"]["checked"])
        self.assertTrue(self.doc["observation"]["driver_crosscheck"]["denominator_match"])

        # Runner totals sum to denominator.
        self.assertEqual(
            sum(self.stable["denominator"]["by_runner"].values()),
            self.stable["denominator"]["group_count"],
        )
        self.assertEqual(
            sum(self.stable["denominator"]["by_domain"].values()),
            self.stable["denominator"]["group_count"],
        )

    # --- V-02: Mixed restrictions, platform-exclusive sources, missing tool source ---
    def test_v02_mixed_exclusive_and_missing_tool_source(self) -> None:
        # Static mode alone must NEVER claim live_verified_same_rev.
        for g in self.stable["groups"]:
            self.assertNotEqual(g["platform"]["classification"], "live_verified_same_rev")

        # ace-semantics retains only the 1 Windows/pre-filter-history item in
        # crates/semantics-store/tests/cases/sema_boundary_audit.rs after PLAN-1394
        # removed the obsolete file-level #![cfg(windows)] gates.
        sem = self.groups["ace-semantics"]
        self.assertEqual(sem["platform"]["static_classification"], "mixed_split_required")
        win_cfg_items = [
            r
            for r in sem["platform"]["restrictions"]
            if r["category"] == "cfg_windows_item"
            and r["source_relpath"] == "crates/semantics-store/tests/cases/sema_boundary_audit.rs"
        ]
        self.assertEqual(len(win_cfg_items), 1)
        win_cfg_files_sem = [
            r
            for r in sem["platform"]["restrictions"]
            if r["category"] == "cfg_windows_file"
            and "semantics-store" in r["source_relpath"]
        ]
        self.assertEqual(win_cfg_files_sem, [])

        # Verify recursive #[path = "cases/..."] cfg_windows_file detection remains
        # active on autotests=false crates that genuinely carry Windows-only files.
        a2r_win_cfg_files = {
            r["source_relpath"]
            for r in self.groups["ace-spark-a2r"]["platform"]["restrictions"]
            if r["category"] == "cfg_windows_file"
        }
        self.assertTrue(
            any("tests/cases/" in p for p in a2r_win_cfg_files),
            f"expected recursive tests/cases/ cfg_windows_file detection, got {a2r_win_cfg_files}",
        )

        # ace-syntax keeps cfg!(windows) inside excluded mod performance without misclassifying.
        syn = self.groups["ace-syntax"]
        self.assertEqual(syn["platform"]["static_classification"], "candidate_runnable")
        self.assertTrue(
            any("syntax_budget.rs" in m["source_relpath"] for m in syn["ignore_and_filter_conditions"]["excluded_perf_markers"])
        )

        # Explicit platform exclusives cite real sources.
        self.assertEqual(self.groups["ace-linux"]["platform"]["exclusive_platform"], "linux-x86_64-aunix")
        for spark_grp in ("ace-spark-av", "ace-spark-a2r", "ace-spark-stdlib", "ace-spark-platform-io"):
            self.assertEqual(self.groups[spark_grp]["platform"]["exclusive_platform"], "linux-aarch64-spark")
            self.assertTrue(self.groups[spark_grp]["platform"]["restrictions"])

        for win_grp in ("ace-aac-bridge", "ace-aac-syntax", "ace-aac-gen1", "case-aac-gen1-language-parity", "infra-meter"):
            self.assertEqual(self.groups[win_grp]["platform"]["exclusive_platform"], "windows-x64-msvc")
            self.assertTrue(self.groups[win_grp]["platform"]["restrictions"])

        # Missing tool source in a copied toolchains.json turns affected group into unknown.
        with tempfile.TemporaryDirectory() as tmp:
            tc_copy = Path(tmp) / "toolchains.json"
            tc_doc = json.loads(TOOLCHAINS_PATH.read_text(encoding="utf-8"))
            del tc_doc["tools"]["text-runtime"]
            tc_copy.write_text(json.dumps(tc_doc), encoding="utf-8")
            mutated = audit.audit_repository(
                repo_root=REPO_ROOT,
                config_path=CONFIG_PATH,
                toolchains_path=tc_copy,
                no_git=True,
                run_driver_crosscheck=False,
            )
            mut_groups = {g["name"]: g for g in mutated["stable"]["groups"]}
            dc = mut_groups["daily-core"]
            self.assertTrue(dc["missing_tool_source"])
            self.assertEqual(dc["platform"]["classification"], "unknown")
            self.assertTrue(dc["platform"]["unknown_gaps"])
            self.assertNotEqual(dc["platform"]["classification"], "candidate_runnable")

    # --- V-03: Validation rejections, overwrite protection, determinism, zero-cargo proof ---
    def test_v03_validation_errors_and_dropped_group(self) -> None:
        base_toml = """schema = 1
default = ["g1"]

[[group]]
name = "g1"
title = "one"
runner = "python"
workspace = "."
args = []
expression = "all()"
tools = []
domain = "legacy"
file = "scripts/tests/test_case_pilot_cli.py"
"""
        cases = {
            "duplicate_group": base_toml + """
[[group]]
name = "g1"
title = "dup"
runner = "python"
workspace = "."
args = []
expression = "all()"
tools = []
domain = "legacy"
file = "scripts/tests/test_case_pilot_cli.py"
""",
            "illegal_runner": base_toml.replace('runner = "python"', 'runner = "cargo-raw"'),
            "escaping_workspace": base_toml.replace('workspace = "."', 'workspace = "../../outside"'),
            "absolute_workspace": base_toml.replace('workspace = "."', 'workspace = "/tmp"'),
        }
        with tempfile.TemporaryDirectory() as tmp:
            for label, content in cases.items():
                with self.subTest(label=label):
                    cfg = Path(tmp) / f"{label}.toml"
                    cfg.write_text(content, encoding="utf-8")
                    with self.assertRaises(audit.AuditError):
                        audit.load_and_validate_config(cfg, REPO_ROOT)

        # Dropped group completeness guard.
        with self.assertRaises(audit.AuditError):
            audit.validate_denominator_completeness(["a", "b"], ["a"])

    def test_v03_determinism_no_overwrite_and_no_cargo_spawn(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            # Install poison binaries so any cargo/nextest/auto-case invocation fails loudly.
            bin_dir = tmp_path / "poison-bin"
            bin_dir.mkdir()
            for tool in ("cargo", "cargo-nextest", "auto-case"):
                p = bin_dir / tool
                p.write_text("#!/bin/sh\necho POISON_CALLED >&2\nexit 99\n", encoding="utf-8")
                p.chmod(p.stat().st_mode | stat.S_IEXEC)

            env = dict(os.environ)
            env["PATH"] = str(bin_dir) + os.pathsep + env.get("PATH", "")

            out1 = tmp_path / "inv1.json"
            out2 = tmp_path / "inv2.json"
            for out in (out1, out2):
                proc = subprocess.run(
                    [sys.executable, "-B", str(AUDIT_SCRIPT), "--out", str(out), "--no-git"],
                    cwd=REPO_ROOT, env=env, capture_output=True, text=True, check=False,
                )
                self.assertEqual(proc.returncode, 0, msg=proc.stderr)
                self.assertNotIn("POISON_CALLED", proc.stderr)

            d1 = json.loads(out1.read_text(encoding="utf-8"))
            d2 = json.loads(out2.read_text(encoding="utf-8"))
            self.assertEqual(d1["stable"], d2["stable"])
            self.assertEqual(d1["stable"]["stable_sha256"], d2["stable"]["stable_sha256"])

            # Refuse overwriting existing --out file (exit 2, content untouched).
            before_bytes = out1.read_bytes()
            overwrite = subprocess.run(
                [sys.executable, "-B", str(AUDIT_SCRIPT), "--out", str(out1), "--no-git"],
                cwd=REPO_ROOT, env=env, capture_output=True, text=True, check=False,
            )
            self.assertEqual(overwrite.returncode, 2)
            self.assertEqual(out1.read_bytes(), before_bytes)

    # --- V-04: Live receipt ingestion & false-green rejections ---
    def test_v04_receipt_ingestion_and_false_green_controls(self) -> None:
        cfg_sha = self.stable["config_sha256"]
        rev = _fake_rev("b")

        def make_spark_wrapper(
            *,
            results,
            gate_passed=True,
            receipt_rev=rev,
            receipt_cfg=cfg_sha,
            host=None,
        ):
            return {
                "schema": "m35-audit-receipt/1",
                "revision": receipt_rev,
                "host": host or {"system": "Linux", "machine": "aarch64", "rustc_host": "aarch64-unknown-linux-gnu"},
                "run_result": {
                    "schema": "fixed-test-run/1",
                    "config_sha256": receipt_cfg,
                    "gate_passed": gate_passed,
                    "results": results,
                },
            }

        with tempfile.TemporaryDirectory() as tmp:
            td = Path(tmp)
            # Valid Spark live receipt covering ace-syntax and ace-spark-av.
            good_spark = td / "good_spark.json"
            good_spark.write_text(json.dumps(make_spark_wrapper(results=[
                {"groups": ["ace-syntax"], "outcome": "PASS", "executed": 175},
                {"groups": ["ace-spark-av"], "outcome": "PASS", "executed": 4},
            ])), encoding="utf-8")

            # Valid D0 Windows receipt covering ace-syntax.
            good_win = td / "good_win.json"
            good_win.write_text(json.dumps({
                "schema": "m35-win-result/1",
                "request_id": "PLAN-1393-win-01",
                "request_sha256": "1" * 64,
                "revision": rev,
                "config_sha256": cfg_sha,
                "host": {"os": "Windows", "arch": "x86_64", "rustc_host": "x86_64-pc-windows-msvc"},
                "target": "x86_64-pc-windows-msvc",
                "groups": ["ace-syntax"],
                "counts": {"ace-syntax": {"executed": 175, "passed": 175, "failed": 0}},
                "status": "PASS",
                "exit_code": 0,
                "evidence_sha256": "2" * 64,
            }), encoding="utf-8")

            # False-green / invalid receipts.
            bad_files = {
                "select_only": {
                    "schema": "fixed-test-run/1",
                    "selected_groups": ["ace-syntax"],
                    "config_sha256": cfg_sha,
                    "invocations": [],
                    "results": [],
                    "gate_passed": False,
                },
                "zero_executed": make_spark_wrapper(
                    results=[{"groups": ["ace-syntax"], "outcome": "PASS", "executed": 0}]
                ),
                "not_applicable": make_spark_wrapper(
                    results=[{"groups": ["ace-syntax"], "outcome": "NOT_APPLICABLE", "executed": 0}]
                ),
                "discovered_only": make_spark_wrapper(
                    results=[{"groups": ["ace-syntax"], "outcome": "DISCOVERED", "executed": 0}],
                    gate_passed=False,
                ),
                "wrong_revision": make_spark_wrapper(
                    results=[{"groups": ["ace-syntax"], "outcome": "PASS", "executed": 175}],
                    receipt_rev=_fake_rev("c"),
                ),
                "wrong_config_sha": make_spark_wrapper(
                    results=[{"groups": ["ace-syntax"], "outcome": "PASS", "executed": 175}],
                    receipt_cfg="f" * 64,
                ),
                "host_mismatch_win_for_spark_group": make_spark_wrapper(
                    results=[{"groups": ["ace-spark-av"], "outcome": "PASS", "executed": 4}],
                    host={"system": "Windows", "machine": "AMD64", "rustc_host": "x86_64-pc-windows-msvc"},
                ),
                "win_blocked": {
                    "schema": "m35-win-result/1",
                    "request_id": "PLAN-1393-win-02",
                    "request_sha256": "1" * 64,
                    "revision": rev,
                    "host": {"os": "Windows", "arch": "x86_64"},
                    "target": "x86_64-pc-windows-msvc",
                    "groups": ["ace-syntax"],
                    "counts": {"ace-syntax": {"executed": 0, "failed": 0}},
                    "status": "BLOCKED",
                    "exit_code": None,
                    "evidence_sha256": "2" * 64,
                },
            }
            bad_paths = []
            for label, payload in bad_files.items():
                p = td / f"{label}.json"
                p.write_text(json.dumps(payload), encoding="utf-8")
                bad_paths.append(p)

            # 1) Bad receipts alone MUST NOT upgrade anything.
            rec_map_bad = {g["name"]: json.loads(json.dumps(g)) for g in self.stable["groups"]}
            acc_b, rej_b = audit.ingest_receipts(bad_paths, rec_map_bad, cfg_sha, rev)
            self.assertEqual(acc_b, [])
            self.assertEqual(len(rej_b), len(bad_paths))
            self.assertEqual(rec_map_bad["ace-syntax"]["platform"]["classification"], "candidate_runnable")
            self.assertEqual(rec_map_bad["ace-syntax"]["live_verification"]["spark"]["status"], "not_run")
            self.assertEqual(rec_map_bad["ace-syntax"]["live_verification"]["windows"]["status"], "not_run")

            # 2) Valid Spark + valid Windows receipts upgrade accurately.
            rec_map_ok = {g["name"]: json.loads(json.dumps(g)) for g in self.stable["groups"]}
            acc_g, rej_g = audit.ingest_receipts([good_spark, good_win], rec_map_ok, cfg_sha, rev)
            self.assertEqual(len(acc_g), 2)
            self.assertEqual(rej_g, [])
            self.assertEqual(rec_map_ok["ace-syntax"]["platform"]["classification"], "live_verified_same_rev")
            self.assertEqual(rec_map_ok["ace-syntax"]["platform"]["evidence_level"], "live_verified_both")
            self.assertEqual(rec_map_ok["ace-spark-av"]["platform"]["evidence_level"], "live_verified_spark")
            # Spark-exclusive static boundary is preserved even after live pass.
            self.assertEqual(rec_map_ok["ace-spark-av"]["platform"]["static_classification"], "platform_exclusive")

    # --- V-05: D2/D3/D6 priority slices ---
    def test_v05_priority_slices(self) -> None:
        slices = self.stable["slices"]
        self.assertEqual(slices["d2"]["group_count"], 9)
        self.assertEqual(
            [g["name"] for g in slices["d2"]["groups"]],
            list(audit.D2_SLICE_GROUPS),
        )
        self.assertEqual(slices["d3"]["group_count"], 7)
        d3_by_name = {g["name"]: g for g in slices["d3"]["groups"]}
        self.assertFalse(d3_by_name["ace-aac"]["requires_windows_prebuilt_artifacts"])
        self.assertTrue(d3_by_name["ace-aac-syntax"]["requires_windows_prebuilt_artifacts"])
        self.assertTrue(d3_by_name["ace-aac-gen1"]["requires_windows_prebuilt_artifacts"])
        self.assertTrue(d3_by_name["case-aac-gen1-language-parity"]["requires_windows_prebuilt_artifacts"])
        self.assertTrue(d3_by_name["ace-aac-syntax"]["actual_tests_present_on_spark_linux"])

        d6 = slices["d6"]
        self.assertTrue(d6["advisory_only_not_execution_permit"])
        self.assertEqual(d6["recommended_minimal_groups"], ["ace-syntax"])
        self.assertTrue(d6["candidates"][0]["is_raw_group"])
        self.assertFalse(d6["candidates"][0]["is_aggregate_alias"])
        self.assertIn("all", d6["aggregate_aliases_excluded"])
        self.assertIn("ace", d6["aggregate_aliases_excluded"])
        self.assertEqual(d6["candidates"][0]["windows_live_status"], "not_run")
        self.assertIsNotNone(d6["candidates"][0]["historical_windows"])

    # --- V-06: Version diff detects add/remove/tool change and revokes recommendations ---
    def test_v06_diff_and_invalidation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            td = Path(tmp)
            raw = CONFIG_PATH.read_text(encoding="utf-8")
            # Remove one group (infra-ace-policy), modify tools on ace-lowering, add new group.
            mut_text = raw.replace(
                '[[group]]\nname = "infra-ace-policy"\ntitle = "治理 scripts/tests/test_ace_test_policy.py"\n'
                'runner = "python"\nworkspace = "."\nargs = []\nexpression = "all()"\ntools = []\n'
                'domain = "legacy"\nfile = "scripts/tests/test_ace_test_policy.py"\nall = true\n',
                "",
                1,
            )
            self.assertNotEqual(mut_text, raw)
            target_block = (
                'name = "ace-lowering"\n'
                'title = "ACE包 crates/lowering"\n'
                'runner = "nextest"\n'
                'workspace = "."\n'
                'args = ["-p", "ace-lowering", "--lib", "--tests", "--config-file", ".config/nextest-full.toml"]\n'
                'expression = "(all()) and not test(/(^|::)performance::/)"\n'
                'tools = []'
            )
            self.assertIn(target_block, mut_text)
            mut_text = mut_text.replace(
                target_block,
                target_block.replace("tools = []", 'tools = ["case-parent"]'),
                1,
            )
            mut_text += """
[[group]]
name = "m35-audit-added-probe"
title = "synthetic added group"
runner = "python"
workspace = "."
args = []
expression = "all()"
tools = []
domain = "legacy"
file = "scripts/tests/test_case_pilot_cli.py"
all = false
"""
            mut_cfg = td / "test-groups-mut.toml"
            mut_cfg.write_text(mut_text, encoding="utf-8")

            new_doc = audit.audit_repository(
                repo_root=REPO_ROOT,
                config_path=mut_cfg,
                toolchains_path=TOOLCHAINS_PATH,
                no_git=True,
                run_driver_crosscheck=False,
            )
            diff = audit.diff_audits(self.doc, new_doc)
            self.assertEqual(diff["added_groups"], ["m35-audit-added-probe"])
            self.assertEqual(diff["removed_groups"], ["infra-ace-policy"])
            self.assertEqual([x["name"] for x in diff["tools_changed_groups"]], ["ace-lowering"])
            self.assertEqual(
                [x["name"] for x in diff["platform_changed_groups"]],
                [],
            )
            revoked_names = {r["name"] for r in diff["revoked_recommendations"]}
            self.assertEqual(
                revoked_names,
                {"m35-audit-added-probe", "infra-ace-policy", "ace-lowering"},
            )
            for row in diff["revoked_recommendations"]:
                self.assertTrue(row["prior_recommendation_revoked"])
                self.assertFalse(row["reusable_prior_evidence"])
            # All remaining groups stay unchanged.
            self.assertIn("ace-syntax", diff["unchanged_groups"])


if __name__ == "__main__":
    unittest.main()
