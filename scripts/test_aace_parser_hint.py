#!/usr/bin/env python3
"""PLAN-1562 V-02/V-03 unit, syntax-error parity, and negative-control tests.

Every test completes in <=10.000 s with zero implicit Cargo builds.
"""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
import unittest

REPO = Path(__file__).resolve().parents[1]
SCRIPTS = REPO / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_parser_hint_measure as measure
import m8_c1_three_path_recovery as rec


def _compilers():
    plan_env = os.environ.get("AUTO_PLAN_ARTIFACTS")
    if not plan_env:
        return None, None
    p = Path(plan_env)
    ca = p / "t01/arm-A/compiler-1/compiler.elf"
    cb = p / "t01/arm-B/compiler-1/compiler.elf"
    if ca.is_file() and cb.is_file():
        return ca, cb
    return None, None


class TestAaceParserHint1562(unittest.TestCase):
    def setUp(self):
        self._t0 = time.monotonic()

    def tearDown(self):
        dt = time.monotonic() - self._t0
        self.assertLessEqual(dt, 10.0, f"{self._testMethodName} exceeded 10.0s ({dt:.3f}s)")

    def test_01_all_8_locked_parsers_indexed_and_digest_pinned(self):
        """All 8 locked profiles have O(1) p_hint + p_dedup_hints, <=512KiB, and match profiles.locked.json."""
        lock_p = REPO / "tests/aac-syntax/fixtures/aace-frontend/profiles.locked.json"
        lock = json.loads(lock_p.read_text(encoding="utf-8"))
        self.assertEqual(len(lock["profiles"]), 8)
        id_src = (REPO / "tests/aac-syntax/src/m4_profiles/profile_identity.rs").read_text(encoding="utf-8")
        for prof in lock["profiles"]:
            cfg = prof["config"]
            commit = prof["auto_parser_commit"]
            self.assertIn(f'pub const AUTO_PARSER_COMMIT: &str = "{commit}";', id_src)
            for fe in prof["files"]:
                fp = REPO / "tests/aac-syntax/fixtures/aace-frontend" / cfg / fe["name"]
                data = fp.read_bytes()
                self.assertEqual(len(data), fe["bytes"], f"size mismatch {cfg}/{fe['name']}")
                self.assertEqual(hashlib.sha256(data).hexdigest(), fe["sha256"],
                                 f"sha256 mismatch {cfg}/{fe['name']}")
                if fe["name"] == "aace_gen_parser.at":
                    self.assertLessEqual(len(data), 524288)
                    txt = data.decode("utf-8")
                    self.assertIn("var lo = n - 8", txt)
                    self.assertIn("fn p_hint_hash(", txt)
                    self.assertIn("fn p_dedup_hints(", txt)
                    self.assertIn("var hints = paged_new()", txt)
                    self.assertNotIn("hints List<int>", txt)

    def test_02_live_syntax_error_diagnostic_parity(self):
        """Live compiler-A vs compiler-B: 6 malformed inputs trigger p_merge_hints with identical reports."""
        ca, cb = _compilers()
        if ca is None:
            self.skipTest("AUTO_PLAN_ARTIFACTS/t01/arm-{A,B}/compiler-1/compiler.elf not present")
        base_tmp = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
        with tempfile.TemporaryDirectory(prefix="v02-syn-", dir=str(base_tmp)) as td:
            root = Path(td)
            for cname, src in measure.SYNTAX_ERROR_CASES:
                pdir = root / cname / "proj"
                pdir.mkdir(parents=True)
                (pdir / "main.at").write_text(src, encoding="utf-8")
                inv = rec._build_inventory(pdir)
                ra = measure.run_compiler_raw(ca, pdir, inv, root / cname / "A", cancel_after=8)
                rb = measure.run_compiler_raw(cb, pdir, inv, root / cname / "B", cancel_after=8)
                self.assertEqual(ra["rc"], rb["rc"], f"rc mismatch on {cname}")
                self.assertEqual(ra["report"], rb["report"], f"report mismatch on {cname}")
                self.assertTrue(ra["report"].startswith("ERROR "), f"expected ERROR on {cname}: {ra}")
                self.assertIsNone(ra["abc_sha256"])
                self.assertIsNone(rb["abc_sha256"])

    def test_03_replay_negative_controls_mode_and_seal(self):
        """Negative controls: replay rejects cross-mode mismatch and bad seal."""
        base_tmp = Path(os.environ.get("TMPDIR") or tempfile.gettempdir())
        with tempfile.TemporaryDirectory(prefix="v02-replay-", dir=str(base_tmp)) as td:
            root = Path(td)
            frozen = dict(schema=measure.SCHEMA, occupancy_mode="pinned-cores",
                          groups={"M_AB": {"A": "A", "B": "B", "pairs": 1}})
            pin = measure.write_json(root / "freeze.json", frozen)
            with self.assertRaises(ValueError):
                measure.replay(root, pin, full=False, occupancy_mode="strict", check_head=False)
            with self.assertRaises(ValueError):
                measure.replay(root, "0" * 64, full=False, occupancy_mode="pinned-cores", check_head=False)


if __name__ == "__main__":
    suite = unittest.defaultTestLoader.loadTestsFromTestCase(TestAaceParserHint1562)
    runner = unittest.TextTestRunner(verbosity=2)
    res = runner.run(suite)
    sys.exit(0 if res.wasSuccessful() else 1)
