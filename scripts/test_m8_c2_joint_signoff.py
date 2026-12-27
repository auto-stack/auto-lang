#!/usr/bin/env python3
"""Fast unit tests (<= 10.000s, ZERO implicit builds) for PLAN-1516 (M8 C2):
  - `m8.m85-migration-freeze/1` schema & strict negative controls (tampered
    default impl != RACE, missing/modified on-disk handwritten syntax source,
    missing/reordered M8.5 station, missing/diverged 3-path recovery digest,
    unwhitelisted M6 service, dropped M6 C1 OVER_BUDGET, M3.5 89-row tamper);
  - Live 5/5 on-disk handwritten syntax SHA-256 integrity check;
  - Live `docs/guides/m8-candidate-signoff-checklist.md` & cross-doc consistency
    (`v06-m8-delivery-roadmap.md`, `Design 78`, `roadmap-v0.6.md`) + tamper controls;
  - Live `$P/m8-c2/` receipt & manifest verification when artifact root exists.
"""

from __future__ import annotations

from collections import OrderedDict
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

import m8_c2_joint_signoff as c2  # noqa: E402
import m8_isolation_audit as m8iso  # noqa: E402

WALL_LIMIT_SECONDS = 10.000


def _hex(ch: str, n: int = 64) -> str:
    return ch * n


def _make_valid_freeze_manifest() -> dict:
    target_dig = _hex("a")
    repos = OrderedDict()
    for idx, (rname, role, ro) in enumerate(c2.CROSS_REPO_LIST):
        ch = f"{idx:x}"
        repos[rname] = OrderedDict([
            ("name", rname),
            ("available", True),
            ("readonly", ro),
            ("role", role),
            ("head_commit", _hex(ch, 40)),
            ("head_branch", "master"),
            ("default_branch", "master"),
            ("default_branch_commit", _hex(ch, 40)),
            ("frozen_commit", _hex(ch, 40)),
            ("frozen_ref", "master"),
            ("cargo_lock_sha256", _hex(ch, 64)),
            ("frozen_cargo_lock_sha256", _hex(ch, 64)),
            ("wip_checkout_excluded", False),
        ])

    hw_files = [
        OrderedDict([
            ("path", rel),
            ("present", True),
            ("unchanged", True),
            ("expected_sha256", sha),
            ("actual_sha256", sha),
            ("lines", 100),
            ("bytes", 1000),
        ])
        for rel, sha in c2.EXPECTED_HANDWRITTEN_SHA256.items()
    ]

    return OrderedDict([
        ("schema", c2.FREEZE_MANIFEST_SCHEMA),
        ("generated_at_utc", "2026-12-27T16:30:00Z"),
        ("milestone", "v0.6-M8"),
        ("plan_id", "PLAN-1516"),
        ("spec_delta", "SD-1516-01"),
        ("target_triple", m8iso.TARGET_TRIPLE),
        ("target_abi", m8iso.TARGET_ABI),
        ("target_elf_machine", m8iso.TARGET_ELF_MACHINE),
        ("policy", OrderedDict([
            ("default_product_impl", "RACE"),
            ("aace_activation", "explicit-opt-in"),
            ("aace_dev_readonly", True),
            ("handwritten_sources_preserved_on_disk", True),
            ("default_cutover_deferred_to", "M8.5-E"),
            ("physical_deletion_deferred_to", "M8.5-E"),
            ("platform_scope", "Spark Linux ARM64 only"),
        ])),
        ("cross_repo_freeze", repos),
        ("handwritten_syntax_on_disk", OrderedDict([
            ("files_count", 5),
            ("expected_count", 5),
            ("all_present", True),
            ("all_unchanged", True),
            ("missing", []),
            ("mismatches", []),
            ("files", hw_files),
        ])),
        ("race_vs_aace_comparison", OrderedDict([
            ("race_production_baseline", OrderedDict([
                ("implementation", "RACE (Rust ACE)"),
                ("default_in_product", True),
            ])),
            ("aace_clean_candidate", OrderedDict([
                ("implementation", "AACE (Pure-Auto ACE)"),
                ("candidate_digest", _hex("b")),
            ])),
        ])),
        ("allowed_m6_native_services", OrderedDict([
            ("allowed_ids", sorted(m8iso.ALLOWED_M6_SERVICE_IDS)),
            ("retired_from_aace_ids", sorted(m8iso.RETIRED_M6_SERVICE_IDS)),
            ("allowed_native_crates", sorted(m8iso.ALLOWED_NATIVE_CRATE_WHITELIST)),
        ])),
        ("batch_receipts", OrderedDict()),
        ("perf_and_m6_c1_honest_status", OrderedDict([
            ("m7_baseline", copy.deepcopy(c2.M7_PLAN1506_PERF_BASELINE)),
            ("m8_measured", OrderedDict([("available", True)])),
            ("m6_c1_over_budget_items", list(c2.M6_C1_OVER_BUDGET_ITEMS)),
        ])),
        ("three_path_recovery", OrderedDict([
            ("validated", True),
            ("recovery_receipt_path", "/artifacts/plan-1515/m8-c1/three-path-recovery.json"),
            ("recovery_receipt_sha256", _hex("c")),
            ("target_candidate_digest", target_dig),
            ("sdk_digest", _hex("d")),
            ("replay_receipt_sha256", _hex("e")),
            ("paths", OrderedDict([
                ("previous_ace", OrderedDict([
                    ("seed_kind", "previous_ace_binary"),
                    ("seed_digest", _hex("1")),
                    ("produced_candidate_digest", target_dig),
                ])),
                ("aa2r_zero_seed_rust_snapshot", OrderedDict([
                    ("seed_kind", "aa2r_offline_rust_snapshot"),
                    ("seed_digest", _hex("2")),
                    ("produced_candidate_digest", target_dig),
                ])),
                ("frozen_compatible_race", OrderedDict([
                    ("seed_kind", "frozen_race_source_tag"),
                    ("seed_digest", _hex("3")),
                    ("produced_candidate_digest", target_dig),
                ])),
            ])),
        ])),
        ("m85_station_criteria", copy.deepcopy(list(c2.M85_STATIONS))),
        ("post_m8_handoff", OrderedDict([
            ("m35_non_first_wave_89_rows", OrderedDict([
                ("entries", 24),
                ("total_rows", 89),
                ("failed", 6),
                ("blocked", 1),
                ("unverified", 82),
                ("not_m8_exit_blocker", True),
            ])),
        ])),
    ])


