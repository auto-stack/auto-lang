#!/usr/bin/env python3
"""Fast unit tests (<= 1s) for scripts/aace_l2_cache_measure.py."""
from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import aace_l2_cache_measure as m


class TestAaceL2CacheMeasure(unittest.TestCase):
    def test_parse_l2_stats_text(self) -> None:
        raw = (
            "mode=incremental\n"
            "solver_runs=1\n"
            "iface_hits=81\n"
            "iface_misses=1\n"
            "mod_hits=81\n"
            "mod_misses=1\n"
            "body_hits=3340\n"
            "body_misses=1\n"
            "rejections=0\n"
            "l2_ms=412\n"
            "counter_report=solver_runs=1,body_hits=3340,body_misses=1,rejections=0\n"
        )
        st = m.parse_l2_stats_text(raw)
        self.assertEqual(st["mode"], "incremental")
        self.assertEqual(st["solver_runs"], 1)
        self.assertEqual(st["body_hits"], 3340)
        self.assertEqual(st["body_misses"], 1)
        self.assertEqual(st["l2_ms"], 412)
        self.assertIn("solver_runs=1", st["counter_report"])

    def test_snapshot_tree_excludes_tmp(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "iface").mkdir()
            (root / "tmp").mkdir()
            (root / "iface" / "a.if1").write_text("hello", encoding="utf-8")
            (root / "tmp" / "scratch.abc").write_text("ignore", encoding="utf-8")
            snap = m.snapshot_tree(root)
            self.assertEqual(list(snap.keys()), ["iface/a.if1"])

    def test_build_inventory_orders_main_first_then_sorted(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / "b.at").write_text("", encoding="utf-8")
            (root / "main.at").write_text("", encoding="utf-8")
            (root / "a.at").write_text("", encoding="utf-8")
            (root / "std").mkdir()
            (root / "std" / "file.at").write_text("", encoding="utf-8")
            inv = m.build_inventory(root)
            self.assertEqual(inv, "main\na\nb\nstd/file")

    def test_parse_time_v(self) -> None:
        out = m.parse_time_v("Maximum resident set size (kbytes): 1048576\n")
        self.assertEqual(out["max_rss_kib"], 1048576)
        self.assertEqual(out["max_rss_mib"], 1024.0)


if __name__ == "__main__":
    unittest.main()
