"""PLAN-1520 offline counterexamples and hand-calculated A/A distributions."""

import json
import time
import unittest

from aace_aa_stats import paired, summarize


class Controls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start)/1e9:.9f}s")

    def test_daily_tail(self):
        # The 1000 ns outlier is still the worst pair, but P90 is rank 9 of 10.
        values = {"A": [10, 1000, 90, 70, 30, 40, 80, 60, 50, 20], "B": [55] * 10}
        out = summarize(values)
        self.assertEqual(out["unit"], "ns")
        self.assertEqual(out["A"], dict(n=10, p50=55, p90=90, min=10, max=1000, worst_pair=2,
                                        mad=25, mad_pct=2500 / 55))
        self.assertEqual(out["p50_delta_ns"], 0)
        self.assertEqual(out["p90_delta_ns"], -35)
        self.assertEqual(out["p90_delta_pct"], -3500 / 90)
        self.assertEqual(out["p50_floor_pct"], 2500 / 55)
        self.assertEqual(out["p90_floor_pct"], 2500 / 55)
        self.assertEqual(out, json.loads(json.dumps(out, allow_nan=False)))

    def test_batch_peak_memory(self):
        # With six cold rebuilds the maximum is also P90. Check a tied maximum.
        out = summarize({"A": [2] * 6, "B": [3, 2, 3, 1, 2, 1]}, unit="KiB")
        self.assertEqual(out["unit"], "KiB")
        self.assertEqual(out["B"]["p90"], 3)
        self.assertEqual(out["B"]["worst_pair"], 1)
        self.assertEqual(out["p90_delta_KiB"], 1)
        self.assertEqual(out["p50_floor_pct"], 50)
        self.assertNotIn("p90_delta_ns", out)

    def test_negative_gap(self):
        out = summarize({"A": [19, 20], "B": [1, 2]})
        self.assertEqual(out["A"]["p50"], 19.5)
        self.assertEqual(out["A"]["mad"], 0.5)
        self.assertEqual(out["p50_delta_pct"], -1800 / 19.5)
        self.assertEqual(out["p50_floor_pct"], 1800 / 19.5)
        self.assertEqual(out["p90_floor_pct"], 90)

    def test_denominators(self):
        values = {"A": [2], "B": [3]}
        for bad in (None, {"B": [3]}, values | {"C": [4]}):
            with self.assertRaises(ValueError):
                summarize(bad)
        for bad in ([], [1, 2], [0], [-1], [False], [True], [1.0], ["1"], 1, None):
            with self.assertRaises(ValueError):
                summarize(values | {"A": bad})
        with self.assertRaises(ValueError):
            summarize(values, unit="ms")

    def test_order_and_loss(self):
        rows = [dict(pair=1, arm="A", ns=42), dict(pair=1, arm="B", ns=37),
                dict(pair=2, arm="B", ns=20), dict(pair=2, arm="A", ns=15)]
        out = paired(rows, 2)
        self.assertEqual(out["paired_B_minus_A"], [-5, 5])
        self.assertEqual(out["B"]["p90"], 37)
        for bad in (rows[1:], rows[:-1], rows + rows, rows[:2] * 2,
                    rows[:2] + rows[3:4] + rows[2:3], rows[1:2] + rows):
            with self.assertRaises(ValueError):
                paired(bad, 2)
        for change in (dict(pair=True), dict(pair=2), dict(arm="B"), dict(ns=0), dict(hit=True)):
            with self.assertRaises(ValueError):
                paired([rows[0] | change, *rows[1:]], 2)
        for bad in (True, 0, -1, 2.0, 1):
            with self.assertRaises(ValueError):
                paired(rows[:2] if bad is True else rows, bad)


if __name__ == "__main__":
    unittest.main()