class TestM85FreezeManifestSchema(unittest.TestCase):
    def test_valid_manifest_passes(self):
        manifest = _make_valid_freeze_manifest()
        self.assertEqual(c2.validate_m85_freeze_manifest(manifest), [])

    def test_neg_tampered_default_impl_not_race(self):
        m = _make_valid_freeze_manifest()
        m["policy"]["default_product_impl"] = "AACE"
        errs = c2.validate_m85_freeze_manifest(m)
        self.assertTrue(any("M85_FREEZE_DEFAULT_IMPL" in e for e in errs), errs)

    def test_neg_missing_or_tampered_handwritten_source_on_disk(self):
        # Case A: policy claims handwritten sources deleted
        m1 = _make_valid_freeze_manifest()
        m1["policy"]["handwritten_sources_preserved_on_disk"] = False
        errs1 = c2.validate_m85_freeze_manifest(m1)
        self.assertTrue(any("M85_FREEZE_HANDWRITTEN" in e for e in errs1), errs1)

        # Case B: one handwritten syntax file SHA-256 tampered
        m2 = _make_valid_freeze_manifest()
        m2["handwritten_syntax_on_disk"]["files"][0]["actual_sha256"] = _hex("f")
        errs2 = c2.validate_m85_freeze_manifest(m2)
        self.assertTrue(any("M85_FREEZE_HANDWRITTEN_TAMPER" in e for e in errs2), errs2)

        # Case C: missing one handwritten syntax file
        m3 = _make_valid_freeze_manifest()
        m3["handwritten_syntax_on_disk"]["files"].pop()
        m3["handwritten_syntax_on_disk"]["files_count"] = 4
        errs3 = c2.validate_m85_freeze_manifest(m3)
        self.assertTrue(any("M85_FREEZE_HANDWRITTEN" in e for e in errs3), errs3)

    def test_neg_missing_or_reordered_m85_station(self):
        m1 = _make_valid_freeze_manifest()
        m1["m85_station_criteria"].pop()
        errs1 = c2.validate_m85_freeze_manifest(m1)
        self.assertTrue(any("M85_FREEZE_STATION_ORDER" in e for e in errs1), errs1)

        m2 = _make_valid_freeze_manifest()
        m2["m85_station_criteria"][1], m2["m85_station_criteria"][2] = (
            m2["m85_station_criteria"][2],
            m2["m85_station_criteria"][1],
        )
        errs2 = c2.validate_m85_freeze_manifest(m2)
        self.assertTrue(any("M85_FREEZE_STATION_ORDER" in e for e in errs2), errs2)

    def test_neg_missing_or_diverged_three_path_digest(self):
        m1 = _make_valid_freeze_manifest()
        m1["three_path_recovery"]["sdk_digest"] = ""
        errs1 = c2.validate_m85_freeze_manifest(m1)
        self.assertTrue(any("M85_FREEZE_RECOVERY_DIGEST" in e for e in errs1), errs1)

        m2 = _make_valid_freeze_manifest()
        m2["three_path_recovery"]["paths"]["frozen_compatible_race"]["produced_candidate_digest"] = _hex("9")
        errs2 = c2.validate_m85_freeze_manifest(m2)
        self.assertTrue(any("M85_FREEZE_RECOVERY_CONVERGENCE" in e for e in errs2), errs2)

        m3 = _make_valid_freeze_manifest()
        m3["three_path_recovery"]["paths"]["aa2r_zero_seed_rust_snapshot"]["seed_digest"] = _hex("1")
        errs3 = c2.validate_m85_freeze_manifest(m3)
        self.assertTrue(any("M85_FREEZE_RECOVERY_SEED" in e for e in errs3), errs3)

    def test_neg_unwhitelisted_service_and_honesty_guards(self):
        # Retired SVC-04 smuggled into allowed_ids
        m1 = _make_valid_freeze_manifest()
        m1["allowed_m6_native_services"]["allowed_ids"].append("SVC-04")
        errs1 = c2.validate_m85_freeze_manifest(m1)
        self.assertTrue(any("M85_FREEZE_SERVICES" in e for e in errs1), errs1)

        # Dropping M6 C1 OVER_BUDGET items
        m2 = _make_valid_freeze_manifest()
        m2["perf_and_m6_c1_honest_status"]["m6_c1_over_budget_items"] = []
        errs2 = c2.validate_m85_freeze_manifest(m2)
        self.assertTrue(any("M85_FREEZE_M6_C1_OVER_BUDGET" in e for e in errs2), errs2)

        # Missing sibling repo
        m3 = _make_valid_freeze_manifest()
        del m3["cross_repo_freeze"]["auto-parser"]
        errs3 = c2.validate_m85_freeze_manifest(m3)
        self.assertTrue(any("M85_FREEZE_REPO_MISSING" in e for e in errs3), errs3)

        # Tampered M3.5 non-first-wave 89-row note
        m4 = _make_valid_freeze_manifest()
        m4["post_m8_handoff"]["m35_non_first_wave_89_rows"]["total_rows"] = 0
        errs4 = c2.validate_m85_freeze_manifest(m4)
        self.assertTrue(any("M85_FREEZE_M35_89_MISMATCH" in e for e in errs4), errs4)


