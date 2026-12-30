#!/usr/bin/env python3
"""In-memory harness checks only. Real controls run through aac_text_index_controls.py."""
import struct
import sys
import time
import unittest
from pathlib import Path
from unittest.mock import patch

import aac_text_index_controls as controls


class SourceControls(unittest.TestCase):
    def run(self, result=None):
        start = time.monotonic_ns()
        try:
            return super().run(result)
        finally:
            elapsed = time.monotonic_ns() - start
            print(f"{self.id()} {elapsed / 1e9:.9f}s", file=sys.stderr)
            self.assertLessEqual(elapsed, controls.LIMIT_NS)

    def test_missing_and_duplicate_runtime_statistics(self):
        keys = ("guest", "live", "bytes", "invalid", "arena_live", "arena_invalid",
                "peak", "arena_peak", "allocs", "frees", "managed_commit_peak")
        good = "".join(f"MN-COLL {key}=0\n" for key in keys)
        controls.mn_counters(good, self.id())
        for corrupt in ("", good + "MN-COLL peak=0\n", good.replace("guest=0", "guest=1"),
                        good.replace("frees=0", "frees=9"), good.replace("peak=0", "peak=-1")):
            with self.assertRaises((ValueError, RuntimeError, AssertionError)):
                controls.mn_counters(corrupt, self.id())

    def test_threshold_counts_rows_including_repeated_values(self):
        for name, count in (("before", 31), ("at", 32), ("after", 33)):
            request, = controls.requests(name, 32, None)
            self.assertEqual(request.main.count(".len()"), count)
            self.assertEqual(request.value, sum(1 + i % 3 for i in range(count)))
            self.assertEqual(request.steps, 200_000_000)
        duplicate, = controls.requests("duplicate", 32, None)
        self.assertEqual(duplicate.main.count('"same"'), 2)

    def test_edit_undo_reopens_same_source(self):
        for case, expected in (("edit", 43), ("text-edit", 43), ("recover", None)):
            first, change, last = controls.requests(case, 32, None)
            self.assertEqual(first.sources(), last.sources())
            self.assertNotEqual(first.util, change.util)
            self.assertEqual([first.value, change.value, last.value], [42, expected, 42])

    def test_fuel_requires_the_frozen_boundary(self):
        for invalid in (None, 0, 1, 200_000_001):
            with self.assertRaises(ValueError):
                controls.requests("fuel", 32, invalid)
        ok, fail = controls.requests("fuel", 32, 700)
        self.assertEqual(ok.sources(), fail.sources())
        self.assertEqual((ok.steps, fail.steps), (700, 699))
        error = b"ERROR resource.semantic 0 0..0\n"
        controls.check_report(fail, error, None)
        with self.assertRaises(ValueError):
            controls.check_report(ok, error, None)
        with self.assertRaises(ValueError):
            controls.check_report(fail, b"ERROR resource.source\n", None)

    def test_refusal_rejects_shifted_blame_and_stale_output(self):
        req, = controls.requests("missing", 32, None)
        exact = b"ERROR bind.unresolved 1 29..42\n"
        controls.check_report(req, exact, None)
        for report in (exact.replace(b"29", b"28"), exact.replace(b"1 ", b"0 "), exact * 2):
            with self.assertRaises(ValueError):
                controls.check_report(req, report, None)
        with self.assertRaises(ValueError):
            controls.check_report(req, exact, b"")

    def test_mutation_only_edits_the_const_index_and_trailer(self):
        # Minimal structural prefix for the locator. This is not an AV execution.
        prefix = b"AVAD\x02\0\x03\0\x01\0\0\0" + struct.pack("<5I", 10, 2, 0, 1, 0)
        header = struct.pack("<IH2sI", 9, 2, b"d0", 1) + b"\x02\x09\0\0\0"
        first = b"\x07\x01\0\0\0a"
        second = b"\x07\x02\0\0\0bc"
        for index, constants in enumerate((first + second, second + first)):
            start = prefix + constants + header + struct.pack("<IIIBI", 0, 1, 2, 1, 0)
            body = start + struct.pack("<I", index) + b"sidecar"
            expected = start + struct.pack("<I", 1 - index) + b"sidecar"
            mutated = controls.wrong_ordinal(body + controls.checksum(body))
            self.assertEqual(mutated, expected + controls.checksum(expected))
            with self.assertRaises(ValueError):
                controls.wrong_ordinal(mutated)
            with self.assertRaises(ValueError):
                controls.wrong_ordinal(body + b"\0" * 8)

    def test_no_process_or_build_on_invalid_inputs(self):
        with patch.object(controls.subprocess, "run") as launch:
            with self.assertRaises(ValueError):
                controls.run_case(Path("relative"), Path("old"), Path("new"), "single")
            with self.assertRaises(ValueError):
                controls.run_case(controls.SCOPE / "unused", Path("old"), Path("new"), "wrong-ordinal")
            with self.assertRaises(ValueError):
                controls.run_case(controls.SCOPE / "unused", Path("old"), Path("new"), "scalar")
            launch.assert_not_called()


if __name__ == "__main__":
    unittest.main()
