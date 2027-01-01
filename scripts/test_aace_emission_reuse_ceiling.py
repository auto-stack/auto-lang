#!/usr/bin/env python3
"""Unit tests and negative controls for PLAN-1485 ceiling evaluation."""
import sys
import unittest
from pathlib import Path

SCRIPTS = Path(__file__).resolve().parent
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))

import aace_emission_reuse_ceiling as mod


class TestEmissionReuseCeiling(unittest.TestCase):
    def test_t01_measured_numbers_quantitatively_reject(self):
        d = mod.evaluate_ceiling_decision(
            b_cold_ms=353530.0,
            b_bridge_ms=66558.0,
            b_isa_ms=18.55,
            b_layout_hosted_saveable_ms=0.0,
            b_layout_ordinary_ms=1679.84,
            b_setup_ms=73.38,
            b_measured_isa_ctx_saved_ms=100.56,
            b_ctx_hwm_delta_kib=536,
            d_total_ms=950.36,
            d_emit_setup_isa_ms=0.34,
        )
        self.assertFalse(d["retain_isa"])
        self.assertFalse(d["retain_layout"])
        self.assertFalse(d["retain_context"])
        self.assertFalse(d["retain_any"])
        self.assertEqual(d["verdict"], "quantitative_reject_ceiling_below_gate")
        self.assertLess(d["b_combined_hosted_ceiling_pct"], 0.1)
        self.assertLess(d["d_combined_ceiling_pct"], 0.1)

    def test_positive_control_retains_when_ceiling_meets_gate(self):
        d = mod.evaluate_ceiling_decision(
            b_cold_ms=100000.0,
            b_bridge_ms=60000.0,
            b_isa_ms=12000.0,
            b_layout_hosted_saveable_ms=0.0,
            b_layout_ordinary_ms=1000.0,
            b_setup_ms=500.0,
            b_measured_isa_ctx_saved_ms=11000.0,
            b_ctx_hwm_delta_kib=0,
            d_total_ms=1000.0,
            d_emit_setup_isa_ms=10.0,
        )
        self.assertTrue(d["retain_isa"])
        self.assertTrue(d["retain_any"])
        self.assertEqual(d["verdict"], "retain")

    def test_negative_control_rejects_non_positive_denominator(self):
        with self.assertRaises(ValueError):
            mod.evaluate_ceiling_decision(
                b_cold_ms=0.0,
                b_bridge_ms=10.0,
                b_isa_ms=1.0,
                b_layout_hosted_saveable_ms=0.0,
                b_layout_ordinary_ms=1.0,
                b_setup_ms=1.0,
                b_measured_isa_ctx_saved_ms=1.0,
                b_ctx_hwm_delta_kib=0,
                d_total_ms=100.0,
                d_emit_setup_isa_ms=1.0,
            )


if __name__ == "__main__":
    unittest.main()