class TestOnDiskHandwrittenIntegrity(unittest.TestCase):
    def test_five_handwritten_syntax_files_sha256_unchanged(self):
        hw = c2.verify_handwritten_syntax_unchanged(REPO_ROOT)
        self.assertEqual(hw["files_count"], 5)
        self.assertTrue(hw["all_present"], hw["missing"])
        self.assertTrue(hw["all_unchanged"], hw["mismatches"])


class TestSignoffChecklistAndCrossDocs(unittest.TestCase):
    def test_live_m8_signoff_checklist_and_tamper_refusal(self):
        checklist_path = REPO_ROOT / "docs/guides/m8-candidate-signoff-checklist.md"
        self.assertTrue(checklist_path.is_file(), f"missing {checklist_path}")
        text = checklist_path.read_text(encoding="utf-8")
        res = c2.validate_m8_signoff_checklist_doc(text)
        self.assertTrue(res["valid"], f"checklist validation failed: {res['errors']}")

        for needle in ("m8.m85-migration-freeze/1", "OBS-1515-01", "OVER_BUDGET", "M8.5-E"):
            tampered = text.replace(needle, "TAMPERED_TOKEN")
            bad = c2.validate_m8_signoff_checklist_doc(tampered)
            self.assertFalse(bad["valid"], f"expected tamper of `{needle}` to be rejected")

    def test_cross_doc_consistency_and_mismatch_negative_control(self):
        res = c2.validate_m8_cross_doc_consistency(REPO_ROOT)
        self.assertTrue(res["valid"], f"cross-doc consistency failed: {res['errors']}")

        # Negative control: mismatched cross-doc claim in temp mirror
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            for rel in (
                "docs/guides/m8-candidate-signoff-checklist.md",
                "docs/design/strategy/v06-m8-delivery-roadmap.md",
                "docs/design/78-v06-aace-and-product-architecture.md",
                "docs/roadmap-v0.6.md",
            ):
                dst = root / rel
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_text((REPO_ROOT / rel).read_text(encoding="utf-8"), encoding="utf-8")
            rm = root / "docs/roadmap-v0.6.md"
            rm.write_text(
                rm.read_text(encoding="utf-8").replace("m8-candidate-signoff-checklist.md", "broken-link.md"),
                encoding="utf-8",
            )
            bad = c2.validate_m8_cross_doc_consistency(root)
            self.assertFalse(bad["valid"])
            self.assertTrue(any("m8-candidate-signoff-checklist.md" in e for e in bad["errors"]), bad["errors"])


