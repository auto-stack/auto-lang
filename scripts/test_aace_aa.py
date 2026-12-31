"""Offline protocol controls. No product launches or implicit rebuilds."""
from pathlib import Path
import os
import time
import unittest
import tempfile

import aace_aa as aa


class Tests(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns()-start)/1e9:.9f}s")

    def test_contaminated_pair(self):
        event = dict(previous="pin", group="D", pair=3, attempt=1, arms=dict(A="a", B="b"),
                     eligible=True, window=dict(clean=True, conflicts=[], samples=44, races=0,
                     start_ns=1, end_ns=22000000001, wait_ns=2000000001, max_gap_ns=520000000,
                     interval_ms=500, peak_process_cores=.1, peak_external_cores=.33))
        self.assertTrue(aa.validate_pair(event, "D", 3, 1, "pin"))
        for change in (dict(arms=dict(B="b", A="a")), dict(pair=2), dict(attempt=2),
                       dict(arms=dict(A="a")), dict(previous="changed")):
            with self.assertRaises(ValueError):
                aa.validate_pair(dict(event, **change), "D", 3, 1, "pin")
        event["window"].update(clean=False, conflicts=[dict(reason="job", pid=555)])
        with self.assertRaises(ValueError):
            aa.validate_pair(event, "D", 3, 1, "pin")
        event.update(eligible=False)
        self.assertFalse(aa.validate_pair(event, "D", 3, 1, "pin"))

    def test_pinned_cores_pair_rejects_cross_mode(self):
        event = dict(previous="pin", group="Boot", pair=1, attempt=1, arms=dict(A="a", B="b"),
                     eligible=True, window=dict(mode="pinned-cores", clean=True, conflicts=[],
                     external_observations=[dict(reason="cpu", sample=5, cores=1.5, total_cores=2.5)],
                     samples=44, races=0, start_ns=1, end_ns=22000000001, wait_ns=2000000001,
                     max_gap_ns=520000000, interval_ms=500, peak_process_cores=1.5,
                     peak_external_cores=2.5))
        self.assertTrue(aa.validate_pair(event, "Boot", 1, 1, "pin", occupancy_mode="pinned-cores"))
        with self.assertRaises(ValueError):
            aa.validate_pair(event, "Boot", 1, 1, "pin", occupancy_mode="strict")
        strict_event = dict(event, window=dict(event["window"], mode="strict"))
        strict_event["window"].pop("external_observations")
        with self.assertRaises(ValueError):
            aa.validate_pair(strict_event, "Boot", 1, 1, "pin", occupancy_mode="pinned-cores")

    def test_wall_and_peak(self):
        def sample(n):
            return dict(user_ns=n, sys_ns=n, io_in_blocks=n, io_out_blocks=n, samples=n,
                        max_gap_ns=n, max_processes=n, tree_peak_kib=n, kernel_maxrss_kib=n, missed=0)
        rows = []
        for group, pair in aa.schedule():
            for arm in aa.order(pair):
                row = dict(group=group, arm=arm, pair=pair, start=1, after_build=10,
                           build=dict(metrics=sample(8)), batches=[])
                for b in range(dict(D=1, Boot=0, B=4)[group]):
                    row["batches"].append([dict(case=name, start_ns=11+100*b+i*9,
                        end_ns=19+100*b+i*9, ns=8, metrics=sample(b+7)) for i,name in enumerate(aa.CASES)])
                rows.append(row)
        report = aa.results(rows)
        self.assertEqual(report["D/body"]["wall"]["A"]["n"], 10)
        self.assertEqual(report["B/cold_plus_1"]["wall"]["A"]["p50"], 99)
        self.assertEqual(report["B/cold_plus_4"]["wall"]["B"]["p50"], 399)
        self.assertEqual(report["B/warm_4"]["wall"]["B"]["p50"], 89)
        self.assertEqual(report["B/cold_plus_4"]["tree_peak_kib"]["B"]["max"], 10)
        self.assertEqual(report["B/cold_plus_1"]["tree_peak_kib"]["B"]["max"], 8)
        for bad in (rows[:-1], rows[:1] + rows, [rows[1]] + rows[1:]):
            with self.assertRaises(ValueError):
                aa.results(bad)

    def test_pinned_record(self):
        with tempfile.TemporaryDirectory(dir=os.environ["TMPDIR"]) as path:
            f = Path(path) / "header"
            aa.write(f, dict(sdk="one"))
            pin = aa.sha(f)
            self.assertEqual(aa.pinned(f, pin)["sdk"], "one")
            f.write_text('{"sdk":"two"}')
            with self.assertRaises(ValueError):
                aa.pinned(f, pin)

    def test_separate_clocks(self):
        self.assertEqual(aa.order(6), "BA")
        self.assertEqual(aa.schedule().count(("Boot", 1)), 1)
        self.assertNotIn("text", aa.CASES)
        self.assertEqual(len(aa.CASES), 10)
        with self.assertRaises(ValueError):
            aa.cycle.check_lane_record(dict(schema="aace-preparation-generation/1",
                                            preparation=aa.cycle.preparation_record(1)), 1, False)


if __name__ == "__main__":
    unittest.main()
