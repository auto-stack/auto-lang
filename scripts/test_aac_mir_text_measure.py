"""Offline unit tests for PLAN-1540 T-04 measurement protocol and AC-03 decision gate."""
import time
import unittest

import aac_mir_text_measure as m


def _summary_entry(a_p50, b_p50, mad=0.5, rss_a=100000, rss_b=100000):
    d_pct = 100.0 * (b_p50 - a_p50) / a_p50
    flr = max(abs(d_pct), mad)
    rss_d = 100.0 * (rss_b - rss_a) / rss_a
    return dict(
        wall=dict(
            A=dict(n=10, p50=a_p50, p90=a_p50, mad_pct=mad),
            B=dict(n=10, p50=b_p50, p90=b_p50, mad_pct=mad),
            p50_delta_pct=d_pct, p50_floor_pct=flr,
        ),
        tree_peak_kib=dict(p50_delta_pct=rss_d),
    )


class MeasureTests(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            print(f"{self.id()} {(time.monotonic_ns() - start) / 1e9:.9f}s")

    def test_schedule_and_order(self):
        sched = m.schedule()
        self.assertEqual(len(sched), 47)
        self.assertEqual(m.order(1), "AB")
        self.assertEqual(m.order(2), "BA")
        self.assertEqual(len(m.CASE_NAMES), 10)
        self.assertNotIn("text", m.CASE_NAMES)
        rejected = [c for c in m.CASES if isinstance(c[3], tuple)]
        self.assertEqual(len(rejected), 2)
        for _name, main_src, util_src, expected in rejected:
            stage, code, loc = m.expected_rejection_location(main_src, util_src, expected)
            self.assertTrue(stage and code and loc.startswith("module="))
        self.assertEqual(m.BOOT_EXIT_WIDE, f"MN-LANG-EXIT eeaf5c761b0e0761 {m.BOOT_EXIT_VAL:08x}")
        self.assertEqual(m.BOOT_EXIT_LOW8, m.BOOT_EXIT_VAL & 0xFF)

    def test_validate_pair_rejects_cross_mode_and_tamper(self):
        ev = dict(
            previous="p0", group="M_AB", pair=1, attempt=1, arms=dict(A="a", B="b"),
            eligible=True,
            window=dict(
                mode="pinned-cores", clean=True, conflicts=[],
                external_observations=[dict(reason="cpu", sample=3, cores=1.2, total_cores=2.4)],
                samples=20, races=0, start_ns=1, end_ns=10_000_000_001, wait_ns=2_000_000_001,
                max_gap_ns=510_000_000, interval_ms=500, peak_process_cores=1.2,
                peak_external_cores=2.4,
            ),
        )
        self.assertTrue(m.validate_pair(ev, "M_AB", 1, 1, "p0", occupancy_mode="pinned-cores"))
        with self.assertRaises(ValueError):
            m.validate_pair(ev, "M_AB", 1, 1, "p0", occupancy_mode="strict")
        with self.assertRaises(ValueError):
            m.validate_pair(dict(ev, arms=dict(B="b", A="a")), "M_AB", 1, 1, "p0",
                            occupancy_mode="pinned-cores")
        with self.assertRaises(ValueError):
            m.validate_pair(dict(ev, previous="bad"), "M_AB", 1, 1, "p0",
                            occupancy_mode="pinned-cores")

    def test_decision_gate_retain_and_reject_cases(self):
        base = {
            "M_AA/aac": _summary_entry(1000, 1005, mad=0.4),
            "M_AB/aac": _summary_entry(1000, 880, mad=0.4, rss_a=1000, rss_b=1020),
            "M_AA/e2e": _summary_entry(1500, 1506, mad=0.4),
            "M_AB/e2e": _summary_entry(1500, 1380, mad=0.4),
            "B_AB/cold": _summary_entry(300000, 303000, mad=0.3),
        }
        res = m.evaluate_decision(base)
        self.assertTrue(res["retain"])
        self.assertTrue(all(res["checks"].values()))

        # Fails 10% primary gate (only 3% gain)
        small = dict(base, **{"M_AB/aac": _summary_entry(1000, 970, mad=0.4)})
        res_small = m.evaluate_decision(small)
        self.assertFalse(res_small["retain"])
        self.assertFalse(res_small["checks"]["m_aac_ge_10pct"])

        # Fails 5% RSS regression guardrail
        bad_rss = dict(base, **{"M_AB/aac": _summary_entry(1000, 850, mad=0.4, rss_a=1000, rss_b=1060)})
        res_rss = m.evaluate_decision(bad_rss)
        self.assertFalse(res_rss["retain"])
        self.assertFalse(res_rss["checks"]["m_rss_le_5pct"])

        # Fails 5% compiler build regression guardrail
        bad_b = dict(base, **{"B_AB/cold": _summary_entry(300000, 320000, mad=0.3)})
        res_b = m.evaluate_decision(bad_b)
        self.assertFalse(res_b["retain"])
        self.assertFalse(res_b["checks"]["b_cold_le_5pct"])


if __name__ == "__main__":
    unittest.main()
