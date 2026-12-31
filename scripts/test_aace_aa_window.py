"""Offline controls for the Spark A/A observer. No competing builds are launched."""
import os
from pathlib import Path
import tempfile
import time
import unittest
from unittest.mock import patch

import aace_aa_window as aa


class WindowTests(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_foreign_build_in_middle(self):
        rows = {1: (0, 1, "init", 0, False), 2: (1, 40, "python3", 5, False),
                3: (2, 50, "gen-next", 5, True), 5: (3, 51, "rustc", 15, True)}
        own = aa.external(rows, 2)
        self.assertEqual(set(own), {(1, 1)})
        obs = aa.Observer()
        obs.record(0, own, 0, [])
        rows[4] = (1, 50, "cargo", 0, True)
        obs.record(500_000_000, aa.external(rows, 2), 0, [])
        obs.record(1_000_000_000, own, 1, [])
        report = obs.result()
        self.assertFalse(report["clean"])
        self.assertEqual(report["conflicts"], [dict(reason="job", pid=4, sample=2,
                                                   comm="cargo", start_tick=50)])
        self.assertEqual(report["races"], 1)

    def test_sustained_compute_and_pid_reuse(self):
        for processes, ticks, clean in [(1, 159, True), (1, 160, False), (3, 150, False)]:
            obs = aa.Observer()
            with patch.object(aa, "HZ", 100):
                obs.record(0, {(1, 2): ("old", 500, False)}, 0, [])
                self.assertTrue(obs.record(2_000_000_000, {
                    (i+1, 3): ("task", ticks, False) for i in range(processes)}, 0, []))
            report = obs.result()
            self.assertEqual(report["clean"], clean)
            self.assertEqual(report["peak_external_cores"], processes * ticks / 200)
            if not clean:
                self.assertEqual(report["conflicts"][0]["reason"], "cpu")

    def test_gap_and_lease(self):
        obs = aa.Observer()
        obs.record(0, {}, 0, ["auto-lang/target/test-groups/active"])
        obs.record(aa.MAX_GAP_NS+1, {}, 0, [])
        self.assertFalse(obs.result()["clean"])
        self.assertEqual([c["reason"] for c in obs.result()["conflicts"]], ["lease", "gap"])

    def test_forged_clean(self):
        obs = aa.Observer()
        for when in (0, 500_000_000):
            obs.record(when, {}, 0, [])
        report = dict(obs.result(), wait_ns=aa.SPAN_NS)
        self.assertTrue(aa.validate(report))
        dirty = dict(report, clean=False, conflicts=[dict(reason="job")])
        self.assertFalse(aa.validate(dirty))
        for change in (dict(conflicts=dirty["conflicts"]), dict(samples=True),
                       dict(max_gap_ns=aa.MAX_GAP_NS + 1), dict(peak_external_cores=2),
                       dict(wait_ns=0), dict(peak_process_cores=float("nan"))):
            with self.assertRaises(ValueError):
                aa.validate(dict(report, **change))

    def test_pair_lifecycle(self):
        # Exercise flock without locking actual measurement files.
        folder = Path(os.environ["AUTO_PLAN_ARTIFACTS"]) / "t04/window-check"
        folder.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=folder) as wd:
            plan = Path(wd) / "plan-artifacts/plan-1520"
            root = plan / "t04/control"
            scan = ({1: (0, 8, "init", 0, False)}, 0)
            with (patch.object(aa, "STACK", Path(wd)),
                  patch.dict(os.environ, AUTO_PLAN_ARTIFACTS=str(plan)),
                  patch.object(aa, "snapshot", return_value=scan),
                  patch.object(aa, "SPAN_NS", 1), patch.object(aa, "INTERVAL", 0.01)):
                with self.assertRaises(ValueError), aa.Window(plan):
                    self.fail("root was accepted")
                with aa.Window(root) as window:
                    with self.assertRaises(BlockingIOError), aa.Window(root):
                        self.fail("duplicate lease")
                    with self.assertRaises(RuntimeError):
                        window.start_pair()
                    self.assertTrue(window.wait_idle())
                    window.start_pair()
                    self.assertTrue(window.end_pair()["clean"])
                    with self.assertRaises(RuntimeError):
                        window.start_pair()
                with aa.Window(root) as window:
                    self.assertTrue(window.wait_idle())
                    window.start_pair()
                    with patch.object(aa, "leases", return_value=["lease"]):
                        self.assertFalse(window.end_pair()["clean"])

    def test_pinned_cores_mode_records_external_and_blocks_cross_mode(self):
        obs = aa.Observer(mode="pinned-cores")
        with patch.object(aa, "HZ", 100):
            obs.record(0, {(1, 2): ("old", 0, False)}, 0, ["auto-lang/target/test-groups/active"])
            self.assertTrue(obs.record(2_000_000_000, {(2, 3): ("cargo", 300, True)}, 0, []))
        report = dict(obs.result(), wait_ns=aa.SPAN_NS)
        self.assertTrue(report["clean"])
        self.assertEqual(report["mode"], "pinned-cores")
        self.assertEqual(report["conflicts"], [])
        self.assertEqual({e["reason"] for e in report["external_observations"]}, {"lease", "job", "cpu"})
        self.assertGreaterEqual(report["peak_process_cores"], 1.5)
        self.assertTrue(aa.validate(report, expected_mode="pinned-cores"))
        with self.assertRaises(ValueError):
            aa.validate(report, expected_mode="strict")
        with self.assertRaises(ValueError):
            aa.validate(dict(report, mode="strict"), expected_mode="strict")
        obs_gap = aa.Observer(mode="pinned-cores")
        obs_gap.record(0, {}, 0, [])
        obs_gap.record(aa.MAX_GAP_NS + 1, {}, 0, [])
        gap_report = dict(obs_gap.result(), wait_ns=aa.SPAN_NS)
        self.assertFalse(gap_report["clean"])
        self.assertEqual([c["reason"] for c in gap_report["conflicts"]], ["gap"])
        self.assertFalse(aa.validate(gap_report, expected_mode="pinned-cores"))


if __name__ == "__main__":
    unittest.main()