class TestOptionalLiveM8C2Artifacts(unittest.TestCase):
    def _locate_m8_c2_dir(self) -> Path | None:
        if os.environ.get("M8_C2_ARTIFACTS"):
            p = Path(os.environ["M8_C2_ARTIFACTS"]).resolve()
            return p if p.is_dir() else None
        if os.environ.get("AUTO_PLAN_ARTIFACTS"):
            p = Path(os.environ["AUTO_PLAN_ARTIFACTS"]).resolve() / "m8-c2"
            return p if p.is_dir() else None
        default_p = (Path.home() / "autostack/plan-artifacts/plan-1516/m8-c2").resolve()
        return default_p if default_p.is_dir() else None

    def test_live_m8_c2_outputs_if_present(self):
        c2_dir = self._locate_m8_c2_dir()
        if c2_dir is None:
            return

        cand_p = c2_dir / "candidate-manifest.json"
        if cand_p.is_file():
            cand = json.loads(cand_p.read_text(encoding="utf-8"))
            self.assertEqual(m8iso.validate_candidate_manifest(cand), [])

        freeze_p = c2_dir / "m85-migration-freeze-manifest.json"
        if freeze_p.is_file():
            freeze = json.loads(freeze_p.read_text(encoding="utf-8"))
            self.assertEqual(c2.validate_m85_freeze_manifest(freeze), [])

        perf_p = c2_dir / "perf-debug-vs-release.json"
        if perf_p.is_file():
            perf = json.loads(perf_p.read_text(encoding="utf-8"))
            self.assertEqual(perf["schema"], c2.PERF_SCHEMA)
            self.assertTrue(perf["all_passed"])
            for mode in ("debug", "release"):
                self.assertEqual(perf["modes"][mode]["frontend_mode"], "generated-auto-av")
                self.assertEqual(perf["modes"][mode]["handwritten_syntax_files"], 0)
            self.assertEqual(
                perf["modes"]["debug"]["source_fingerprint_blake3"],
                perf["modes"]["release"]["source_fingerprint_blake3"],
            )
            self.assertEqual(len(perf["compile_workloads"]), 5)
            for wl in perf["compile_workloads"]:
                self.assertTrue(wl["parity_exact"], wl)

        rep_p = c2_dir / "c2-joint-signoff-report.json"
        if rep_p.is_file():
            rep = json.loads(rep_p.read_text(encoding="utf-8"))
            self.assertEqual(rep["schema"], c2.SIGNOFF_REPORT_SCHEMA)
            self.assertTrue(rep["all_passed"])
            self.assertEqual(rep["symlinks_in_out_dir"], 0)
            self.assertTrue(rep["handwritten_syntax_on_disk"]["all_unchanged"])
            self.assertTrue(rep["fast_gates"]["all_passed"])
            self.assertEqual(rep["fast_gates"]["gates_failed"], 0)


def main() -> int:
    started = monotonic()
    suite = unittest.defaultTestLoader.loadTestsFromModule(sys.modules[__name__])
    result = unittest.TextTestRunner(verbosity=2).run(suite)
    elapsed = monotonic() - started
    print(f"test_m8_c2_joint_signoff wall={elapsed:.3f}s (limit={WALL_LIMIT_SECONDS:.3f}s)")
    if elapsed > WALL_LIMIT_SECONDS:
        print(f"ERROR: exceeded {WALL_LIMIT_SECONDS:.3f}s wall limit ({elapsed:.3f}s)", file=sys.stderr)
        return 1
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
