"""Offline unit tests for PLAN-1521 Bridge codegen configs & D/B measurement driver."""
import time
import unittest

import aace_bridge_configs as cfg


def _entry(a_p50, b_p50, a_p90=None, b_p90=None, mad=0.5, rss_a=100000, rss_b=100000):
    a_p90 = a_p50 if a_p90 is None else a_p90
    b_p90 = b_p50 if b_p90 is None else b_p90
    d50 = 100.0 * (b_p50 - a_p50) / a_p50
    d90 = 100.0 * (b_p90 - a_p90) / a_p90
    return dict(
        wall=dict(
            A=dict(n=10, p50=a_p50, p90=a_p90, mad_pct=mad),
            B=dict(n=10, p50=b_p50, p90=b_p90, mad_pct=mad),
            p50_delta_pct=d50,
            p90_delta_pct=d90,
            p50_floor_pct=max(abs(d50), mad),
        ),
        tree_peak_kib=dict(p50_delta_pct=100.0 * (rss_b - rss_a) / rss_a),
    )


class BridgeConfigsTests(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start) / 1e9:.9f}s")

    def test_schedule_order_and_d_cases(self):
        sched = cfg.schedule()
        self.assertEqual(len(sched), 48)
        self.assertEqual(cfg.order(1), "AB")
        self.assertEqual(cfg.order(2), "BA")
        self.assertEqual(len(cfg.D_CASES), 10)
        rejected = [c for c in cfg.D_CASES if isinstance(c[3], tuple)]
        self.assertEqual(len(rejected), 2)
        for _name, main_src, util_src, exp, _is_coll in rejected:
            st, code, loc = cfg.expected_rejection_location(main_src, util_src, exp)
            self.assertTrue(st and code and loc.startswith("module="))

    def test_validate_pair_rejects_cross_mode_and_tamper(self):
        ev = dict(
            previous="p0", group="D_OPT", pair=1, attempt=1, arms=dict(A="a", B="b"),
            eligible=True,
            window=dict(
                mode="pinned-cores", clean=True, conflicts=[],
                external_observations=[dict(reason="cpu", sample=2, cores=1.1, total_cores=2.2)],
                samples=10, races=0, start_ns=1, end_ns=5_000_000_001, wait_ns=2_000_000_001,
                max_gap_ns=510_000_000, interval_ms=500, peak_process_cores=1.1,
                peak_external_cores=2.2,
            ),
        )
        self.assertTrue(cfg.validate_pair(ev, "D_OPT", 1, 1, "p0", occupancy_mode="pinned-cores"))
        with self.assertRaises(ValueError):
            cfg.validate_pair(ev, "D_OPT", 1, 1, "p0", occupancy_mode="strict")
        with self.assertRaises(ValueError):
            cfg.validate_pair(dict(ev, arms=dict(B="b", A="a")), "D_OPT", 1, 1, "p0",
                              occupancy_mode="pinned-cores")

    def test_factor_decision_rules_separate_d_and_b(self):
        metrics = {
            "D_AA/body": _entry(1000, 1005, 1010, 1015, mad=0.5),
            "D_OPT/body": _entry(1000, 820, 1010, 830, mad=0.5),   # -17.8% P90 -> D pass
            "D_REG/body": _entry(1000, 960, 1010, 970, mad=0.5),   # -4.0% P90 -> D reject
            "B_AA/cold": _entry(320000, 320500, mad=0.3),
            "B_AA/cold_plus_1": _entry(330000, 330500, mad=0.3),
            "B_AA/cold_plus_4": _entry(360000, 360500, mad=0.3),
            "B_OPT/cold": _entry(320000, 290000, mad=0.3),
            "B_OPT/bridge": _entry(63000, 33000, mad=0.3),
            "B_OPT/warm_1": _entry(10000, 18000, mad=0.3),
            "B_OPT/cold_plus_1": _entry(330000, 308000, mad=0.3),  # -6.7% < 10% -> B1 reject
            "B_OPT/cold_plus_4": _entry(360000, 362000, mad=0.3),  # +0.6% -> B4 reject
            "B_REG/cold": _entry(320000, 280000, mad=0.3),
            "B_REG/bridge": _entry(63000, 23000, mad=0.3),
            "B_REG/warm_1": _entry(10000, 10500, mad=0.3),
            "B_REG/cold_plus_1": _entry(330000, 290500, mad=0.3),  # -12.0% >= 10% -> B1 pass
            "B_REG/cold_plus_4": _entry(360000, 322000, mad=0.3),  # -10.6% >= 10% -> B4 pass
        }
        dec = cfg.evaluate_factor_decisions(metrics)
        self.assertTrue(dec["opt_level"]["D"]["recommend"])
        self.assertFalse(dec["opt_level"]["B"]["recommend_batch_1"])
        self.assertFalse(dec["opt_level"]["B"]["recommend_batch_4"])
        self.assertFalse(dec["regalloc"]["D"]["recommend"])
        self.assertTrue(dec["regalloc"]["B"]["recommend_batch_1"])
        self.assertTrue(dec["regalloc"]["B"]["recommend_batch_4"])


if __name__ == "__main__":
    unittest.main()
