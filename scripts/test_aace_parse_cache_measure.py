#!/usr/bin/env python3
"""Unit tests for scripts/aace_parse_cache_measure.py (<=1s, no Cargo builds)."""
from __future__ import annotations

import hashlib
import tempfile
import unittest
from pathlib import Path

import aace_parse_cache_measure as m


class TestParseCacheMeasure(unittest.TestCase):
    def test_parse_l1_stats_text(self) -> None:
        raw = (
            "parse_hits=78\n"
            "parse_misses=1\n"
            "parse_rejections=0\n"
            "parse_writes=1\n"
            "parse_ms=412\n"
        )
        got = m.parse_l1_stats_text(raw)
        self.assertEqual(
            got,
            {
                "parse_hits": 78,
                "parse_misses": 1,
                "parse_rejections": 0,
                "parse_writes": 1,
                "parse_ms": 412,
            },
        )

    def test_parse_time_v(self) -> None:
        stderr = (
            "\tUser time (seconds): 1.23\n"
            "\tMaximum resident set size (kbytes): 65536\n"
        )
        got = m.parse_time_v(stderr)
        self.assertEqual(got["max_rss_kib"], 65536)
        self.assertEqual(got["max_rss_mib"], 64.0)

    def test_compute_sdk_digest_deterministic_and_sensitive(self) -> None:
        base = {
            "schema": "m8.aace-sdk/1",
            "sdk_version": "0.6.0-m8.1",
            "target_triple": "aarch64-unknown-linux-gnu",
            "frontend_mode": "generated-auto-av",
            "frontend_profile": "aac",
            "frontend_digest": "a" * 64,
            "stdlib_digest": "b" * 64,
            "default_product_impl": "RACE",
            "tools": {
                "aac": {"rel_path": "bin/aac", "sha256": "1" * 64},
                "ace_aac_bridge": {"rel_path": "bin/bridge", "sha256": "2" * 64},
                "aav": {"rel_path": "bin/aav", "sha256": "3" * 64},
                "aa2r": {"rel_path": "bin/aa2r", "sha256": "4" * 64},
                "auto_parser_auto": {"rel_path": "bin/apa", "sha256": "5" * 64},
            },
            "frontend_files": [{"rel_path": "f/b.at", "sha256": "c" * 64}, {"rel_path": "f/a.at", "sha256": "d" * 64}],
            "stdlib_files": [],
            "runtime_archives": [],
            "grammar_files": [],
        }
        d1 = m.compute_sdk_digest(base)
        self.assertEqual(len(d1), 64)
        # Reordering frontend_files must not change digest (sorted by rel_path)
        reordered = dict(base)
        reordered["frontend_files"] = list(reversed(base["frontend_files"]))
        self.assertEqual(d1, m.compute_sdk_digest(reordered))
        # Mutating aac sha must change digest
        mutated = json_clone(base)
        mutated["tools"]["aac"]["sha256"] = "9" * 64
        self.assertNotEqual(d1, m.compute_sdk_digest(mutated))

    def test_snapshot_dir_detects_tamper(self) -> None:
        with tempfile.TemporaryDirectory() as td:
            d = Path(td)
            (d / "k1.ast1").write_bytes(b"hello")
            s1 = m.snapshot_dir(d)
            (d / "k1.ast1").write_bytes(b"hellx")
            s2 = m.snapshot_dir(d)
            self.assertNotEqual(s1, s2)
            self.assertEqual(s1["k1.ast1"][1], hashlib.sha256(b"hello").hexdigest())


def json_clone(obj: dict) -> dict:
    import json
    return json.loads(json.dumps(obj))


if __name__ == "__main__":
    unittest.main()
